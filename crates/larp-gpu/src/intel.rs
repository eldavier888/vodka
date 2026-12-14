//! What is done for an Intel card under Windows only ([`on`]): its driver
//! loses the device, or its compiler ends the process, without these. Ported
//! from LarpCity #6591, which names where each was found: MaxiMaster3557's
//! cnf-larp-arc-b580, Arc VI's larp-on-arc, emil-011, Zum0DePapaya. The
//! translator's and the replacement shaders' forms follow the same flag
//! (`larp_shader::emit::host_is_intel`).
//!
//! Left out on purpose: LarpCity's allocator per list (its B570 and B580
//! testers ran at 3 fps with it and 20 to 25 without, and stayed up), and the
//! emulated barycentrics the A-series needs.
//!
//! `LARP_ARC_FIXES=0` turns all of it off.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::ID3DBlob;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::{Interface, s};

/// Intel's PCI vendor id.
const VENDOR: u32 = 0x8086;

/// 0: no Intel card under Windows; 1: one; 2: one of the A-series' kind.
static HOST: AtomicU8 = AtomicU8::new(0);

fn kind_of(vendor: u32, device: u32, wine: bool, switch: Option<&str>) -> u8 {
    if vendor != VENDOR || wine || matches!(switch.map(str::trim), Some("0" | "off" | "false" | "no")) {
        return 0;
    }
    // A310 to A770 (0x56xx), and Meteor and Arrow Lake's graphics (0x7dxx).
    if matches!(device & 0xff00, 0x5600 | 0x7d00) { 2 } else { 1 }
}

/// Records the host's card. Before any translation, cache key or queue.
pub(crate) fn set_host(vendor: u32, device: u32) {
    let switch = std::env::var("LARP_ARC_FIXES").ok();
    let kind = kind_of(vendor, device, crate::host::on_wine(), switch.as_deref());
    HOST.store(kind, Ordering::Relaxed);
    larp_shader::emit::set_host_intel(kind != 0);
}

/// Whether the host is an Intel card under Windows.
pub(crate) fn on() -> bool {
    HOST.load(Ordering::Relaxed) != 0
}

/// Whether it is one but for the A-series, which some of this only slows down
/// (measured on an A580 and an A750).
pub(crate) fn xe2() -> bool {
    HOST.load(Ordering::Relaxed) == 1
}

/// The runtime's background shader work is turned off: the compiler it drives
/// grew by gigabytes a minute on an A750 and then removed the device.
pub(crate) fn prepare(device: &ID3D12Device) {
    if !on() {
        return;
    }
    let background = device.cast::<ID3D12Device6>().and_then(|device| {
        // SAFETY: a live device; no optional argument.
        unsafe {
            device.SetBackgroundProcessingMode(
                D3D12_BACKGROUND_PROCESSING_MODE_DISABLE_BACKGROUND_WORK,
                D3D12_MEASUREMENTS_ACTION_KEEP_ALL,
                None,
                None,
            )
        }
    });
    tracing::info!(
        a_series = !xe2(),
        background_work_off = background.is_ok(),
        "host device: Intel card, its workarounds are on (LARP_ARC_FIXES)"
    );
}

/// Sums the auto-exposure's histograms with atomics, into buffers the dispatch
/// before it clears: the title puts no barrier between the two.
const EXPOSURE_SUMS: &str = "214cae4f6e1ef745";
/// Meters the exposure from those sums.
const EXPOSURE_METERS: &str = "e622b718b6d9b057";

/// Ahead of a dispatch of program `hash`: the waits the exposure needs, or the
/// picture turns white from a scene cut on (larp #1156).
pub(crate) fn before_dispatch(list: &crate::host::HostList, hash: &str) {
    if !on() {
        return;
    }
    let (flush, wait) = exposure(hash, xe2());
    if flush || wait {
        crate::barriers::exposure(list, flush, wait);
    }
}

fn exposure(hash: &str, xe2: bool) -> (bool, bool) {
    let sums = hash == EXPOSURE_SUMS;
    (xe2 && (sums || hash == EXPOSURE_METERS), sums)
}

