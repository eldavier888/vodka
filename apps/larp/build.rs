//! Exports the two data symbols the D3D12 loader reads to pick the Agility
//! SDK's runtime (`src/agility.rs`), and compiles the replacement shaders.
//!
//! The replacement shaders (`shaders/replace/`, its `README.md`) are loaded
//! by the layer from `target/shader-replace/`, compiled. They are compiled
//! here so that no build of the program leaves them out or behind their
//! sources: each `<16 hex>.<stage>.hlsl` into `<16 hex>.<stage>.dxil` when
//! that is missing or older than the source or than any include (`*.hlsli`,
//! `*.h` under `shaders/`); and a `.views` or `.interface` file beside a
//! source is copied beside the output. A file that fails, or is misnamed,
//! fails the build.
//!
//! The compiler is dxc: the one `DXC` names, else on a Windows host the
//! newest of the Windows Kits, else `dxc` on the path. Flags: `-O3` (dxc's
//! default, stated), plus a separate -Od tiled-shadow variant for affected
//! Blackwell drivers. Validation is on and also writes the container's hash
//! (native D3D12 refuses a container without one outside developer mode);
//! `-Qstrip_reflect` drops the reflection part, which no runtime reads.
//!
//! The script runs again when anything under `shaders/` changes, and when
//! the output folder does: a compiled file taken out of it (to see a fault
//! go with a replacement) is put back by the next build. A build that
//! wrote into that folder is therefore followed by one more run of the
//! script, which writes nothing.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

#[path = "build_support/shader_output.rs"]
mod shader_output;
#[path = "build_support/cards.rs"]
mod cards;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build_support/shader_output.rs");
    println!("cargo:rerun-if-changed=build_support/cards.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:d3d12.dll");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    replacements();
    // A host-only fallback PS, not a title shader replacement. Keep it
    // inside the executable, separate from the versioned replacement set.
    let mirror = Path::new("../../shaders/mirror_current.hlsl");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("mirror_current.dxil");
    compile(&dxc(), mirror, &out, "ps_6_0", "-O3", None).unwrap_or_else(|e| panic!("{e}"));
    build_id();
    runtimes();
}

/// The folder Cargo puts the executable in, from a build script's `OUT_DIR`:
/// the parent of the `build` folder above it. Cargo has written
/// `<profile>/build/<crate>-<hash>/out` and, since 1.100,
/// `<profile>/build/<crate>/<hash>/out`, so the depth is not counted.
fn profile_folder(out_dir: &Path) -> Option<&Path> {
    out_dir.ancestors().skip(1).find(|p| p.file_name().is_some_and(|n| n == "build")).and_then(Path::parent)
}

