//! Every place the version is written agrees (plan item 73): this program's
//! Cargo.toml, the launcher's Cargo.toml, Cargo.lock, tauri.conf.json and
//! package.json, CHANGELOG.md's newest heading, the workspace Cargo.lock's
//! `larp` entry, and the newest whats-new version (`<version>.<ours>`).
//! Reads files only, so it runs on Linux as on Windows.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The value of the first line of `text` that starts with `key` (`key = "x"` or `"key": "x"`).
fn quoted_after(text: &str, key: &str) -> Option<String> {
    let line = text.lines().find(|l| l.trim_start().starts_with(key))?;
    let rest = &line[line.find(key)? + key.len()..];
    let start = rest.find('"')? + 1;
    let end = start + rest[start..].find('"')?;
    Some(rest[start..end].to_owned())
}

/// The version a Cargo.lock gives package `name`.
fn locked(lock: &str, name: &str) -> Option<String> {
    let at = lock.find(&format!("name = \"{name}\"\n"))?;
    quoted_after(&lock[at..], "version = ")
}

#[test]
fn every_version_place_agrees() {
    let version = env!("CARGO_PKG_VERSION");
    let places = [
        ("launcher/src-tauri/Cargo.toml", quoted_after(&read("launcher/src-tauri/Cargo.toml"), "version = ")),
        ("launcher/src-tauri/tauri.conf.json", quoted_after(&read("launcher/src-tauri/tauri.conf.json"), "\"version\":")),
        ("launcher/package.json", quoted_after(&read("launcher/package.json"), "\"version\":")),
        ("launcher/src-tauri/Cargo.lock", locked(&read("launcher/src-tauri/Cargo.lock"), "larp-launcher")),
        ("Cargo.lock", locked(&read("Cargo.lock"), "larp")),
        (
            "CHANGELOG.md",
            read("CHANGELOG.md")
                .lines()
                .find_map(|l| l.strip_prefix("## "))
                .and_then(|h| h.split_whitespace().next())
                .map(str::to_owned),
        ),
    ];
    for (place, found) in places {
        assert_eq!(found.as_deref(), Some(version), "{place} says {found:?}, apps/larp/Cargo.toml says {version}");
    }
    let newest = read("whats-new/en.md").lines().find_map(|l| l.strip_prefix("## ").map(str::to_owned));
    let newest = newest.expect("whats-new/en.md has a version");
    assert!(newest.starts_with(&format!("{version}.")), "whats-new's newest is {newest}, not {version}.<ours>");
}
