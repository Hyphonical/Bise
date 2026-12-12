// SPDX-License-Identifier: AGPL-3.0-only
//! Command-line parsing and dispatch to terminal commands.

mod help;
mod palette;
mod progress;
mod term;

use std::io;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;

pub(crate) use palette::CYAN;
pub(crate) use palette::FOREGROUND;
pub(crate) use progress::FileWarnings;
pub(crate) use progress::Progress;
pub(crate) use progress::run_index;
pub(crate) use term::ColorChoice;
pub(crate) use term::Term;

use crate::cluster::Options;
use crate::engine;
use crate::store;

// ── Constants ────────────────────────────────────────────────────────────────
const NO_COLOR: &str = "--no-color";
const DEFAULT_SEARCH_WEIGHT: f64 = 0.5;
const DEFAULT_SEARCH_LIMIT: usize = 10;
const DEFAULT_SERVE_HOST: &str = "127.0.0.1";
const DEFAULT_SERVE_PORT: u16 = 8153;

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
pub(crate) struct ClusterConfig {
    pub path:    Option<PathBuf>,
    pub options: Options,
    pub color:   ColorChoice,
}

#[rustfmt::skip]
pub(crate) struct IndexConfig {
    pub path:  Option<PathBuf>,
    pub flags: IndexFlags,
    pub color: ColorChoice,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IndexFlags(u8);

#[rustfmt::skip]
pub(crate) struct SearchConfig {
    pub query:  Option<String>,
    pub image:  Option<PathBuf>,
    pub path:   Option<PathBuf>,
    pub weight: f64,
    pub not:    Option<String>,
    pub limit:  usize,
    pub color:  ColorChoice,
}

#[rustfmt::skip]
pub(crate) struct ServeConfig {
    pub path:  Option<PathBuf>,
    pub host:  String,
    pub port:  u16,
    pub open:  bool,
    pub color: ColorChoice,
}

pub(crate) enum Action {
    Cluster(ClusterConfig),
    Download(ColorChoice),
    Index(IndexConfig),
    Search(SearchConfig),
    Serve(ServeConfig),
    Window,
    Exit(i32),
}

#[derive(Clone, Copy)]
enum Command {
    Cluster,
    Download,
    Index,
    Search,
    Serve,
}

struct ParseError {
    title: String,
    detail: String,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl IndexFlags {
    pub(crate) const FORCE: Self = Self(1 << 1);
    pub(crate) const PRUNE: Self = Self(1 << 2);

    pub(crate) fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }

    #[cfg(test)]
    pub(crate) fn set(&mut self, flag: Self, on: bool) {
        if on {
            self.insert(flag);
        } else {
            self.0 &= !flag.0;
        }
    }

    fn insert(&mut self, flag: Self) {
        self.0 |= flag.0;
    }
}

impl ParseError {
    fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
        }
    }

    fn unexpected(argument: &str, detail: &str) -> Self {
        Self::new(format!("unexpected argument '{argument}'"), detail)
    }
}

