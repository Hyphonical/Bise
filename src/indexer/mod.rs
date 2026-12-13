// SPDX-License-Identifier: AGPL-3.0-only
//! Discover media and decide which files need embeddings.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::io::Seek;
use std::path::Path;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use anyhow::Context;
use anyhow::ensure;
use ignore::gitignore::Gitignore;
use image::ImageFormat;

use crate::cli::IndexFlags;
use crate::store;
use crate::store::database::ContentHash;
use crate::store::database::PathRecord;
use crate::store::database::Store;
use crate::video;

// ── Constants ────────────────────────────────────────────────────────────────
const HEADER_BYTES: u64 = 512;
const IGNORE_FILE: &str = ".biseignore";

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Unchanged,
    Reuse,
    Embed,
    Duplicate,
}

#[rustfmt::skip]
#[derive(Debug)]
pub(crate) struct Candidate {
    pub path:   PathBuf,
    pub record: PathRecord,
    pub action: Action,
    pub media:  Media,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Media {
    Image(ImageFormat),
    Video,
}

enum Discovery {
    File(PathBuf),
    Directory(PathBuf),
}

#[rustfmt::skip]
struct Directory {
    path:     PathBuf,
    matchers: Vec<Gitignore>,
}

#[rustfmt::skip]
#[derive(Default)]
struct DiscoveryQueue {
    pending: Vec<Directory>,
    files:   Vec<PathBuf>,
}

#[derive(PartialEq, Eq)]
struct FileStamp {
    size: u64,
    modified_ns: u64,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl Media {
    pub(crate) fn kind(self) -> &'static str {
        match self {
            Self::Image(_) => "image",
            Self::Video => "video",
        }
    }
}

impl DiscoveryQueue {
    fn visit(
        &mut self,
        path: &Path,
        mut matchers: Vec<Gitignore>,
        warn: &mut impl FnMut(&Path, &anyhow::Error),
    ) -> anyhow::Result<()> {
        add_ignore_file(path, &mut matchers)?;
        let entries = fs::read_dir(path).context("reading directory")?;

        for entry in entries {
            let result = entry
                .context("reading directory entry")
                .and_then(|entry| discover_entry(&entry, &matchers));
            match result {
                Ok(Some(Discovery::Directory(path))) => self.pending.push(Directory {
                    path,
                    matchers: matchers.clone(),
                }),
                Ok(Some(Discovery::File(path))) => self.files.push(path),
                Ok(None) => {}
                Err(error) => warn(path, &error),
            }
        }
        Ok(())
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn scan(
    root: &Path,
    store: &Store,
    flags: IndexFlags,
    mut warn: impl FnMut(&Path, &anyhow::Error),
) -> anyhow::Result<Vec<Candidate>> {
    let paths = discover(root, &mut warn)?;
    let mut candidates = Vec::new();
    let mut pending = BTreeSet::new();

    for path in paths {
        match inspect(&path, root, store, flags) {
            Ok(Some(mut candidate)) => {
                if candidate.action == Action::Embed && !pending.insert(candidate.record.hash) {
                    candidate.action = Action::Duplicate;
                }
                candidates.push(candidate);
            }
            Err(error) => warn(&path, &error),
            Ok(None) => {}
        }
    }

    Ok(candidates)
}

pub(crate) fn sniff_image(header: &[u8]) -> Option<ImageFormat> {
    match header {
        [0xFF, 0xD8, 0xFF, ..] => Some(ImageFormat::Jpeg),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some(ImageFormat::Png),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some(ImageFormat::Gif),
        [b'I', b'I', 42 | 43, 0, ..] | [b'M', b'M', 0, 42 | 43, ..] => Some(ImageFormat::Tiff),
        [b'B', b'M', _, _, _, _, 0, 0, 0, 0, _, _, _, _, ..] => Some(ImageFormat::Bmp),
        _ if riff_type(header) == Some(b"WEBP") => Some(ImageFormat::WebP),
        _ => None,
    }
}

pub(crate) fn verify_file(path: &Path, record: &PathRecord) -> anyhow::Result<()> {
    let stamp = file_stamp(path)?;
    ensure!(
        stamp.size == record.size && stamp.modified_ns == record.modified_ns,
        "file changed while indexing"
    );
    let current = fingerprint(path, fs::File::open(path)?, &stamp)?;
    ensure!(current.hash == record.hash, "file changed while indexing");
    Ok(())
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn inspect(
    path: &Path,
    root: &Path,
    store: &Store,
    flags: IndexFlags,
) -> anyhow::Result<Option<Candidate>> {
    let relative = path.strip_prefix(root)?;
    let stamp = file_stamp(path)?;
    let mut file = fs::File::open(path).context("opening file")?;
    let Some(media) = media_format(&mut file, flags)? else {
        return Ok(None);
    };

    let forced = flags.contains(IndexFlags::FORCE);
    if !forced
        && let Some(record) = store.get_path(relative)?
        && record.size == stamp.size
        && record.modified_ns == stamp.modified_ns
    {
        return Ok(Some(Candidate {
            path: relative.to_path_buf(),
            record,
            action: Action::Unchanged,
            media,
        }));
    }

    let record = fingerprint(path, file, &stamp)?;
    let action = if !forced && store.contains_file(&record.hash)? {
        Action::Reuse
    } else {
        Action::Embed
    };
    Ok(Some(Candidate {
        path: relative.to_path_buf(),
        record,
        action,
        media,
    }))
}

fn fingerprint(path: &Path, mut file: fs::File, stamp: &FileStamp) -> anyhow::Result<PathRecord> {
    file.rewind().context("rewinding file")?;
    let hash = hash_file(file)?;
    ensure!(file_stamp(path)? == *stamp, "file changed while scanning");
    Ok(PathRecord {
        hash,
        size: stamp.size,
        modified_ns: stamp.modified_ns,
    })
}

fn discover(
    root: &Path,
    warn: &mut impl FnMut(&Path, &anyhow::Error),
) -> anyhow::Result<Vec<PathBuf>> {
    let metadata =
        fs::symlink_metadata(root).with_context(|| format!("inspecting {}", root.display()))?;
    ensure!(
        metadata.is_dir(),
        "index root is not a directory: {}",
        root.display()
    );

    let mut queue = DiscoveryQueue::default();
    queue.pending.push(Directory {
        path: root.to_path_buf(),
        matchers: Vec::new(),
    });
    while let Some(directory) = queue.pending.pop() {
        if let Err(error) = queue.visit(&directory.path, directory.matchers, warn) {
            if directory.path == root {
                return Err(error).with_context(|| format!("scanning {}", root.display()));
            }
            warn(&directory.path, &error);
        }
    }

    queue.files.sort();
    Ok(queue.files)
}

fn discover_entry(
    entry: &fs::DirEntry,
    matchers: &[Gitignore],
) -> anyhow::Result<Option<Discovery>> {
    let path = entry.path();
    let kind = entry
        .file_type()
        .with_context(|| format!("inspecting {}", path.display()))?;
    if is_ignored(matchers, &path, kind) {
        return Ok(None);
    }
    if kind.is_file() && entry.file_name() != IGNORE_FILE {
        return Ok(Some(Discovery::File(path)));
    }
    if kind.is_dir()
        && entry.file_name() != store::INDEX_DIR
        && !store::has_index(&path).with_context(|| format!("checking {}", path.display()))?
    {
        return Ok(Some(Discovery::Directory(path)));
    }

    Ok(None)
}

fn is_ignored(matchers: &[Gitignore], path: &Path, kind: fs::FileType) -> bool {
    matchers
        .iter()
        .rev()
        .map(|matcher| matcher.matched(path, kind.is_dir()))
        .find(|result| !result.is_none())
        .is_some_and(|result| result.is_ignore())
}

fn add_ignore_file(directory: &Path, matchers: &mut Vec<Gitignore>) -> anyhow::Result<()> {
    let path = directory.join(IGNORE_FILE);
    match fs::metadata(&path) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("checking {}", path.display())),
    }

    let (matcher, error) = Gitignore::new(&path);
    if let Some(error) = error {
        return Err(error).with_context(|| format!("reading {}", path.display()));
    }

    matchers.push(matcher);
    Ok(())
}

fn media_format(file: &mut fs::File, flags: IndexFlags) -> anyhow::Result<Option<Media>> {
    let mut header = Vec::new();
    file.by_ref()
        .take(HEADER_BYTES)
        .read_to_end(&mut header)
        .context("reading file header")?;

    if let Some(format) = sniff_image(&header) {
        return Ok(Some(Media::Image(format)));
    }
    let video = !flags.contains(IndexFlags::IMAGES) && video::content_type(&header).is_some();
    Ok(video.then_some(Media::Video))
}

pub(crate) fn riff_type(header: &[u8]) -> Option<&[u8]> {
    if !header.starts_with(b"RIFF") {
        return None;
    }
    let size = u32::from_le_bytes(header.get(4..8)?.try_into().ok()?);
    if size < 4 {
        return None;
    }
    header.get(8..12)
}

fn file_stamp(path: &Path) -> anyhow::Result<FileStamp> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("failed to inspect {}", path.display()))?;
    ensure!(metadata.is_file(), "not a regular file: {}", path.display());

    let modified = metadata
        .modified()
        .with_context(|| format!("failed to read modification time: {}", path.display()))?
        .duration_since(UNIX_EPOCH)
        .with_context(|| format!("modification time predates 1970: {}", path.display()))?;
    let modified_ns =
        u64::try_from(modified.as_nanos()).context("modification time is out of range")?;

    Ok(FileStamp {
        size: metadata.len(),
        modified_ns,
    })
}

fn hash_file(file: fs::File) -> anyhow::Result<ContentHash> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(file).context("hashing file")?;

    Ok(*hasher.finalize().as_bytes())
}

#[cfg(test)]
#[path = "../../tests/indexer/mod.rs"]
mod tests;
