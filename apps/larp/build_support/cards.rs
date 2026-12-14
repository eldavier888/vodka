//! What a source build fetches for the PC's display adapters, by the names
//! Windows gives them. Shared by `build.rs` and `tests/cards.rs`.

/// The first adapter of a family without mesh shaders (GTX 9 / 10, TITAN X /
/// V), which needs the mesh shader patch.
pub fn without_mesh_shaders(names: &[String]) -> Option<&String> {
    names.iter().find(|name| ["GTX 10", "GTX 9", "TITAN X", "TITAN V"].iter().any(|family| name.contains(family)))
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
