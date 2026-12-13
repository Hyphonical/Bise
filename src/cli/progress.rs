// SPDX-License-Identifier: AGPL-3.0-only
//! Live terminal progress for downloads and indexing.

use std::io;
use std::io::Write;
use std::path::Path;
use std::time::Duration;
use std::time::Instant;

use super::palette::CYAN;
use super::palette::FOREGROUND;
use super::palette::GREEN;
use super::palette::YELLOW;
use super::term::Term;
use super::term::rewrite;

use crate::cli::ColorChoice;
use crate::cli::IndexConfig;
use crate::engine;
use crate::engine::Report;
use crate::engine::Reporter;
use crate::store::IndexLocation;

// ── Constants ────────────────────────────────────────────────────────────────
const BAR_STEPS: usize = 14;
const DRAW_INTERVAL: Duration = Duration::from_millis(50);
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const BYTES_PER_MIB: u128 = 1_048_576;
const MODEL_NAME: &str = "Mistral-Multimodal-Embed-1B";

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
pub(crate) struct Progress<'a> {
    term:      &'a Term,
    out:       &'a mut dyn Write,
    label:     &'a str,
    total:     usize,
    done:      usize,
    speed:     Option<u128>,
    last_draw: Instant,
    last_done: usize,
    line_open: bool,
}

#[rustfmt::skip]
pub(crate) struct FileWarnings<'a> {
    term:      &'a Term,
    out:       &'a mut dyn Write,
    pub count: usize,
}

#[rustfmt::skip]
struct IndexScreen<'a> {
    warnings: FileWarnings<'a>,
    meter:    Option<FileMeter>,
}

#[rustfmt::skip]
struct FileMeter {
    started:   Instant,
    last_draw: Instant,
    line_open: bool,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl<'a> Progress<'a> {
    pub(crate) fn new_bytes(
        term: &'a Term,
        out: &'a mut dyn Write,
        label: &'a str,
        total: usize,
    ) -> Self {
        #[rustfmt::skip]
        let progress = Self {
            term,
            out,
            label,
            total,
            done:      0,
            speed:     None,
            last_draw: Instant::now(),
            last_done: 0,
            line_open: false,
        };
        progress
    }

    pub(crate) fn update(&mut self, done: usize) {
        if !self.term.is_tty() || self.total == 0 || done >= self.total {
            return;
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_draw);
        if self.line_open && elapsed < DRAW_INTERVAL {
            return;
        }

        self.done = done;
        let delta = done.saturating_sub(self.last_done);
        if let Some(sample) = units_per_second(delta, elapsed).filter(|&value| value > 0) {
            self.speed = Some(self.speed.map_or(sample, |speed| (4 * speed + sample) / 5));
        }
        self.draw();
        self.last_draw = now;
        self.last_done = done;
    }

    pub(crate) fn finish(&mut self) {
        if self.term.is_tty() && self.total > 0 && self.done != self.total {
            self.done = self.total;
            self.draw();
            self.end_line();
        }
    }

    fn draw(&mut self) {
        let done = mib(widen(self.done));
        let total = mib(widen(self.total));
        let speed = self.speed.map_or_else(|| "—".to_owned(), mib);
        let stats = self
            .term
            .paint(&format!("{done}/{total} MiB · {speed} MiB/s"), CYAN);
        let bar = progress_line(self.term, self.label, self.done, self.total);
        rewrite(self.out, &format!("{bar} · {stats}"));
        self.line_open = true;
    }

    fn end_line(&mut self) {
        if self.line_open {
            let _ = writeln!(self.out);
            self.line_open = false;
        }
    }
}

impl Drop for Progress<'_> {
    fn drop(&mut self) {
        self.end_line();
    }
}

impl<'a> FileWarnings<'a> {
    pub(crate) fn new(term: &'a Term, out: &'a mut dyn Write) -> Self {
        Self {
            term,
            out,
            count: 0,
        }
    }

