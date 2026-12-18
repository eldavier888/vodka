//! `vodka report` (plan item 48): one text file to send when asking for help,
//! with what this PC is, every `LARP_*` in effect, each title's settings
//! files, the end of its crash log, and the end of the log file
//! (`LARP_LOG_FILE`, when one is set). Nothing is sent anywhere: the file is
//! written beside the program and its path printed.

use std::fmt::Write as _;
use std::path::Path;

/// The most of a log or crash log taken: its end.
const TAIL_BYTES: usize = 128 << 10;

/// The end of a file, from a line's start.
fn tail(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let from = bytes.len().saturating_sub(TAIL_BYTES);
    let text = String::from_utf8_lossy(&bytes[from..]).into_owned();
    Some(if from > 0 { text.split_once('\n').map_or(text.clone(), |(_, rest)| rest.to_owned()) } else { text })
}

fn section(out: &mut String, title: &str, body: &str) {
    let _ = writeln!(out, "\n===== {title} =====\n{}", body.trim_end());
}

pub fn run() -> anyhow::Result<()> {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "VODKA report: vodka {} (build {})",
        crate::whats_new::version().unwrap_or(env!("CARGO_PKG_VERSION")),
        env!("VODKA_BUILD_ID")
    );
    section(&mut out, "this PC", &larp_gpu::setup::lines().join("\n"));
    let mut set: Vec<String> = std::env::vars()
        .filter(|(k, _)| k.starts_with("LARP_"))
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    set.sort();
    section(&mut out, "LARP_* in effect here (a launcher may set others for the game)", &set.join("\n"));
    let cfg = larp_core::Config::load()?;
    let titles = std::fs::read_dir(&cfg.data_dir).into_iter().flatten().flatten().filter(|e| e.path().is_dir());
    for title in titles {
        let dir = title.path();
        let name = title.file_name().to_string_lossy().into_owned();
        for file in ["settings.ini", "bindings.ini"] {
            if let Ok(text) = std::fs::read_to_string(dir.join(file)) {
                section(&mut out, &format!("{name}\\{file}"), &text);
            }
        }
        if let Some(text) = tail(&dir.join("temp").join("crashes.log")) {
            section(&mut out, &format!("{name}\\temp\\crashes.log (its end)"), &text);
        }
    }
    if let Some(log) = std::env::var_os("LARP_LOG_FILE")
        && let Some(text) = tail(Path::new(&log))
    {
        section(&mut out, &format!("{} (its end)", Path::new(&log).display()), &text);
    }
    let dir = std::env::current_exe()?.parent().map(Path::to_path_buf).unwrap_or_default();
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let file = dir.join(format!("vodka-report-{secs}.txt"));
    std::fs::write(&file, out)?;
    println!("report written: {}", file.display());
    println!("It holds this PC's description, your settings and the end of the logs; read it before you share it.");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_tail_starts_at_a_line() {
        let dir = std::env::temp_dir().join(format!("larp-report-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("log.txt");
        let line = "x".repeat(99) + "\n";
        std::fs::write(&file, line.repeat(3000)).unwrap();
        let tail = super::tail(&file).unwrap();
        assert!(tail.len() <= super::TAIL_BYTES);
        assert!(tail.starts_with('x') && tail.lines().all(|l| l.len() == 99));
        std::fs::write(&file, "short\n").unwrap();
        assert_eq!(super::tail(&file).unwrap(), "short\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
