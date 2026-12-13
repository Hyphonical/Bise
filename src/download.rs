// SPDX-License-Identifier: AGPL-3.0-only
//! Explicit model downloads and local model resolution.

use std::fs;
use std::fs::File;
use std::fs::OpenOptions;
use std::io;
use std::io::Read;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use sha2::Digest;
use sha2::Sha256;

use crate::cli::CYAN;
use crate::cli::FOREGROUND;
use crate::cli::Progress;
use crate::cli::Term;

// ── Constants ────────────────────────────────────────────────────────────────
const MODEL_URL: &str = "https://huggingface.co/Hyphonical/Mistral-Multimodal-Embed-1B-Burn/resolve/931c3a452521e3292ff48543574c86c1aee4d1f3";
const CHUNK: usize = 64 * 1024;
#[rustfmt::skip]
const FILES: &[ModelFile] = &[
    ModelFile {
        name:   "text.bpk",
        label:  "text",
        size:   1_565_378_304,
        sha256: "e71bda8d51c946f9dda51134cf26fde311b9307c78300b2dc2289639a3347f5e",
    },
    ModelFile {
        name:   "vision.bpk",
        label:  "vision",
        size:   817_122_048,
        sha256: "514da62c408338a3eb2624fbbff21b8f11532f86bb600510f22a53f9b13e5ac8",
    },
    ModelFile {
        name:   "temporal.bpk",
        label:  "temporal",
        size:   100_779_776,
        sha256: "46592cd2b57ace0484c81798d53c11a8cea214ccc14ff1abc0558f15f425008d",
    },
    ModelFile {
        name:   "tokenizer.json",
        label:  "tokenizer",
        size:   17_078_379,
        sha256: "4cf03ba7a9f5527b5fb6f948b14d683a17a12e152ff9c7195aef3964b2e98471",
    },
];

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
struct ModelFile {
    name:   &'static str,
    label:  &'static str,
    size:   usize,
    sha256: &'static str,
}

#[rustfmt::skip]
pub(crate) struct ModelFiles {
    pub text:      PathBuf,
    pub vision:    PathBuf,
    pub tokenizer: PathBuf,
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn run(term: &Term, stderr: &mut io::StderrLock<'_>) -> anyhow::Result<()> {
    let directory = model_home()?;
    fs::create_dir_all(&directory).with_context(|| format!("creating {}", directory.display()))?;
    term.rule(stderr, "Download");
    term.cmdline(stderr, "bise download");
    term.row(stderr, "model", "Mistral-Multimodal-Embed-1B", FOREGROUND);
    let target = term.relative_path_label(&directory);
    term.row(stderr, "target", &target, FOREGROUND);
    for file in FILES {
        fetch(file, &directory, term, stderr)?;
    }
    term.done(stderr, "download", "done", None);
    Ok(())
}

pub(crate) fn resolve_model_files() -> anyhow::Result<ModelFiles> {
    let directories = model_directories()?;
    Ok(ModelFiles {
        text: find_file(&directories, "text.bpk")?,
        vision: find_file(&directories, "vision.bpk")?,
        tokenizer: find_file(&directories, "tokenizer.json")?,
    })
}

pub(crate) fn resolve_weight(name: &str) -> anyhow::Result<PathBuf> {
    find_file(&model_directories()?, name)
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn model_home() -> anyhow::Result<PathBuf> {
    Ok(dirs::home_dir()
        .context("cannot find home directory")?
        .join(".bise")
        .join("models"))
}

fn model_directories() -> anyhow::Result<[PathBuf; 3]> {
    let executable = std::env::current_exe().context("cannot find executable")?;
    let executable_dir = executable
        .parent()
        .context("executable has no parent directory")?;
    Ok([
        model_home()?,
        std::env::current_dir()?.join("models"),
        executable_dir.join("models"),
    ])
}

fn find_file(directories: &[PathBuf], name: &str) -> anyhow::Result<PathBuf> {
    directories
        .iter()
        .map(|directory| directory.join(name))
        .find(|path| path.is_file())
        .with_context(|| format!("model file {name} not found; run bise download"))
}

fn verify_file(path: &Path, expected: &str) -> anyhow::Result<()> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; CHUNK];

    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }

    anyhow::ensure!(
        checksum_matches(&hasher.finalize(), expected),
        "checksum mismatch: {}",
        path.display()
    );

    Ok(())
}

fn fetch(
    file: &ModelFile,
    directory: &Path,
    term: &Term,
    stderr: &mut io::StderrLock<'_>,
) -> anyhow::Result<()> {
    let destination = directory.join(file.name);

    if destination.exists() {
        verify_file(&destination, file.sha256).with_context(|| {
            format!(
                "existing model is invalid; move or remove {} and run bise download again",
                destination.display()
            )
        })?;
        let label = term.path_label(&destination, file.name);
        term.row(stderr, "found", &label, CYAN);
        return Ok(());
    }

    let url = format!("{MODEL_URL}/{}", file.name);
    let mut response = ureq::get(&url)
        .call()
        .with_context(|| format!("downloading {}", file.name))?;

    let temporary = directory.join(format!("{}.{}.part", file.name, std::process::id()));
    let output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .with_context(|| format!("creating {}", temporary.display()))?;

    let progress = Progress::new_bytes(term, stderr, file.label, file.size);
    let result = download_body(&mut response, output, file, progress);
    publish_and_clean(&temporary, &destination, result)
}

fn publish_and_clean(
    temporary: &Path,
    destination: &Path,
    downloaded: anyhow::Result<()>,
) -> anyhow::Result<()> {
    let published = downloaded.and_then(|()| {
        fs::hard_link(temporary, destination)
            .with_context(|| format!("saving {}", destination.display()))
    });

    let cleanup =
        fs::remove_file(temporary).with_context(|| format!("removing {}", temporary.display()));

    match (published, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
        (Err(error), Err(cleanup_error)) => {
            Err(error.context(format!("cleanup also failed: {cleanup_error:#}")))
        }
    }
}

fn download_body(
    response: &mut ureq::http::Response<ureq::Body>,
    mut output: File,
    file: &ModelFile,
    mut progress: Progress<'_>,
) -> anyhow::Result<()> {
    let mut buffer = vec![0; CHUNK];
    let mut hasher = Sha256::new();
    let mut written = 0usize;

    loop {
        let count = response
            .body_mut()
            .as_reader()
            .read(&mut buffer)
            .context("download interrupted")?;

        if count == 0 {
            break;
        }

        written = written
            .checked_add(count)
            .context("download is too large")?;
        anyhow::ensure!(
            written <= file.size,
            "download is larger than expected: {}",
            file.name
        );

        output.write_all(&buffer[..count])?;
        hasher.update(&buffer[..count]);
        progress.update(written);
    }

    anyhow::ensure!(written == file.size, "download truncated: {}", file.name);
    anyhow::ensure!(
        checksum_matches(&hasher.finalize(), file.sha256),
        "checksum mismatch: {}",
        file.name
    );

    output.flush()?;
    progress.finish();

    Ok(())
}

fn checksum_matches(digest: &[u8], expected: &str) -> bool {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let (pairs, remainder) = expected.as_bytes().as_chunks::<2>();
    remainder.is_empty()
        && pairs.len() == digest.len()
        && digest.iter().zip(pairs).all(|(&byte, pair)| {
            pair[0] == HEX[usize::from(byte >> 4)] && pair[1] == HEX[usize::from(byte & 15)]
        })
}

#[cfg(test)]
#[path = "../tests/download/mod.rs"]
mod tests;
