//! What changed, in plain words and the player's language.
//!
//! The notes are `whats-new/<language>.md`, the newest version first. A launcher
//! shows what this program prints, so the versions the player has not seen are
//! printed once at the start of a game, and the version alone at every other.

use std::path::Path;

use larp_core::config::Config;

/// Versions shown to a player who has seen none.
const FEW: usize = 5;

/// A language's code and its notes.
type Notes = (&'static str, &'static str);

macro_rules! notes {
    ($($code:literal),+ $(,)?) => { &[$(($code, include_str!(concat!("../../../whats-new/", $code, ".md")))),+] };
}

/// English first: the language of everyone whose own is not here.
const ALL: &[Notes] = notes![
    "en", "ar", "ca", "de", "es", "fa", "fr", "gl", "it", "ja", "ko", "nl", "pl", "pt", "ro", "ru", "th", "tr",
    "uk", "zh-Hans", "zh-Hant",
];

/// This build's version as the notes name it (`<VODKA version>.<ours>`): the newest.
pub fn version() -> Option<&'static str> {
    versions(ALL[0].1).next().map(|(version, _)| version)
}

/// The notes for a language tag (`fr`, `pt-BR`, `zh-TW`).
fn notes_for(tag: &str) -> Option<Notes> {
    let tag = tag.trim().replace('_', "-").to_ascii_lowercase();
    let language = tag.split('-').next().unwrap_or_default();
    let code = match language {
        "zh" if ["hant", "tw", "hk", "mo"].iter().any(|place| tag.split('-').any(|part| part == *place)) => "zh-Hant",
        "zh" => "zh-Hans",
        other => other,
    };
    ALL.iter().find(|(c, _)| *c == code).copied()
}

/// The language Windows shows itself in.
#[cfg(windows)]
fn windows_language() -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
        fn LCIDToLocaleName(locale: u32, name: *mut u16, len: i32, flags: u32) -> i32;
    }
    let mut name = [0u16; 85];
    // SAFETY: plain calls; `name` is writable for the length given.
    let written = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage().into(), name.as_mut_ptr(), name.len() as i32, 0) };
    (written > 1).then(|| String::from_utf16_lossy(&name[..written as usize - 1]))
}

#[cfg(not(windows))]
fn windows_language() -> Option<String> {
    std::env::var("LANG").ok()
}

/// The language AmericasLauncher is set to, from its settings (`log` is the
/// file it has the game write to, in the folder beside them).
fn launcher_language(log: &Path) -> Option<String> {
    let settings = std::fs::read_to_string(log.parent()?.parent()?.join("config.json")).ok()?;
    language_setting(&settings).map(str::to_owned)
}

/// The value of the `"Language"` line of those settings.
fn language_setting(settings: &str) -> Option<&str> {
    let value = settings.split_once("\"Language\"")?.1.trim_start().strip_prefix(':')?.trim_start();
    value.strip_prefix('"')?.split('"').next()
}

/// The versions and their notes, newest first.
fn versions(notes: &str) -> impl Iterator<Item = (&str, Vec<&str>)> {
    notes.split("\n## ").skip(1).map(|part| {
        let mut lines = part.lines();
        let version = lines.next().unwrap_or_default().trim();
        (version, lines.filter_map(|line| line.strip_prefix("- ")).collect())
    })
}

fn title(notes: &str) -> &str {
    notes.lines().next().unwrap_or_default().trim_start_matches(['#', ' '])
}

/// The lines for a player who last saw version `seen`: nothing new, the
/// version; else every version since. With none seen, or one long gone, the
/// newest few and not the whole history.
fn lines(notes: &str, seen: Option<&str>) -> Vec<String> {
    let all: Vec<_> = versions(notes).collect();
    let Some(&(newest, _)) = all.first() else { return Vec::new() };
    let new = seen
        .and_then(|seen| all.iter().position(|(version, _)| *version == seen))
        .unwrap_or(all.len().min(FEW));
    let mut out = vec![format!("vodka          {newest}")];
    if new > 0 {
        out.push(String::new());
        out.push(format!("=== {} ===", title(notes)));
        for (version, changes) in &all[..new] {
            out.push(version.to_string());
            out.extend(changes.iter().map(|change| format!("  - {change}")));
        }
        out.push(String::new());
    }
    out
}