impl Command {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "cluster" => Some(Self::Cluster),
            "download" => Some(Self::Download),
            "index" => Some(Self::Index),
            "search" => Some(Self::Search),
            "serve" => Some(Self::Serve),
            _ => None,
        }
    }

    fn parse(self, args: &[String], color: ColorChoice) -> Result<Action, ParseError> {
        match self {
            Self::Cluster => parse_cluster(args, color),
            Self::Download => parse_download(args, color),
            Self::Index => parse_index(args, color),
            Self::Search => parse_search(args, color),
            Self::Serve => parse_serve(args, color),
        }
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn parse() -> Action {
    let raw: Vec<_> = std::env::args().skip(1).collect();
    let Some((command, tail)) = raw.split_first() else {
        return Action::Window;
    };
    let color = if raw.iter().any(|argument| argument == NO_COLOR) {
        ColorChoice::Never
    } else {
        ColorChoice::Auto
    };
    let selected = Command::from_name(command);

    if raw
        .iter()
        .any(|argument| matches!(argument.as_str(), "--help" | "-h"))
    {
        help::print_help(color, selected);
        return Action::Exit(0);
    }
    if raw
        .iter()
        .any(|argument| matches!(argument.as_str(), "--version" | "-V"))
    {
        help::print_version();
        return Action::Exit(0);
    }

    let action = selected
        .ok_or_else(|| {
            ParseError::unexpected(
                command,
                "expected 'cluster', 'download', 'index', 'search' or 'serve'",
            )
        })
        .and_then(|command| command.parse(tail, color));
    action.unwrap_or_else(|error| help::fail_arg(color, &help::join_command(&raw), &error))
}

pub(crate) fn run_cluster(config: &ClusterConfig) -> anyhow::Result<()> {
    let root = store::requested_root(config.path.as_deref())?;
    let term = Term::stderr(config.color);
    {
        let mut stderr = io::stderr().lock();
        let arguments: Vec<_> = std::env::args().skip(1).collect();
        term.rule(&mut stderr, "Cluster");
        term.cmdline(&mut stderr, &help::join_command(&arguments));
        let input = term.path_label(&root, &display_root(&root));
        term.row(&mut stderr, "input", &input, FOREGROUND);
    }

    let result = store::group_images(&root, config.options)?;
    let summary = format!(
        "groups: {} / unassigned: {}",
        result.groups.len(),
        result.unassigned.len()
    );
    term.row(&mut io::stderr().lock(), "results", &summary, FOREGROUND);
    print_groups(
        &Term::stdout(config.color),
        &mut io::stdout().lock(),
        &root,
        &result,
    )?;
    Ok(())
}

pub(crate) fn run_search(config: &SearchConfig) -> anyhow::Result<()> {
    let root = store::requested_root(config.path.as_deref())?;
    let term = Term::stderr(config.color);
    {
        let mut stderr = io::stderr().lock();
        let arguments: Vec<_> = std::env::args().skip(1).collect();
        term.rule(&mut stderr, "Search");
        term.cmdline(&mut stderr, &help::join_command(&arguments));
        let input = term.path_label(&root, &display_root(&root));
        term.row(&mut stderr, "input", &input, FOREGROUND);
    }

    let hits = FileWarnings::on_stderr(config.color, |output| {
        let hits = engine::search_with_reporter(config, None, output)?;
        output.summary();
        Ok::<_, anyhow::Error>(hits)
    })?;

    let count = match hits.len() {
        0 => "no matches".to_owned(),
        1 => "1 match".to_owned(),
        count => format!("{count} matches"),
    };
    term.row(&mut io::stderr().lock(), "results", &count, FOREGROUND);
    print_hits(
        &Term::stdout(config.color),
        &mut io::stdout().lock(),
        &root,
        &hits,
    );
    Ok(())
}

pub(crate) fn report_error(
    color: ColorChoice,
    title: &str,
    error: &anyhow::Error,
    hint: Option<&str>,
) {
    let term = Term::stderr(color);
    let mut stderr = io::stderr().lock();
    term.error(&mut stderr, title, Some(&format!("{error:#}")), hint);
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn parse_cluster(raw: &[String], color: ColorChoice) -> Result<Action, ParseError> {
    let mut path = None;
    let mut options = Options::default();
    let mut args = raw.iter().map(String::as_str);
    while let Some(argument) = args.next() {
        let (option, inline) = split_argument(argument);
        match (option, inline) {
            (NO_COLOR, None) => {}
            ("--min-cluster-size", _) => {
                let value = argument_value(option, inline, &mut args)?;
                options.min_cluster_size = parse_cluster_count(option, value, 2)?;
            }
            ("--min-samples", _) => {
                let value = argument_value(option, inline, &mut args)?;
                options.min_samples = parse_cluster_count(option, value, 1)?;
            }
            _ if argument.starts_with('-') => {
                return Err(ParseError::unexpected(
                    argument,
                    "unrecognized cluster option",
                ));
            }
            _ if path.is_none() => path = Some(PathBuf::from(argument)),
            _ => return Err(ParseError::unexpected(argument, "expected a single path")),
        }
    }
    Ok(Action::Cluster(ClusterConfig {
        path,
        options,
        color,
    }))
}

fn parse_cluster_count(option: &str, value: &str, minimum: usize) -> Result<usize, ParseError> {
    value
        .parse()
        .ok()
        .filter(|&count| count >= minimum)
        .ok_or_else(|| {
            ParseError::new(
                format!("invalid value for '{option}'"),
                format!("expected a whole number of at least {minimum}, got \"{value}\""),
            )
        })
}

fn parse_download(raw: &[String], color: ColorChoice) -> Result<Action, ParseError> {
    if let Some(argument) = raw.iter().find(|argument| argument.as_str() != NO_COLOR) {
        return Err(ParseError::unexpected(
            argument,
            "download takes no arguments",
        ));
    }
    Ok(Action::Download(color))
}

fn parse_index(raw: &[String], color: ColorChoice) -> Result<Action, ParseError> {
    let mut path = None;
    let mut flags = IndexFlags::default();
    for argument in raw {
        match argument.as_str() {
            NO_COLOR => {}
            "--force" => flags.insert(IndexFlags::FORCE),
            "--prune" => flags.insert(IndexFlags::PRUNE),
            option if option.starts_with('-') => {
                return Err(ParseError::unexpected(option, "unrecognized index option"));
            }
            value if path.is_none() => path = Some(PathBuf::from(value)),
            value => return Err(ParseError::unexpected(value, "expected a single path")),
        }
    }
    Ok(Action::Index(IndexConfig { path, flags, color }))
}

fn parse_search(raw: &[String], color: ColorChoice) -> Result<Action, ParseError> {
    #[rustfmt::skip]
    let mut config = SearchConfig {
        query:  None,
        image:  None,
        path:   None,
        weight: DEFAULT_SEARCH_WEIGHT,
        not:    None,
        limit:  DEFAULT_SEARCH_LIMIT,
        color,
    };
    let mut args = raw.iter().map(String::as_str);
    while let Some(argument) = args.next() {
        apply_search_argument(&mut config, argument, &mut args)?;
    }

    if config.query.is_none() && config.image.is_none() {
        return Err(ParseError::new(
            "missing query",
            "expected query text or an image",
        ));
    }
    Ok(Action::Search(config))
}

fn apply_search_argument<'a>(
    config: &mut SearchConfig,
    argument: &'a str,
    args: &mut impl Iterator<Item = &'a str>,
) -> Result<(), ParseError> {
    let (option, inline) = split_argument(argument);
    match (option, inline) {
        (NO_COLOR, None) => {}
        ("--path", _) => {
            config.path = Some(PathBuf::from(argument_value("--path", inline, args)?));
        }
        ("-i", _) | ("--image", None) => {
            config.image = Some(PathBuf::from(argument_value("-i", inline, args)?));
        }
        ("-w", _) | ("--weight", None) => {
            config.weight = parse_weight(argument_value("-w", inline, args)?)?;
        }
        ("--not", _) => config.not = Some(argument_value("--not", inline, args)?.to_owned()),
        ("-n", _) | ("--limit", None) => {
            config.limit = parse_limit(argument_value("-n", inline, args)?)?;
        }
        _ if config.query.is_none() && !argument.starts_with('-') => {
            config.query = Some(argument.to_owned());
        }
        _ if config.query.is_none() => {
            return Err(ParseError::new("missing query", "expected query text"));
        }
        _ => return Err(ParseError::unexpected(argument, "expected a single query")),
    }
    Ok(())
}

fn parse_serve(raw: &[String], color: ColorChoice) -> Result<Action, ParseError> {
    #[rustfmt::skip]
    let mut config = ServeConfig {
        path: None,
        host: DEFAULT_SERVE_HOST.to_owned(),
        port: DEFAULT_SERVE_PORT,
        open: false,
        color,
    };
    let mut args = raw.iter().map(String::as_str);
    while let Some(argument) = args.next() {
        let (option, inline) = split_argument(argument);
        match (option, inline) {
            (NO_COLOR, None) => {}
            ("--open", None) => config.open = true,
            ("--host", _) => {
                argument_value("--host", inline, &mut args)?.clone_into(&mut config.host);
            }
            ("--port", _) => {
                config.port = parse_port(argument_value("--port", inline, &mut args)?)?;
            }
            _ if config.path.is_none() => config.path = Some(PathBuf::from(argument)),
            _ => return Err(ParseError::unexpected(argument, "expected a single path")),
        }
    }
    Ok(Action::Serve(config))
}

fn split_argument(argument: &str) -> (&str, Option<&str>) {
    match argument.split_once('=') {
        Some((option, value)) => (option, Some(value)),
        None => (argument, None),
    }
}

fn argument_value<'a>(
    flag: &str,
    inline: Option<&'a str>,
    args: &mut impl Iterator<Item = &'a str>,
) -> Result<&'a str, ParseError> {
    inline
        .or_else(|| args.next())
        .ok_or_else(|| ParseError::new(format!("missing value for '{flag}'"), "expected a value"))
}

