//! GPU start-up: picks the backend before the window opens and loads driver DLLs early.

use std::sync::{Arc, mpsc};

fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        flags: wgpu::InstanceFlags::from_build_config().with_env(),
        backend_options: wgpu::BackendOptions::from_env_or_default(),
        memory_budget_thresholds: Default::default(),
        display: None,
    })
}

fn device_descriptor(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    wgpu::DeviceDescriptor {
        label: Some("viewer device"),
        required_features: adapter.features() & wgpu::Features::POLYGON_MODE_LINE,
        required_limits: adapter.limits(),
        ..Default::default()
    }
}

/// Opens the GPU through Vulkan and falls back to DX12 only when Vulkan has no hardware
/// adapter. Left to itself eframe queries both backends at every start, and the DX12 query
/// alone takes 50-150 ms although the Vulkan adapter wins anyway. DX12 also compiles shaders
/// much slower, so Vulkan is the faster start. `WGPU_BACKEND` and `WGPU_POWER_PREF` still
/// override the choice.
pub fn setup() -> egui_wgpu::WgpuSetup {
    let order = match wgpu::Backends::from_env() {
        Some(b) => vec![b],
        None => vec![wgpu::Backends::VULKAN, wgpu::Backends::DX12],
    };
    let power_preference = wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance);
    for (i, &backends) in order.iter().enumerate() {
        let instance = instance(backends);
        let options = wgpu::RequestAdapterOptions {
            power_preference,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        };
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&options)) else { continue };
        // A software Vulkan driver (llvmpipe, SwiftShader) is slower than DX12 on the real GPU.
        if i + 1 < order.len() && adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            continue;
        }
        if let Ok((device, queue)) = pollster::block_on(adapter.request_device(&device_descriptor(&adapter))) {
            return egui_wgpu::WgpuSetupExisting { instance, adapter, device, queue }.into();
        }
    }
    // Nothing worked: let eframe try every backend itself and report the error.
    let mut setup = egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    setup.device_descriptor = Arc::new(device_descriptor);
    setup.into()
}

/// Loads the DX12 driver on a side thread while the main thread opens Vulkan.
///
/// NVIDIA presents a vsynced Vulkan window through a DXGI swapchain, so creating the window's
/// swapchain loads the whole D3D12 driver (d3d12.dll, nvwgf2umx.dll, dcomp.dll…): about 160 ms
/// on the main thread. Loaded in parallel, the swapchain finds it in memory and takes 30-60 ms.
/// The driver is held until this value is dropped (after the first frame): released earlier,
/// it unloads and the swapchain has to load it again.
pub struct DriverWarmup {
    /// Dropping it wakes the warm-up thread, which then lets the driver go.
    _release: mpsc::Sender<()>,
}

impl DriverWarmup {
    pub fn start() -> Option<Self> {
        // A backend forced through WGPU_BACKEND is a debugging setup: leave it alone.
        if wgpu::Backends::from_env().is_some() {
            return None;
        }
        let (tx, rx) = mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("gpu warm-up".into())
            .spawn(move || {
                let instance = instance(wgpu::Backends::DX12);
                let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::DX12));
                crate::app::profile_stage("DX12 driver loaded in the background");
                // Returns once the sender is dropped.
                let _ = rx.recv();
                drop(adapters);
            })
            .ok()?;
        Some(Self { _release: tx })
    }
}
