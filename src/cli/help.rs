// SPDX-License-Identifier: AGPL-3.0-only
//! Help, version, and argument errors.

use std::io;
use std::io::Write;

use super::Action;
use super::Command;
use super::ParseError;
use super::palette::CYAN;
use super::palette::FOREGROUND;
use super::term::ColorChoice;
use super::term::Term;
use super::term::WIDTH;
use super::term::pad;
use super::term::wrap;

// ── Constants ────────────────────────────────────────────────────────────────
const VERSION_LINE: &str = "Bise";
const MAIN_USAGE: &str = "bise [command] [options]";

#[rustfmt::skip]
const COMMANDS: &[(&str, &str)] = &[
    ("cluster",  "Group images in an index"),
    ("download", "Download model files"),
    ("index",    "Index a folder"),
    ("search",   "Search an index"),
    ("serve",    "Start the local web server"),
];

#[rustfmt::skip]
const GLOBAL_OPTIONS: &[HelpRow] = &[
    ["--no-color", "",   "Plain output without color"],
    ["--help",     "-h", "Show help"],
    ["--version",  "-V", "Show the version"],
];

#[rustfmt::skip]
const CLUSTER_OPTIONS: &[HelpRow] = &[
    ["[path]",                 "", "Indexed folder (defaults to current directory)"],
    ["--min-cluster-size <n>", "", "Minimum unique images per cluster (default 5)"],
    ["--min-samples <n>",      "", "Neighbors used to estimate density (default 5)"],
];

#[rustfmt::skip]
const INDEX_OPTIONS: &[HelpRow] = &[
    ["[path]",   "", "Folder to index (defaults to current directory)"],
    ["--force",  "", "Re-embed every file"],
    ["--prune",  "", "Drop entries for deleted files"],
    ["--images", "", "Index images only; do not check for FFmpeg"],
];

#[rustfmt::skip]
const SEARCH_OPTIONS: &[HelpRow] = &[
    ["[query]",         "",   "Search text (optional with --image)"],
    ["--path <folder>", "",   "Start searching here (defaults to current directory)"],
    ["--image <file>",  "-i", "Search using an image"],
    ["--weight <0..1>", "-w", "Weight of text in a combined text and image query"],
    ["--not <text>",    "",   "Search away from this description"],
    ["--limit <count>", "-n", "Maximum number of results"],
];

#[rustfmt::skip]
const SERVE_OPTIONS: &[HelpRow] = &[
    ["[path]",        "", "Folder to serve (defaults to current directory)"],
    ["--host <host>", "", "Loopback host: localhost or 127.0.0.1"],
    ["--port <port>", "", "Local port to listen on"],
    ["--open",        "", "Open the browser"],
];

// ── Types ────────────────────────────────────────────────────────────────────
type HelpRow = [&'static str; 3];

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) fn print_version() {
    println!("{VERSION_LINE} {}", env!("CARGO_PKG_VERSION"));
}

pub(super) fn print_help(color: ColorChoice, command: Option<Command>) {
    let term = Term::stdout(color);
    let mut out = io::stdout().lock();
    let header = format!("{VERSION_LINE} (v{})", env!("CARGO_PKG_VERSION"));
    term.rule(&mut out, &header);

    if let Some(command) = command {
        print_command_help(&term, &mut out, command);
    } else {
        print_main_help(&term, &mut out);
    }

    term.group(&mut out, "Global options");
    print_options(&term, &mut out, GLOBAL_OPTIONS);
}

pub(super) fn fail_arg(color: ColorChoice, command: &str, error: &ParseError) -> Action {
    let term = Term::stderr(color);
    let mut err = io::stderr().lock();
    term.cmdline(&mut err, command);
    term.error(
        &mut err,
        &error.title,
        Some(&error.detail),
        Some("see bise --help"),
    );
    Action::Exit(2)
}

pub(super) fn join_command(args: &[String]) -> String {
    if args.is_empty() {
        "bise".to_owned()
    } else {
        format!("bise {}", args.join(" "))
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn print_command_help(term: &Term, out: &mut impl Write, command: Command) {
    let (usage, options) = match command {
        Command::Cluster => ("bise cluster [options] [path]", CLUSTER_OPTIONS),
        Command::Download => ("bise download", &[][..]),
        Command::Index => ("bise index [options] [path]", INDEX_OPTIONS),
        Command::Search => ("bise search [query] [options]", SEARCH_OPTIONS),
        Command::Serve => ("bise serve [options] [path]", SERVE_OPTIONS),
    };
    term.group(out, "Usage");
    let _ = writeln!(out, "    {}", term.paint(usage, FOREGROUND));

    if !options.is_empty() {
        term.group(out, "Arguments and options");
        print_options(term, out, options);
    }
}

fn print_main_help(term: &Term, out: &mut impl Write) {
    for line in wrap(env!("CARGO_PKG_DESCRIPTION"), WIDTH - 2) {
        let _ = writeln!(out, "  {}", term.paint(&line, CYAN));
    }

    term.group(out, "Usage");
    let _ = writeln!(out, "    {}", term.paint(MAIN_USAGE, FOREGROUND));
    let _ = writeln!(
        out,
        "    {}",
        term.paint("bise (opens the desktop window)", FOREGROUND),
    );

    term.group(out, "Commands");
    let width = COMMANDS
        .iter()
        .map(|(name, _)| name.len())
        .max()
        .unwrap_or(0)
        + 2;
    for &(name, description) in COMMANDS {
        let label = pad(name, width);
        let _ = writeln!(
            out,
            "    {}{}",
            term.paint(&label, FOREGROUND),
            term.paint(description, CYAN),
        );
    }
    let _ = writeln!(
        out,
        "    {}",
        term.paint("Use bise <command> --help for details.", CYAN)
    );
}

fn print_options(term: &Term, out: &mut impl Write, options: &[HelpRow]) {
    let width = |column: usize| {
        options
            .iter()
            .map(|row| row[column].len())
            .max()
            .unwrap_or(0)
            + 2
    };
    let flag_width = width(0);
    let alias_width = width(1);

    for &[flag, alias, description] in options {
        let label = format!("{}{}", pad(flag, flag_width), pad(alias, alias_width));
        let _ = writeln!(
            out,
            "    {}{}",
            term.paint(&label, FOREGROUND),
            term.paint(description, CYAN),
        );
    }
}