fn parse_weight(value: &str) -> Result<f64, ParseError> {
    value
        .parse()
        .ok()
        .filter(|weight| (0.0..=1.0).contains(weight))
        .ok_or_else(|| {
            ParseError::new(
                "invalid value for '-w'",
                format!("expected a number between 0 and 1, got \"{value}\""),
            )
        })
}

fn parse_limit(value: &str) -> Result<usize, ParseError> {
    value.parse().map_err(|_| {
        ParseError::new(
            "invalid value for '-n'",
            format!("expected a whole number, got \"{value}\""),
        )
    })
}

fn parse_port(value: &str) -> Result<u16, ParseError> {
    value.parse().map_err(|_| {
        ParseError::new(
            "invalid value for '--port'",
            format!("expected a port number between 1 and 65535, got \"{value}\""),
        )
    })
}

fn display_root(root: &Path) -> String {
    let path = root.display().to_string();
    #[cfg(windows)]
    {
        if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{unc}");
        }
        if let Some(local) = path.strip_prefix(r"\\?\") {
            return local.to_owned();
        }
    }
    path
}

fn print_groups(
    term: &Term,
    out: &mut impl Write,
    root: &Path,
    result: &store::ImageGroups,
) -> io::Result<()> {
    for (index, group) in result.groups.iter().enumerate() {
        let title = format!("Cluster {}", index + 1);
        let count = group.paths.len();
        let percent = 100.0 * group.cohesion;
        let mut stats = format!("{percent:.0}% cohesion · {}", file_count(count));
        if group.unique_images != count {
            stats.push_str(&format!(" · {} unique", group.unique_images));
        }

        print_group_heading(term, out, &title, &stats)?;
        let representative = cluster_path_label(term, root, &group.representative);
        let note = term.paint("  · representative", CYAN);
        writeln!(out, "    {representative}{note}")?;
        for path in group
            .paths
            .iter()
            .filter(|&path| path != &group.representative)
        {
            writeln!(out, "    {}", cluster_path_label(term, root, path))?;
        }
    }

    if !result.unassigned.is_empty() {
        print_group_heading(
            term,
            out,
            "Unassigned",
            &file_count(result.unassigned.len()),
        )?;
        for path in &result.unassigned {
            writeln!(out, "    {}", cluster_path_label(term, root, path))?;
        }
    }
    Ok(())
}

