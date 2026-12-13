// SPDX-License-Identifier: AGPL-3.0-only
//! Terminal output is best-effort: ignored writes never fail the command.

use std::env;
use std::fmt::Write as _;
use std::io;
use std::io::IsTerminal;
use std::io::Write;
use std::path::Path;

use super::palette::BLUE;
use super::palette::CYAN;
use super::palette::FOREGROUND;
use super::palette::GREEN;
use super::palette::RED;
use super::palette::Rgb;
use super::palette::YELLOW;

// ── Constants ────────────────────────────────────────────────────────────────
pub(crate) const WIDTH: usize = 96;
const H: char = '\u{2501}';
const CROSS: char = '\u{2715}';
const STAR: char = '\u{2726}';
const CHECK: char = '\u{2713}';
const SECS_PER_DAY: u64 = 86_400;
const LINK_OPEN: &str = "\x1b]8;;";
const LINK_END: &str = "\x1b\\";
const MAX_URI_BYTES: usize = 2_000;

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColorChoice {
    Auto,
    Never,
}

#[rustfmt::skip]
pub(crate) struct Term {
    tty:        bool,
    color:      bool,
    clock:      bool,
    path_links: bool,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Term {
    pub(crate) fn stderr(choice: ColorChoice) -> Self {
        let tty = io::stderr().is_terminal();
        Self::for_stream(tty, choice, !tty)
    }

    pub(crate) fn stdout(choice: ColorChoice) -> Self {
        Self::for_stream(io::stdout().is_terminal(), choice, false)
    }

    fn for_stream(tty: bool, choice: ColorChoice, clock: bool) -> Self {
        let color = tty && matches!(choice, ColorChoice::Auto);
        Self {
            tty,
            color,
            clock,
            path_links: color && links_supported(),
        }
    }

    pub(crate) fn is_tty(&self) -> bool {
        self.tty
    }

    pub(crate) fn paint(&self, text: &str, color: Rgb) -> String {
        if self.color {
            format!(
                "\x1b[38;2;{};{};{}m{text}\x1b[0m",
                color.0, color.1, color.2
            )
        } else {
            text.to_string()
        }
    }

    pub(crate) fn path_label(&self, path: &Path, text: &str) -> String {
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
        if !self.path_links {
            return text;
        }

        let Some(uri) = file_uri(path) else {
            return text;
        };
        format!("{LINK_OPEN}{uri}{LINK_END}{text}{LINK_OPEN}{LINK_END}")
    }

    pub(crate) fn relative_path_label(&self, path: &Path) -> String {
        let base = env::current_dir().ok();
        let text = paths::display(path, base.as_deref());
        self.path_label(path, &text)
    }

    pub(crate) fn rule(&self, out: &mut impl Write, label: &str) {
        if self.clock {
            return;
        }
        let fill_len = WIDTH.saturating_sub(label.chars().count() + 8);
        let prefix = format!("{H}{H}");
        let fill: String = std::iter::repeat_n(H, fill_len).collect();
        let _ = writeln!(
            out,
            "  {}  {}  {}",
            self.paint(&prefix, BLUE),
            self.paint(label, FOREGROUND),
            self.paint(&fill, BLUE),
        );
    }

    pub(crate) fn group(&self, out: &mut impl Write, name: &str) {
        if self.clock {
            return;
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "  {}", self.paint(name, FOREGROUND));
    }

    pub(crate) fn cmdline(&self, out: &mut impl Write, text: &str) {
        let line = format!("{STAR} {text}");
        let _ = writeln!(out, "{}{}", self.prefix(), self.paint(&line, CYAN));
    }

    pub(crate) fn row(&self, out: &mut impl Write, label: &str, value: &str, color: Rgb) {
        let padded = pad(label, 10);
        let _ = writeln!(
            out,
            "{}{}{}",
            self.prefix(),
            self.paint(&padded, CYAN),
            self.paint(value, color),
        );
    }

    pub(crate) fn done(&self, out: &mut impl Write, label: &str, text: &str, note: Option<&str>) {
        let width = (label.chars().count() + 2).max(10);
        let padded = pad(label, width);
        let text = format!("{CHECK}  {text}");
        let mut line = format!("{}{}", self.paint(&padded, CYAN), self.paint(&text, GREEN));
        if let Some(note_text) = note {
            line.push_str("  ");
            line.push_str(&self.paint(note_text, CYAN));
        }
        let _ = writeln!(out, "{}{}", self.prefix(), line);
    }

    pub(crate) fn warn(&self, out: &mut impl Write, text: &str) {
        let line = format!("!  {text}");
        let _ = writeln!(out, "{}{}", self.prefix(), self.paint(&line, YELLOW));
    }

    pub(crate) fn error(
        &self,
        out: &mut impl Write,
        title: &str,
        detail: Option<&str>,
        hint: Option<&str>,
    ) {
        let header = format!("{CROSS}  {title}");
        let _ = writeln!(out, "{}{}", self.prefix(), self.paint(&header, RED));
        for (text, color) in [(detail, FOREGROUND), (hint, CYAN)] {
            if let Some(line_text) = text {
                let line = format!("     {line_text}");
                let _ = writeln!(out, "{}", self.paint(&line, color));
            }
        }
    }

    fn prefix(&self) -> String {
        if self.clock {
            format!("{}  ", now_timestamp())
        } else {
            "  ".to_string()
        }
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn pad(text: &str, width: usize) -> String {
    format!("{text:<width$}")
}

pub(crate) fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_chars = 0;
    for word in text.split_whitespace() {
        let word_chars = word.chars().count();
        if current.is_empty() {
            current.push_str(word);
            current_chars = word_chars;
        } else if current_chars + 1 + word_chars <= max {
            current.push(' ');
            current.push_str(word);
            current_chars += 1 + word_chars;
        } else {
            lines.push(current);
            current = word.to_string();
            current_chars = word_chars;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

pub(crate) fn rewrite(out: &mut dyn Write, line: &str) {
    let _ = write!(out, "\r\x1b[2K{line}");
    let _ = out.flush();
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn now_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    timestamp_from_secs(secs)
}

// Days since the epoch are non-negative, so the civil conversion
// (Howard Hinnant's algorithm) only needs unsigned division.
fn timestamp_from_secs(secs: u64) -> String {
    let days = secs / SECS_PER_DAY;
    let secs_of_day = secs % SECS_PER_DAY;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = if month <= 2 {
        year_of_era + era * 400 + 1
    } else {
        year_of_era + era * 400
    };
    (year, month, day)
}

fn links_supported() -> bool {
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

fn file_uri(path: &Path) -> Option<String> {
    let absolute = std::path::absolute(path).ok()?;
    let mut uri = String::from("file://");
    append_uri_path(&mut uri, &absolute)?;
    (uri.len() <= MAX_URI_BYTES).then_some(uri)
}

#[cfg(not(windows))]
fn append_uri_path(uri: &mut String, path: &Path) -> Option<()> {
    append_uri_encoded(uri, path.to_str()?)
}

#[cfg(windows)]
fn append_uri_path(uri: &mut String, path: &Path) -> Option<()> {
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
            append_uri_encoded(uri, share.to_str()?)?;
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
        append_uri_encoded(uri, part.as_os_str().to_str()?)?;
    }
    Some(())
}

fn append_uri_encoded(uri: &mut String, text: &str) -> Option<()> {
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'.' | b'_' | b'~') {
            uri.push(char::from(byte));
        } else {
            write!(uri, "%{byte:02X}").ok()?;
        }
    }
    Some(())
}

mod paths {
    use std::path::Component;
    use std::path::Components;
    use std::path::Path;
    use std::path::PathBuf;
    use std::path::Prefix;

    // ── Functions ────────────────────────────────────────────────────────────
    pub(super) fn display(path: &Path, base: Option<&Path>) -> String {
        if let Some(relative) = base.and_then(|base| relative_to(path, base)) {
            return relative.display().to_string();
        }

        display_full(path)
    }

    // ── Helpers ──────────────────────────────────────────────────────────────
    fn relative_to(path: &Path, base: &Path) -> Option<PathBuf> {
        if !path.is_absolute() || !base.is_absolute() {
            return None;
        }

        let mut origin = base.components();
        let mut target = path.components();
        if !same_root(&mut origin, &mut target) {
            return None;
        }

        let mut origin = origin.peekable();
        let mut target = target.peekable();
        while origin
            .peek()
            .zip(target.peek())
            .is_some_and(|(left, right)| left == right)
        {
            origin.next();
            target.next();
        }

        let mut relative = PathBuf::new();
        for _ in origin {
            relative.push("..");
        }
        for component in target {
            relative.push(component.as_os_str());
        }
        if relative.as_os_str().is_empty() {
            relative.push(".");
        }
        Some(relative)
    }

    fn same_root(origin: &mut Components<'_>, target: &mut Components<'_>) -> bool {
        match (origin.next(), target.next()) {
            (Some(Component::RootDir), Some(Component::RootDir)) => true,
            (Some(Component::Prefix(left)), Some(Component::Prefix(right))) => {
                same_volume(left.kind(), right.kind())
                    && origin.next() == Some(Component::RootDir)
                    && target.next() == Some(Component::RootDir)
            }
            _ => false,
        }
    }

    fn same_volume(left: Prefix<'_>, right: Prefix<'_>) -> bool {
        match (left, right) {
            (
                Prefix::Disk(left) | Prefix::VerbatimDisk(left),
                Prefix::Disk(right) | Prefix::VerbatimDisk(right),
            ) => left.eq_ignore_ascii_case(&right),
            (
                Prefix::UNC(left_host, left_share) | Prefix::VerbatimUNC(left_host, left_share),
                Prefix::UNC(right_host, right_share) | Prefix::VerbatimUNC(right_host, right_share),
            ) => {
                left_host.eq_ignore_ascii_case(right_host)
                    && left_share.eq_ignore_ascii_case(right_share)
            }
            _ => false,
        }
    }

    fn display_full(path: &Path) -> String {
        let text = path.display().to_string();
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return text;
        };

        let label = match prefix.kind() {
            Prefix::VerbatimDisk(_) => text.strip_prefix(r"\\?\").map(str::to_owned),
            Prefix::VerbatimUNC(..) => text
                .strip_prefix(r"\\?\UNC\")
                .map(|share| format!(r"\\{share}")),
            _ => None,
        };
        label.unwrap_or(text)
    }
}

#[cfg(test)]
#[path = "../../tests/cli/term.rs"]
mod tests;