/// The blend of a colour target the title masks off altogether: every channel
/// written with what is there. Intel's compiler reads a null pointer for a
/// pixel shader with a discard whose target has write mask 0.
pub(crate) const KEEP_WHAT_IS_THERE: D3D12_RENDER_TARGET_BLEND_DESC = D3D12_RENDER_TARGET_BLEND_DESC {
    BlendEnable: windows::core::BOOL(1),
    LogicOpEnable: windows::core::BOOL(0),
    SrcBlend: D3D12_BLEND_ZERO,
    DestBlend: D3D12_BLEND_ONE,
    BlendOp: D3D12_BLEND_OP_ADD,
    SrcBlendAlpha: D3D12_BLEND_ZERO,
    DestBlendAlpha: D3D12_BLEND_ONE,
    BlendOpAlpha: D3D12_BLEND_OP_ADD,
    LogicOp: D3D12_LOGIC_OP_NOOP,
    RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
};

/// After a mesh draw: a plain vertex pipeline is bound in the mesh pipeline's
/// place, as the card hangs when anything else (a copy, a clear, a barrier, the
/// list's close) is recorded with a mesh pipeline bound. Whether one was: the
/// caller's pipeline is to be set again then.
pub(crate) fn leave_mesh(list: &ID3D12GraphicsCommandList) -> bool {
    if !on() {
        return false;
    }
    let Some(rest) = rest() else { return false };
    // SAFETY: an open list and a live pipeline, kept for the run.
    unsafe { list.SetPipelineState(&rest.0) };
    true
}

struct Rest(ID3D12PipelineState);
// SAFETY: D3D12 pipelines are free-threaded.
unsafe impl Send for Rest {}
// SAFETY: as above.
unsafe impl Sync for Rest {}

fn rest() -> Option<&'static Rest> {
    static REST: OnceLock<Option<Rest>> = OnceLock::new();
    REST.get_or_init(|| {
        crate::host::host()
            .ok_or_else(windows::core::Error::empty)
            .and_then(|h| make_rest(&h.device))
            .inspect_err(|e| tracing::warn!(error = %e, "Intel card: no rest pipeline, mesh pipelines stay bound"))
            .ok()
    })
    .as_ref()
}

fn make_rest(device: &ID3D12Device) -> windows::core::Result<Rest> {
    const SOURCE: &str = "[RootSignature(\"\")] float4 vs() : SV_Position { return float4(2, 2, 2, 1); }";
    let mut code: Option<ID3DBlob> = None;
    // SAFETY: the source, the names and the blob's bytes live through the calls.
    unsafe {
        D3DCompile(
            SOURCE.as_ptr().cast(),
            SOURCE.len(),
            s!("rest"),
            None,
            None,
            s!("vs"),
            s!("vs_5_1"),
            0,
            0,
            &mut code,
            None,
        )?;
        let vs = code.ok_or_else(windows::core::Error::empty)?;
        // The root signature is the one in the shader.
        let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            VS: D3D12_SHADER_BYTECODE { pShaderBytecode: vs.GetBufferPointer(), BytecodeLength: vs.GetBufferSize() },
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_POINT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        device.CreateGraphicsPipelineState(&desc).map(Rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_intel_card_under_windows_is_taken() {
        for (device, kind) in [(0xe20b, 1), (0xe20c, 1), (0x64a0, 1), (0x56a0, 2), (0x56a1, 2), (0x7d55, 2)] {
            assert_eq!(kind_of(VENDOR, device, false, None), kind, "{device:#06x}");
            assert_eq!(kind_of(VENDOR, device, true, None), 0, "{device:#06x} under Wine");
            assert_eq!(kind_of(VENDOR, device, false, Some(" 0 ")), 0, "{device:#06x} turned off");
            assert_eq!(kind_of(VENDOR, device, false, Some("1")), kind, "{device:#06x} asked for");
            for other in [0x10de, 0x1002, 0x1414] {
                assert_eq!(kind_of(other, device, false, Some("1")), 0);
            }
        }
    }

    #[test]
    fn the_exposure_waits_are_for_its_two_programs() {
        assert_eq!(exposure(EXPOSURE_SUMS, true), (true, true));
        assert_eq!(exposure(EXPOSURE_SUMS, false), (false, true));
        assert_eq!(exposure(EXPOSURE_METERS, true), (true, false));
        assert_eq!(exposure(EXPOSURE_METERS, false), (false, false));
        assert_eq!(exposure("d511f57ab09c0a90", true), (false, false));
    }

    #[test]
    #[ignore = "needs a D3D12 device"]
    fn the_rest_pipeline_is_made() {
        let host = crate::host::host().expect("a host device");
        make_rest(&host.device).expect("the rest pipeline");
    }
}
