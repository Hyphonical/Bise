// SPDX-License-Identifier: AGPL-3.0-only
//! Best-effort OSC 8 links to filesystem paths.

use std::env;
use std::fmt::Write;
use std::path::Path;

// ── Constants ────────────────────────────────────────────────────────────────
const OPEN: &str = "\x1b]8;;";
const END: &str = "\x1b\\";
const MAX_URI_BYTES: usize = 2_000;

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) fn supported() -> bool {
    if matches!(env::var("TERM").as_deref(), Ok("dumb"))
        || [
            "SSH_CONNECTION",
            "SSH_TTY",
            "TMUX",
            "STY",
            "WSL_DISTRO_NAME",
        ]
        .iter()
        .any(|key| env::var_os(key).is_some())
    {
        return false;
    }

    env::var_os("WT_SESSION").is_some()
        || env::var_os("KITTY_WINDOW_ID").is_some()
        || env::var_os("WEZTERM_PANE").is_some()
        || matches!(
            env::var("TERM_PROGRAM").as_deref(),
            Ok("iTerm.app" | "ghostty" | "vscode")
        )
        || env::var("VTE_VERSION")
            .ok()
            .and_then(|version| version.parse::<u32>().ok())
            .is_some_and(|version| version >= 5_000)
}

pub(super) fn label(path: &Path, text: &str, enabled: bool) -> String {
    let text: String = text
        .chars()
        .map(|character| {
            if character.is_control() {
                '\u{fffd}'
            } else {
                character
            }
        })
        .collect();
    if !enabled {
        return text;
    }

    let Some(uri) = file_uri(path) else {
        return text;
    };
    format!("{OPEN}{uri}{END}{text}{OPEN}{END}")
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn file_uri(path: &Path) -> Option<String> {
    let absolute = std::path::absolute(path).ok()?;
    let mut uri = String::from("file://");
    append_path(&mut uri, &absolute)?;
    (uri.len() <= MAX_URI_BYTES).then_some(uri)
}

#[cfg(not(windows))]
fn append_path(uri: &mut String, path: &Path) -> Option<()> {
    append_encoded(uri, path.to_str()?)
}

#[cfg(windows)]
fn append_path(uri: &mut String, path: &Path) -> Option<()> {
    use std::path::Component;
    use std::path::Prefix;

    let mut parts = path.components();
    let Component::Prefix(prefix) = parts.next()? else {
        return None;
    };
    match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            write!(uri, "/{}:", char::from(letter)).ok()?;
        }
        Prefix::UNC(host, share) | Prefix::VerbatimUNC(host, share) => {
            let host = host.to_str()?;
            if !host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
            {
                return None;
            }
            uri.push_str(host);
            uri.push('/');
            append_encoded(uri, share.to_str()?)?;
        }
        _ => return None,
    }
    if parts.next()? != Component::RootDir {
        return None;
    }

    uri.push('/');
    for (index, part) in parts.enumerate() {
        if index > 0 {
            uri.push('/');
        }
        append_encoded(uri, part.as_os_str().to_str()?)?;
    }
    Some(())
}

fn append_encoded(uri: &mut String, text: &str) -> Option<()> {
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'.' | b'_' | b'~') {
            uri.push(char::from(byte));
        } else {
            write!(uri, "%{byte:02X}").ok()?;
        }
    }
    Some(())
}
