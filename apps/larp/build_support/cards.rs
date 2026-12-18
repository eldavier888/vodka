//! What a source build fetches for the PC's display adapters, by the names
//! Windows gives them. Shared by `build.rs` and `tests/cards.rs`.

/// Families without mesh shaders that the patch is for: GTX 9 / 10, TITAN X /
/// Xp / V, GT 1030, Quadro M / P, and GeForce MX 100-300 (Maxwell, Pascal).
/// The same list as `larp_gpu::console::without_mesh_shaders`.
pub fn lacks_mesh_shaders(name: &str) -> bool {
    ["GTX 10", "GTX 9", "TITAN X", "TITAN V", "GT 10", "Quadro M", "Quadro P", "MX1", "MX2", "MX3"]
        .iter()
        .any(|family| name.contains(family))
}

/// Cards with mesh shaders: RTX (GeForce, Quadro, RTX A), GTX 16, Intel Arc,
/// Radeon RX 6000 and newer.
fn has_mesh_shaders(name: &str) -> bool {
    ["RTX", "GTX 16", "Arc", "RX 6", "RX 7", "RX 9"].iter().any(|family| name.contains(family))
}

/// The adapter that needs the mesh shader patch: one of a family without mesh
/// shaders, when no adapter of this PC has them. A spare GTX 1080 beside an
/// RTX (the RTX makes the device) gets no patch.
pub fn without_mesh_shaders(names: &[String]) -> Option<&String> {
    if names.iter().any(|name| has_mesh_shaders(name)) {
        return None;
    }
    names.iter().find(|name| lacks_mesh_shaders(name))
}
/// Whether one of the adapters is an Intel Arc.
pub fn intel_arc(names: &[String]) -> bool {
    names.iter().any(|name| name.contains("Intel") && name.contains("Arc"))
}

/// The optional runtimes (`scripts\get-runtimes.ps1` components) for these
/// adapters, past Direct3D, DLSS and Streamline:
///
/// - FSR, unless there is an RTX 40 or 50: every other card has no DLSS frame
///   generation, and all but the RTX 20 and 30 have no DLSS at all;
/// - XeSS for an Intel Arc;
/// - SDL3 always: PlayStation pads on any PC.
pub fn optional_runtimes(names: &[String]) -> Vec<&'static str> {
    let any = |word: &str| names.iter().any(|name| name.contains(word));
    let mut wanted = Vec::new();
    if !any("RTX 40") && !any("RTX 50") {
        wanted.push("FSR");
    }
    if intel_arc(names) {
        wanted.push("XeSS");
    }
    wanted.push("SDL3");
    wanted
}