/// Says the version, and what is new since the last start. Nothing here can
/// stop a game: what cannot be read or written is passed over.
pub fn at_start() {
    let log = std::env::var_os("AL_LOG");
    let tag = log.as_deref().and_then(|log| launcher_language(Path::new(log))).or_else(windows_language);
    let (_, notes) = tag.as_deref().and_then(notes_for).unwrap_or(ALL[0]);
    let mark = Config::load().ok().map(|config| config.data_dir.join("whats-new.txt"));
    let seen = mark.as_deref().and_then(|mark| std::fs::read_to_string(mark).ok());
    // The launcher shows colours; a plain log file would show their codes.
    let (on, off) = if log.is_some() { ("\u{1b}[92m", "\u{1b}[0m") } else { ("", "") };
    let lines = lines(notes, seen.as_deref().map(str::trim));
    for line in &lines {
        larp_core::out::stdout(format_args!("{on}{line}{off}"));
    }
    let newest = versions(notes).next().map(|(version, _)| version);
    if let (Some(mark), Some(newest)) = (mark, newest)
        && seen.as_deref().map(str::trim) != Some(newest)
    {
        let _ = mark.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(mark, newest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version added in one language only would leave the others behind.
    #[test]
    fn every_language_has_the_same_versions_and_as_many_notes() {
        let shape = |notes| versions(notes).map(|(v, c)| (v.to_owned(), c.len())).collect::<Vec<_>>();
        let english = shape(ALL[0].1);
        assert!(!english.is_empty() && english.iter().all(|(_, notes)| *notes > 0));
        for (code, notes) in ALL {
            assert_eq!(shape(notes), english, "{code}");
            assert!(!title(notes).is_empty(), "{code}");
            assert_eq!(notes.lines().filter(|l| l.starts_with('-')).count(), english.iter().map(|e| e.1).sum::<usize>(), "{code}");
        }
    }

    #[test]
    fn the_newest_version_belongs_to_the_version_it_is_built_on() {
        let (newest, _) = versions(ALL[0].1).next().unwrap();
        assert!(newest.starts_with(concat!(env!("CARGO_PKG_VERSION"), ".")), "{newest}");
    }

    #[test]
    fn languages_are_found_by_the_tags_windows_and_the_launcher_use() {
        for (tag, code) in [
            ("en-US", "en"), ("fr-CA", "fr"), ("FR", "fr"), ("pt-BR", "pt"), ("zh-Hans", "zh-Hans"), ("zh-CN", "zh-Hans"),
            ("zh-Hant", "zh-Hant"), ("zh-TW", "zh-Hant"), ("zh_HK", "zh-Hant"), ("uk-UA", "uk"),
        ] {
            assert_eq!(notes_for(tag).map(|n| n.0), Some(code), "{tag}");
        }
        assert!(notes_for("sv-SE").is_none() && notes_for("").is_none());
        assert_eq!(language_setting("{\n  \"Language\": \"fr\",\n  \"UiScale\": 100 }"), Some("fr"));
        assert_eq!(language_setting("{ \"Language\": null }"), None);
        assert_eq!(language_setting("{}"), None);
        #[cfg(windows)]
        assert!(windows_language().is_some_and(|tag| tag.len() >= 2));
    }

    #[test]
    fn a_player_is_told_what_is_new_once() {
        let notes = "# News\n\n## 3\n\n- c\n\n## 2\n\n- b\n- bb\n\n## 1\n\n- a\n";
        assert_eq!(lines(notes, Some("3")), ["vodka          3"]);
        assert_eq!(lines(notes, Some("1")), ["vodka          3", "", "=== News ===", "3", "  - c", "2", "  - b", "  - bb", ""]);
        for seen in [None, Some("0")] {
            assert_eq!(lines(notes, seen).len(), 11, "every version of a short history");
        }
        let long: String = (1..=9).rev().map(|v| format!("\n## {v}\n\n- x\n")).collect();
        assert_eq!(lines(&format!("# News\n{long}"), None).iter().filter(|l| l.contains("- x")).count(), FEW);
    }
}
