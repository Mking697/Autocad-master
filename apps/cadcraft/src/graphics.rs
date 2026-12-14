//! Windows graphics instance configuration, applied before wgpu can initialize any driver.

use eframe::{
    NativeOptions,
    egui_wgpu::WgpuSetup,
    wgpu::{self, Backends, Dx12Compiler},
};

/// Default to DirectX 12 with FXC before creating the wgpu instance. Explicit
/// `WGPU_BACKEND` and `WGPU_DX12_COMPILER` choices, read by the caller, take precedence.
pub fn configure(options: &mut NativeOptions, backend_override: Option<Backends>, compiler_override: Option<Dx12Compiler>) {
    configure_with_probe(options, backend_override, compiler_override, probe_adapter_device_type);
}

/// `configure`, with the hardware-vs-software adapter probe injected so tests can control it
/// without touching real graphics hardware.
fn configure_with_probe(
    options: &mut NativeOptions,
    backend_override: Option<Backends>,
    compiler_override: Option<Dx12Compiler>,
    probe: impl Fn(Backends) -> Option<wgpu::DeviceType>,
) {
    if let WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup {
        // eframe's default includes GL. Creating that backend can crash inside AMD's
        // atio6axx.dll before adapter selection or any Rust error handling runs, so the
        // window never appears. Choosing an adapter afterwards is too late: only leaving GL
        // out of the instance avoids it. This matches the verified WGPU_BACKEND=dx12
        // workaround without mutating process environment variables.
        let backends = backend_override.unwrap_or_else(|| {
            let dx12_is_real_hardware = matches!(probe(Backends::DX12), Some(dt) if dt != wgpu::DeviceType::Cpu);
            if dx12_is_real_hardware {
                // The common, best-performing case: a real GPU answers DX12 directly.
                Backends::DX12
            } else {
                // DX12 found nothing real (no adapter, or DXGI substituted "Microsoft Basic
                // Render Driver" / WARP, a CPU rasterizer). Some older iGPUs (e.g. Intel HD
                // 4000-series/Haswell) report a DX12 feature level below what Windows will
                // hand a hardware adapter for, even though the same chip's OpenGL driver
                // still works for real — so check GL for real hardware before giving up on
                // it entirely. But a host with no real GPU behind EITHER backend (a VM, RDP
                // session or sandbox with no GPU passthrough) can have a GL implementation
                // stuck at a software/ancient version (observed: "GL context is 1.1, when
                // 3.3+ is needed", adapter creation fails outright) while DX12's own WARP
                // fallback still renders, just slowly — in that case stay on DX12 rather
                // than switching to a GL backend that can't produce a window at all.
                match probe(Backends::GL) {
                    Some(dt) if dt != wgpu::DeviceType::Cpu => Backends::GL,
                    _ => Backends::DX12,
                }
            }
        });
        create.instance_descriptor.backends = backends;
        // Auto can load another program's dxcompiler.dll without a matching dxil.dll.
        // That fails wgpu's indirect-validation pipeline and loses the device before
        // the first frame (issue #608). FXC uses the Windows-provided compiler runtime.
        create.instance_descriptor.backend_options.dx12.shader_compiler = compiler_override.unwrap_or(Dx12Compiler::Fxc);
        log::info!(
            "Windows graphics: backends={:?}, DX12 compiler={:?}",
            create.instance_descriptor.backends,
            create.instance_descriptor.backend_options.dx12.shader_compiler
        );
    }
}