/// Fork: a plain `cargo build` (a launcher's source build) leaves out what a
/// release zip carries beside the executable, and the program then stops at
/// its first D3D12 call (0x887E0003) or, on a card without mesh shaders,
/// draws nothing of the world. This puts in place what is missing:
///
/// - the Direct3D runtime, DLSS and Streamline (`scripts\get-runtimes.ps1`,
///   pinned SHA-256 downloads from the publishers), each when its main file
///   (`D3D12\D3D12Core.dll`, `dlss\nvngx_dlss.dll`, `streamline\sl.interposer.dll`)
///   is not there;
/// - on a card without mesh shaders (GTX 9 / 10, TITAN X / V, by the display
///   adapter's name): the mesh shader patch from `third-party\meshemu`
///   (`d3d12.dll` and its `meshemu\` folder, prebuilt in this repository),
///   copied again when the repository's differs, with `ambient-live.txt`
///   (unless the player changed the copy). No other card gets the patch;
/// - FidelityFX, XeSS and SDL3, as the card has a use for them
///   ([`cards::optional_runtimes`]).
///
/// A step that worked says so in the build script's output (`cargo build
/// -vv`); one that fails is a build warning, never a failed build. `VODKA_SKIP_RUNTIMES` (any value)
/// turns all of it off.
fn runtimes() {
    println!("cargo:rerun-if-env-changed=VODKA_SKIP_RUNTIMES");
    if !cfg!(windows)
        || std::env::var_os("VODKA_SKIP_RUNTIMES").is_some()
        || std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
    {
        return;
    }
    let Some(dest) = std::env::var_os("OUT_DIR").map(PathBuf::from).and_then(|out| profile_folder(&out).map(Path::to_path_buf))
    else {
        return;
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    // Each part on its own: one whose download failed is tried again at the
    // next build, though the others are there.
    for (component, there) in [
        ("D3D12", dest.join("D3D12").join("D3D12Core.dll")),
        ("DLSS", dest.join("dlss").join("nvngx_dlss.dll")),
        ("Streamline", dest.join("streamline").join("sl.interposer.dll")),
    ] {
        println!("cargo:rerun-if-changed={}", there.display());
        if !there.is_file() {
            report(component, &dest, get_runtimes(&repo, &dest, component));
        }
    }
    let patch = dest.join("d3d12.dll");
    let shipped = repo.join("third-party").join("meshemu");
    let light_file = repo.join("ambient-live.txt");
    println!("cargo:rerun-if-changed={}", shipped.display());
    println!("cargo:rerun-if-changed={}", light_file.display());
    // The stand-in light's tested values, which `bundled_defaults` names. A
    // newer one replaces the copy there unless the player changed that copy.
    let light = || {
        if patch.is_file() {
            report_change("indirect light settings", &dest, update_unless_edited(&light_file, &dest.join("ambient-live.txt")));
        }
    };
    light();
    let names = adapter_names();
    // A newer patch in the repository reaches a build that has one already.
    if let Some(card) = cards::without_mesh_shaders(&names) {
        let copied = copy_if_changed(&shipped.join("d3d12.dll"), &patch)
            .and_then(|one| Ok(one | copy_folder(&shipped.join("meshemu"), &dest.join("meshemu"))?))
            // The patch looks for its converter in tools\ beside itself (release
            // zips carry both); without it a converted draw is never made.
            .and_then(|one| Ok(one | copy_folder(&shipped.join("meshemu").join("tools"), &dest.join("tools"))?))
            .map_err(|e| e.to_string());
        report_change(&format!("mesh shader patch for {card}"), &dest, copied);
        light();
    }
    // One at a time: a download that fails leaves the others their turn.
    for component in cards::optional_runtimes(&names) {
        let there = match component {
            "FSR" => dest.join("fsr").join("amd_fidelityfx_loader_dx12.dll"),
            "XeSS" => dest.join("xess").join("libxess.dll"),
            _ => dest.join("SDL3.dll"),
        };
        if !there.is_file() {
            report(component, &dest, get_runtimes(&repo, &dest, component));
        }
    }
}

/// [`report`] for a copy that may have found nothing to change.
fn report_change(what: &str, dest: &Path, done: Result<bool, String>) {
    match done {
        Ok(false) => {}
        done => report(what, dest, done.map(|_| ())),
    }
}

/// Copies `from` to `to` when their bytes differ; whether it copied.
fn copy_if_changed(from: &Path, to: &Path) -> std::io::Result<bool> {
    let new = std::fs::read(from)?;
    if std::fs::read(to).is_ok_and(|old| old == new) {
        return Ok(false);
    }
    std::fs::write(to, new)?;
    Ok(true)
}

/// Copies `from` to `to` when `to` is missing or still holds what was last
/// copied there (`<to>.shipped`): a file the player changed is kept.
fn update_unless_edited(from: &Path, to: &Path) -> Result<bool, String> {
    let new = std::fs::read(from).map_err(|e| e.to_string())?;
    let mut mark = to.as_os_str().to_owned();
    mark.push(".shipped");
    let mark = PathBuf::from(mark);
    match (std::fs::read(to), std::fs::read(&mark)) {
        (Ok(old), _) if old == new => {
            std::fs::write(&mark, &new).map_err(|e| e.to_string())?;
            return Ok(false);
        }
        // There before marks were kept (copied whole by an older build) or
        // edited since the last copy: the player's.
        (Ok(_), Err(_)) => return Ok(false),
        (Ok(old), Ok(last)) if old != last => return Ok(false),
        _ => {}
    }
    std::fs::write(to, &new).and_then(|()| std::fs::write(&mark, &new)).map_err(|e| e.to_string())?;
    Ok(true)
}

fn report(what: &str, dest: &Path, done: Result<(), String>) {
    match done {
        Ok(()) => println!("{what}: put in {}", dest.display()),
        Err(e) => println!("cargo:warning={what}: not put in place ({e}); see scripts\\get-runtimes.ps1"),
    }
}

/// `scripts\get-runtimes.ps1 -Destination <dest> -Components <components>`.
fn get_runtimes(repo: &Path, dest: &Path, components: &str) -> Result<(), String> {
    let quoted = |p: &Path| p.display().to_string().replace('\'', "''");
    let script = repo.join("scripts").join("get-runtimes.ps1");
    let command = format!("& '{}' -Destination '{}' -Components {components}", quoted(&script), quoted(dest));
    let run = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &command])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("powershell did not start: {e}"))?;
    if run.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&run.stderr);
    Err(said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no message").trim().to_string())
}

