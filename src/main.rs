// SPDX-License-Identifier: AGPL-3.0-only
//! Bise single-binary entrypoint.

mod cli;
mod cluster;
mod download;
mod engine;
mod gui;
mod indexer;
mod model;
mod store;
mod tokenizer;
mod video;
mod web;

use std::io;

use crate::cli::Action;
use crate::cli::ColorChoice;
use crate::cli::Term;

// ── Functions ────────────────────────────────────────────────────────────────
fn main() {
    let (result, color, title, hint) = match cli::parse() {
        Action::Cluster(config) => (
            cli::run_cluster(&config),
            config.color,
            "cluster failed",
            None,
        ),
        Action::Download(color) => (run_download(color), color, "download failed", None),
        Action::Index(config) => (cli::run_index(&config), config.color, "index failed", None),
        Action::Search(config) => (
            cli::run_search(&config),
            config.color,
            "search failed",
            None,
        ),
        Action::Serve(config) => (
            web::run_blocking(&config),
            config.color,
            "serve failed",
            Some("see bise --help"),
        ),
        Action::Window => (gui::run_window(), ColorChoice::Auto, "window failed", None),
        Action::Exit(code) => std::process::exit(code),
    };

    let code = match result {
        Ok(()) => 0,
        Err(error) => {
            cli::report_error(color, title, &error, hint);
            1
        }
    };
    std::process::exit(code);
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn run_download(color: ColorChoice) -> anyhow::Result<()> {
    let term = Term::stderr(color);
    let mut stderr = io::stderr().lock();
    download::run(&term, &mut stderr)
}