    pub(crate) fn on_stderr<T>(
        color: ColorChoice,
        run: impl FnOnce(&mut FileWarnings<'_>) -> T,
    ) -> T {
        let term = Term::stderr(color);
        let mut stderr = io::stderr().lock();
        run(&mut FileWarnings::new(&term, &mut stderr))
    }

    pub(crate) fn summary(&mut self) {
        if self.count > 0 {
            self.term
                .row(&mut self.out, "failed", &grouped_count(self.count), YELLOW);
        }
    }

    pub(crate) fn warn_missing(&mut self, count: usize, path: Option<&Path>) {
        if count == 0 {
            return;
        }
        let count = grouped_count(count);
        let command = prune_command(path);
        self.term.warn(
            &mut self.out,
            &format!("{count} missing files in index · run {command}"),
        );
    }
}

impl Reporter for FileWarnings<'_> {
    fn report(&mut self, event: Report<'_>) {
        match event {
            Report::FileError(path, error) => {
                let label = self.term.relative_path_label(path);
                self.term
                    .warn(&mut self.out, &format!("{label}: {error:#}"));
                self.count += 1;
            }
            Report::DeviceSelected { name, is_gpu } => {
                let device = if is_gpu { name } else { "CPU (fallback)" };
                self.term.row(&mut self.out, "device", device, CYAN);
            }
            Report::Notice(message) => self.term.warn(&mut self.out, message),
            Report::DirectorySummary(counts) => {
                for (label, count) in [("images", counts.images), ("videos", counts.videos)] {
                    self.term
                        .row(&mut self.out, label, &grouped_count(count), FOREGROUND);
                }
            }
            Report::IndexReady(..) | Report::FileFinished { .. } | Report::FilesFinished => {}
        }
    }
}

impl IndexScreen<'_> {
    fn begin(&mut self, location: &IndexLocation, total: usize) {
        let count = grouped_count(total);
        let term = self.warnings.term;
        let root = term.relative_path_label(&location.root);
        let index = term.relative_path_label(&location.file);
        self.row("input", &format!("{root}  {count} files"));
        self.row("index", &index);

        if self.warnings.term.is_tty() && total > 0 {
            self.meter = Some(FileMeter::new());
            self.advance(0, total);
        }
    }

    fn advance(&mut self, done: usize, total: usize) {
        if let Some(meter) = &mut self.meter {
            meter.draw(self.warnings.term, self.warnings.out, done, total);
        }
    }

    fn row(&mut self, label: &str, value: &str) {
        self.warnings
            .term
            .row(&mut self.warnings.out, label, value, FOREGROUND);
    }

    fn finish(&mut self, summary: &engine::IndexSummary, started: Instant, path: Option<&Path>) {
        self.warnings
            .report(Report::DirectorySummary(&summary.counts));
        self.warnings.summary();
        self.row("time", &format!("{:.1} s", started.elapsed().as_secs_f64()));
        self.warnings.warn_missing(summary.missing, path);

        let status = if self.warnings.count == 0 {
            "done"
        } else {
            "done with failures"
        };
        self.warnings
            .term
            .done(&mut self.warnings.out, "index", status, None);
    }
}

impl Reporter for IndexScreen<'_> {
    fn report(&mut self, event: Report<'_>) {
        match event {
            Report::IndexReady(location, total) => self.begin(location, total),
            Report::FileFinished { done, total } => self.advance(done, total),
            Report::FilesFinished => {
                if self.meter.take().is_some_and(|meter| meter.line_open) {
                    let _ = writeln!(self.warnings.out);
                }
            }
            Report::FileError(..) => {
                if let Some(meter) = &mut self.meter
                    && meter.line_open
                {
                    rewrite(self.warnings.out, "");
                    meter.line_open = false;
                }
                self.warnings.report(event);
            }
            Report::DeviceSelected { .. } | Report::Notice(_) | Report::DirectorySummary(_) => {
                self.warnings.report(event);
            }
        }
    }
}