/// The names of this PC's display adapters, as Windows has them; none when it
/// does not answer.
fn adapter_names() -> Vec<String> {
    let run = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", "(Get-CimInstance Win32_VideoController).Name"])
        .stdin(std::process::Stdio::null())
        .output();
    let Ok(run) = run else { return Vec::new() };
    String::from_utf8_lossy(&run.stdout).lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// Copies the files of `from` that differ into `to`; whether any did.
fn copy_folder(from: &Path, to: &Path) -> std::io::Result<bool> {
    std::fs::create_dir_all(to)?;
    let mut copied = false;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        copied |= if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?
        } else {
            copy_if_changed(&entry.path(), &target)?
        };
    }
    Ok(copied)
}

/// Embeds `VODKA_BUILD_ID` (set by `scripts/build-release.ps1` to the commit
/// and a per-build nonce; `dev` otherwise) as `BUILD_ID` in `main.rs`. The
/// release script looks for that exact text in the executable it packages,
/// so it cannot ship an executable left over from an earlier build.
fn build_id() {
    println!("cargo:rerun-if-env-changed=VODKA_BUILD_ID");
    let id = std::env::var("VODKA_BUILD_ID").ok().filter(|v| !v.is_empty());
    println!("cargo:rustc-env=VODKA_BUILD_ID={}", id.as_deref().unwrap_or("dev"));
}

/// A replacement's stage names and dxc's target profiles.
const STAGES: [(&str, &str); 4] = [("compute", "cs_6_6"), ("pixel", "ps_6_6"), ("vertex", "vs_6_6"), ("mesh", "ms_6_6")];

/// The target profile of a file named `<16 hex>.<stage>` (without its
/// extension); `None` for any other name.
fn profile(name: &str) -> Option<&'static str> {
    let (hash, stage) = name.split_once('.')?;
    if hash.len() != 16 || !hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    STAGES.iter().find(|(s, _)| *s == stage).map(|(_, p)| *p)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The newest include under `dir`, by modification time.
fn newest_include(dir: &Path, newest: &mut Option<SystemTime>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            newest_include(&path, newest);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("hlsli" | "h")) {
            *newest = (*newest).max(modified(&path));
        }
    }
}