fn print_group_heading(
    term: &Term,
    out: &mut impl Write,
    title: &str,
    stats: &str,
) -> io::Result<()> {
    let title = term.paint(&format!("{title:<12}"), CYAN);
    writeln!(out, "\n  {title}{}", term.paint(stats, FOREGROUND))
}

fn cluster_path_label(term: &Term, root: &Path, path: &Path) -> String {
    let label = term.path_label(&root.join(path), &path.to_string_lossy());
    term.paint(&label, FOREGROUND)
}

fn file_count(count: usize) -> String {
    let unit = if count == 1 { "file" } else { "files" };
    format!("{count} {unit}")
}

fn print_hits(term: &Term, out: &mut impl Write, root: &Path, hits: &[engine::SearchHit]) {
    let columns: Vec<_> = hits
        .iter()
        .map(|hit| {
            let path = Path::new(&hit.path);
            let label = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
            let width = label.chars().count();
            (term.path_label(path, &label), width)
        })
        .collect();
    let path_width = columns
        .iter()
        .map(|(_, width)| *width)
        .max()
        .unwrap_or(0);
    let rank_width = hits.len().to_string().len().max(2);

    if !hits.is_empty() {
        let _ = writeln!(out);
    }
    for (index, (hit, (label, width))) in hits.iter().zip(columns).enumerate() {
        let rank = format!("{:>rank_width$}", index + 1);
        let padding = " ".repeat(path_width - width + 2);
        let score = format!("({:.0}%)", hit.score * 100.0);
        let _ = writeln!(
            out,
            "  {}   {}{}{}",
            term.paint(&rank, CYAN),
            term.paint(&label, FOREGROUND),
            padding,
            term.paint(&score, CYAN),
        );
    }
}

#[cfg(test)]
#[path = "../../tests/cli/mod.rs"]
mod tests;