/// Synchronously asks for the adapter a `backends`-only instance would get, and returns its
/// device type (`Cpu` means a software rasterizer — WARP for DX12, llvmpipe/swiftshader-style
/// for GL — no real GPU behind it). `None` means no adapter exists for that backend at all.
fn probe_adapter_device_type(backends: Backends) -> Option<wgpu::DeviceType> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    Some(adapter.get_info().device_type)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn configured_backends(backend_override: Option<Backends>) -> Backends {
        let mut options = NativeOptions::default();
        configure(&mut options, backend_override, None);
        let WgpuSetup::CreateNew(create) = options.wgpu_options.wgpu_setup else {
            panic!("default native options must create a wgpu instance");
        };
        create.instance_descriptor.backends
    }

    /// `probe_by_backend(dx12, gl)` answers the injected probe per backend, panicking on any
    /// other backend (the production code never asks for one).
    fn probe_by_backend(dx12: Option<wgpu::DeviceType>, gl: Option<wgpu::DeviceType>) -> impl Fn(Backends) -> Option<wgpu::DeviceType> {
        move |backends| match backends {
            Backends::DX12 => dx12,
            Backends::GL => gl,
            other => panic!("unexpected probe backend {other:?}"),
        }
    }

    fn configured_backends_with_probe(probe: impl Fn(Backends) -> Option<wgpu::DeviceType>) -> Backends {
        let mut options = NativeOptions::default();
        configure_with_probe(&mut options, None, None, probe);
        let WgpuSetup::CreateNew(create) = options.wgpu_options.wgpu_setup else {
            panic!("default native options must create a wgpu instance");
        };
        create.instance_descriptor.backends
    }

    #[test]
    fn windows_default_initializes_only_dx12() {
        // eframe's own default (PRIMARY | GL) would initialize OpenGL as well.
        let WgpuSetup::CreateNew(eframe_default) = NativeOptions::default().wgpu_options.wgpu_setup else {
            panic!("default native options must create a wgpu instance");
        };
        assert!(eframe_default.instance_descriptor.backends.contains(Backends::GL));
        // Real-hardware probe on the machine running this test: skip the assertion on a
        // GPU-less host (CI runners, VMs, sandboxes) where DX12 itself can only find WARP.
        if matches!(probe_adapter_device_type(Backends::DX12), Some(dt) if dt != wgpu::DeviceType::Cpu) {
            assert_eq!(configured_backends(None), Backends::DX12);
        }
    }

    #[test]
    fn falls_back_to_gl_when_the_only_dx12_adapter_is_software_but_gl_has_real_hardware() {
        // Matches a real log seen on an Intel HD 4600 (Haswell): DXGI handed back "Microsoft
        // Basic Render Driver" (device_type: Cpu) for a DX12-only instance, even though the
        // machine has a real (if old) GPU and that GPU runs other apps' DX11/OpenGL fine.
        let probe = probe_by_backend(Some(wgpu::DeviceType::Cpu), Some(wgpu::DeviceType::IntegratedGpu));
        assert_eq!(configured_backends_with_probe(probe), Backends::GL);
    }

    #[test]
    fn stays_on_dx12_when_neither_backend_has_real_hardware() {
        // A VM/RDP/sandboxed host with no GPU passthrough: DX12 only finds WARP, and GL's own
        // adapter request fails outright (ancient/software-only GL, e.g. "GL context is 1.1,
        // when 3.3+ is needed"). DX12's software WARP path still renders, unlike a GL backend
        // that can't create an adapter at all — switching to it here left the app exiting with
        // "No suitable graphics adapter found" and no window ever shown.
        for gl in [None, Some(wgpu::DeviceType::Cpu)] {
            let probe = probe_by_backend(Some(wgpu::DeviceType::Cpu), gl);
            assert_eq!(configured_backends_with_probe(probe), Backends::DX12, "gl probe result: {gl:?}");
        }
    }

    #[test]
    fn keeps_dx12_when_the_adapter_is_real_hardware() {
        for kind in [wgpu::DeviceType::DiscreteGpu, wgpu::DeviceType::IntegratedGpu, wgpu::DeviceType::VirtualGpu, wgpu::DeviceType::Other] {
            let probe = probe_by_backend(Some(kind), None);
            assert_eq!(configured_backends_with_probe(probe), Backends::DX12);
        }
    }

    #[test]
    fn keeps_dx12_when_no_adapter_is_found_at_all() {
        let probe = probe_by_backend(None, None);
        assert_eq!(configured_backends_with_probe(probe), Backends::DX12);
    }

    #[test]
    fn explicit_backend_override_skips_the_probe_entirely() {
        // An explicit WGPU_BACKEND must win outright: the probe closure is never called.
        let backends = configured_backends_with_probe_override(Backends::VULKAN, |_| panic!("probe must not run"));
        assert_eq!(backends, Backends::VULKAN);
    }

    fn configured_backends_with_probe_override(backend_override: Backends, probe: impl Fn(Backends) -> Option<wgpu::DeviceType>) -> Backends {
        let mut options = NativeOptions::default();
        configure_with_probe(&mut options, Some(backend_override), None, probe);
        let WgpuSetup::CreateNew(create) = options.wgpu_options.wgpu_setup else {
            panic!("default native options must create a wgpu instance");
        };
        create.instance_descriptor.backends
    }

    #[test]
    fn windows_default_uses_fxc_instead_of_searching_for_dxc() {
        let mut options = NativeOptions::default();
        if let WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup {
            // Auto can find an unrelated DXC without its matching DXIL runtime (issue #608).
            create.instance_descriptor.backend_options.dx12.shader_compiler = Dx12Compiler::Auto;
        }
        configure(&mut options, None, None);
        let WgpuSetup::CreateNew(create) = options.wgpu_options.wgpu_setup else {
            panic!("default native options must create a wgpu instance");
        };
        assert!(matches!(create.instance_descriptor.backend_options.dx12.shader_compiler, Dx12Compiler::Fxc));
    }

    #[test]
    fn explicit_compiler_and_backend_overrides_are_preserved() {
        let backends = Backends::VULKAN | Backends::DX12;
        for compiler in
            [Dx12Compiler::Fxc, Dx12Compiler::Auto, Dx12Compiler::StaticDxc, Dx12Compiler::DynamicDxc { dxc_path: "custom/dxcompiler.dll".into() }]
        {
            let mut options = NativeOptions::default();
            configure(&mut options, Some(backends), Some(compiler.clone()));
            let WgpuSetup::CreateNew(create) = options.wgpu_options.wgpu_setup else {
                panic!("default native options must create a wgpu instance");
            };
            assert_eq!(create.instance_descriptor.backends, backends);
            match (compiler, create.instance_descriptor.backend_options.dx12.shader_compiler) {
                (Dx12Compiler::Fxc, Dx12Compiler::Fxc)
                | (Dx12Compiler::Auto, Dx12Compiler::Auto)
                | (Dx12Compiler::StaticDxc, Dx12Compiler::StaticDxc) => {}
                (Dx12Compiler::DynamicDxc { dxc_path: expected }, Dx12Compiler::DynamicDxc { dxc_path: actual }) => {
                    assert_eq!(actual, expected);
                }
                (expected, actual) => panic!("compiler override changed from {expected:?} to {actual:?}"),
            }
        }
    }

    #[test]
    fn explicit_backend_override_is_preserved() {
        for backends in [Backends::VULKAN, Backends::GL, Backends::DX12, Backends::VULKAN | Backends::DX12, Backends::empty()] {
            assert_eq!(configured_backends(Some(backends)), backends);
        }
    }
}