fn dxc() -> PathBuf {
    if let Some(named) = std::env::var_os("DXC").filter(|d| !d.is_empty()) {
        return named.into();
    }
    #[cfg(windows)]
    {
        let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
        let mut found: Vec<PathBuf> = std::fs::read_dir(kits)
            .into_iter()
            .flatten()
            .flatten()
            .map(|version| version.path().join("x64").join("dxc.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        found.sort();
        if let Some(newest) = found.pop() {
            return newest;
        }
    }
    "dxc".into()
}

/// The forms a source has beside its full one are compiled with a word defined:
/// this one gives `<16 hex>.<stage>.miss.dxil`, which the layer takes under
/// `LARP_RT_MISS=1`.
const MISS: &str = "LARP_RT_MISS";
/// `<16 hex>.<stage>.intel.dxil`, for an Intel card under Windows. Compiled
/// where the PC has an Arc, or `VODKA_INTEL_SHADERS` is set: they are some of
/// the longest to compile, and no other card takes them. Only the three shaders
/// whose shared ray-query walks Intel's compiler cannot make have one now: the
/// committed-hit guards this word once switched on are in every form (as upstream
/// v0.8.0 d6710c42 guards them on every card).
const INTEL: &str = "LARP_COMMITTED_GUARD";

/// Whether `source` has the form of `word`: its text names it, itself or in an
/// include of the same folder.
fn has_form(source: &Path, word: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(source) else {
        return false;
    };
    if text.contains(word) {
        return true;
    }
    let dir = source.parent().unwrap_or(Path::new("."));
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("#include"))
        .filter_map(|rest| rest.trim().strip_prefix('"').and_then(|r| r.split('"').next()))
        .any(|inc| std::fs::read_to_string(dir.join(inc)).is_ok_and(|t| t.contains(word)))
}

/// One file compiled; written beside the output and renamed, so a reader
/// never sees half a file, and on failure the old output stays. `opt` is the
/// optimisation argument (`-O3`, or `-Od` for the shader a driver cannot
/// compile optimised); `form` is the form to compile ([`MISS`], [`INTEL`]).
fn compile(dxc: &Path, from: &Path, to: &Path, profile: &str, opt: &str, form: Option<&str>) -> Result<(), String> {
    let part = to.with_extension("dxil.part");
    let mut cmd = Command::new(dxc);
    cmd.args(["-nologo", "-T", profile, "-E", "main", "-HV", "2021", opt, "-Qstrip_reflect"]);
    if let Some(form) = form {
        cmd.args(["-D", &format!("{form}=1")]);
        if form == INTEL {
            // Three of them are older forms that name `float16_t`.
            cmd.arg("-enable-16bit-types");
        }
    }
    let run = cmd
        .arg(from)
        .arg("-Fo")
        .arg(&part)
        .output()
        .map_err(|e| format!("dxc ({}) did not start: {e}; name the compiler in DXC", dxc.display()))?;
    if !run.status.success() {
        return Err(format!("{}:\n{}", from.display(), String::from_utf8_lossy(&run.stderr)));
    }
    std::fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display()))
}

/// The loader checks beside the executable and two directories above it.
/// Only the usual `target/<triple>/<profile>` layout reaches the packager's
/// shader folder that way. Stage the same files beside other Cargo builds.
fn stage_replacements(out: &Path, built: &[PathBuf]) {
    let cargo_out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let Some(bin) = profile_folder(&cargo_out) else {
        println!("cargo:warning=Cannot locate the profile folder from {}", cargo_out.display());
        return;
    };
    if bin.ancestors().nth(2) == out.parent() {
        return;
    }
    let dir = bin.join("shader-replace");
    println!("cargo:rerun-if-changed={}", dir.display());
    let stage = |dir: &Path, files: &[PathBuf]| {
        if !shader_output::stage(dir, files).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            println!("cargo:warning=Leaving custom shader folder intact: {}", dir.display());
            return false;
        }
        true
    };
    if stage(&dir, built) {
        let sidecar = out.join("nvidia-od").join("191ecaed66eea3b1.compute.dxil");
        if sidecar.is_file() {
            stage(&dir.join("nvidia-od"), &[sidecar]);
        }
    }
}