impl FileMeter {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            last_draw: now,
            line_open: false,
        }
    }

    fn draw(&mut self, term: &Term, out: &mut dyn Write, done: usize, total: usize) {
        let now = Instant::now();
        if self.line_open && done < total && now.duration_since(self.last_draw) < DRAW_INTERVAL {
            return;
        }

        let speed = units_per_second(done, now.duration_since(self.started)).unwrap_or(0);
        let done_text = grouped_count(done);
        let total_text = grouped_count(total);
        let stats = term.paint(
            &format!("{done_text}/{total_text} files · {speed} files/s"),
            CYAN,
        );
        let bar = progress_line(term, "index", done, total);
        rewrite(out, &format!("{bar}  {stats}"));
        self.line_open = true;
        self.last_draw = now;
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn run_index(config: &IndexConfig) -> anyhow::Result<()> {
    let started = Instant::now();
    let term = Term::stderr(config.color);
    let mut stderr = io::stderr().lock();
    let mut screen = IndexScreen {
        warnings: FileWarnings::new(&term, &mut stderr),
        meter: None,
    };
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let command = format!("bise {}", arguments.join(" "));

    term.rule(&mut screen.warnings.out, "Index");
    term.cmdline(&mut screen.warnings.out, &command);
    screen.row("model", MODEL_NAME);
    let summary = engine::index_folder(config, &|_| {}, &mut screen)?;
    screen.finish(&summary, started, config.path.as_deref());
    Ok(())
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn prune_command(path: Option<&Path>) -> String {
    const COMMAND: &str = "bise index --prune";
    let Some(path) = path else {
        return COMMAND.to_owned();
    };
    let path = path.to_string_lossy();
    if path.chars().any(char::is_control) {
        return format!("{COMMAND} with the same folder argument");
    }
    if path
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/'))
    {
        return format!("{COMMAND} {path}");
    }

    #[cfg(windows)]
    let escaped = path.replace('\'', "''");
    #[cfg(not(windows))]
    let escaped = path.replace('\'', "'\\''");
    format!("{COMMAND} '{escaped}'")
}

fn progress_line(term: &Term, label: &str, done: usize, total: usize) -> String {
    let percent = rounded_fraction(done, total, 100);
    let position = rounded_fraction(done, total, BAR_STEPS);
    let fill = "─".repeat(position);
    let rest = "┄".repeat(BAR_STEPS - position);
    let marker = if done >= total { "●" } else { "○" };

    let label = term.paint(label, CYAN);
    let open = term.paint("⟨", CYAN);
    let fill = term.paint(&fill, GREEN);
    let marker = term.paint(marker, FOREGROUND);
    let rest = term.paint(&rest, CYAN);
    let close = term.paint("⟩", CYAN);
    let percent = term.paint(&format!("{percent}%"), FOREGROUND);
    format!("  {label}  {open}{fill}{marker}{rest}{close}  {percent}")
}

fn rounded_fraction(done: usize, total: usize, scale: usize) -> usize {
    if done >= total {
        return scale;
    }
    let total = widen(total);
    let scaled = (widen(done) * widen(scale) + total / 2) / total;
    usize::try_from(scaled).unwrap_or(scale)
}

fn units_per_second(done: usize, elapsed: Duration) -> Option<u128> {
    (widen(done) * NANOS_PER_SECOND).checked_div(elapsed.as_nanos())
}

fn mib(bytes: u128) -> String {
    let tenths = (bytes * 10 + BYTES_PER_MIB / 2) / BYTES_PER_MIB;
    format!("{}.{}", tenths / 10, tenths % 10)
}

fn widen(number: usize) -> u128 {
    u128::try_from(number).unwrap_or(u128::from(u64::MAX))
}

fn grouped_count(count: usize) -> String {
    let digits = count.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.bytes().enumerate() {
        if index != 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(char::from(digit));
    }
    grouped
}