// The output directory is locked across builds. Within a build every job
// owns a distinct destination (and staging file). Limit parallel DXC memory
// use even on large machines, and keep cargo -j1 serial.
fn compile_pending(jobs: Vec<(&Path, PathBuf, &str, &str, Option<&str>)>, failed: &mut Vec<String>) {
    if jobs.is_empty() {
        return;
    }
    let compiler = dxc();
    let workers = std::env::var("NUM_JOBS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 4)
        .min(jobs.len());
    let queue = std::sync::Mutex::new(jobs.into_iter());
    let worker = || {
        std::iter::from_fn(|| queue.lock().unwrap().next())
            .filter_map(|(from, to, profile, opt, form)| compile(&compiler, from, &to, profile, opt, form).err())
            .collect::<Vec<_>>()
    };
    std::thread::scope(|scope| {
        let others: Vec<_> = (1..workers).map(|_| scope.spawn(worker)).collect();
        failed.extend(worker());
        for handle in others {
            failed.extend(handle.join().unwrap());
        }
    });
    failed.sort_unstable();
}

fn replacements() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let shaders = repo.join("shaders");
    let sources = shaders.join("replace");
    let out = repo.join("target").join("shader-replace");
    println!("cargo:rerun-if-changed={}", shaders.display());
    println!("cargo:rerun-if-changed={}", out.display());
    println!("cargo:rerun-if-env-changed=DXC");
    let Ok(entries) = std::fs::read_dir(&sources) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    files.sort();
    std::fs::create_dir_all(&out).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    // Debug, release and cross-target builds share this output, even with
    // separate Cargo target directories. Serialize the freshness check and
    // publication so another build cannot rename the same DXC staging file.
    let guard = std::fs::File::options().create(true).truncate(false).read(true).write(true)
        .open(repo.join("target").join("shader-replace.lock"))
        .expect("open shader replacement build lock");
    guard.lock().expect("lock shader replacement outputs");
    let mut include = None;
    newest_include(&shaders, &mut include);
    println!("cargo:rerun-if-env-changed=VODKA_INTEL_SHADERS");
    let intel = std::env::var_os("VODKA_INTEL_SHADERS").is_some() || cards::intel_arc(&adapter_names());
    let mut jobs = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut built = Vec::new();
    for path in &files {
        let (Some(name), Some(kind)) =
            (path.file_stem().and_then(|s| s.to_str()), path.extension().and_then(|e| e.to_str()))
        else {
            continue;
        };
        if !matches!(kind, "hlsl" | "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs") {
            continue;
        }
        let Some(profile) = profile(name) else {
            failed.push(format!("{}: not named <16 hex digits>.<compute|pixel|vertex|mesh>.{kind}", path.display()));
            continue;
        };
        let from = modified(path);
        let extension = if kind == "hlsl" { "dxil" } else { kind };
        let to = out.join(format!("{name}.{extension}"));
        built.push(to.clone());
        if kind != "hlsl" {
            if modified(&to) < from
                && let Err(e) = std::fs::copy(path, &to)
            {
                failed.push(format!("{}: {e}", to.display()));
            }
            continue;
        }
        let fresh = |to: &Path| modified(to).is_some_and(|made| Some(made) >= from && Some(made) >= include);
        if !fresh(&to) {
            jobs.push((path.as_path(), to.clone(), profile, "-O3", None));
        }
        if name == "191ecaed66eea3b1.compute" {
            let dir = out.join("nvidia-od");
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
            println!("cargo:rerun-if-changed={}", dir.display());
            let od = dir.join(format!("{name}.dxil"));
            if !fresh(&od) {
                jobs.push((path.as_path(), od, profile, "-Od", None));
            }
        }
        for (word, suffix) in [(MISS, "miss"), (INTEL, "intel")] {
            if (word == INTEL && !intel) || !has_form(path, word) {
                continue;
            }
            let to = out.join(format!("{name}.{suffix}.dxil"));
            built.push(to.clone());
            if !fresh(&to) {
                jobs.push((path.as_path(), to, profile, "-O3", Some(word)));
            }
        }
    }
    compile_pending(jobs, &mut failed);
    assert!(failed.is_empty(), "replacement shaders:\n{}", failed.join("\n"));
    stage_replacements(&out, &built);
}
