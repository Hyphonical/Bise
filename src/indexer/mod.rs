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
    pub format: ImageFormat,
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
    let Some(format) = image_format(&mut file)? else {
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
            format,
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
        format,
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

fn image_format(file: &mut fs::File) -> anyhow::Result<Option<ImageFormat>> {
    let mut header = Vec::new();
    file.by_ref()
        .take(HEADER_BYTES)
        .read_to_end(&mut header)
        .context("reading file header")?;

    let format = sniff_image(&header);
    ensure!(
        format.is_some() || !sniff_video(&header),
        "video indexing is unavailable"
    );
    Ok(format)
}

fn riff_type(header: &[u8]) -> Option<&[u8]> {
    if !header.starts_with(b"RIFF") {
        return None;
    }
    let size = u32::from_le_bytes(header.get(4..8)?.try_into().ok()?);
    if size < 4 {
        return None;
    }
    header.get(8..12)
}

fn sniff_video(header: &[u8]) -> bool {
    riff_type(header) == Some(b"AVI ") || has_video_brand(header) || has_video_doc_type(header)
}

fn has_video_brand(header: &[u8]) -> bool {
    let [a, b, c, d, b'f', b't', b'y', b'p', major @ ..] = header else {
        return false;
    };
    let size = u32::from_be_bytes([*a, *b, *c, *d]);
    if size < 16 || size % 4 != 0 || major.len() < 8 {
        return false;
    }

    let end = usize::try_from(size).map_or(header.len(), |size| size.min(header.len()));
    let (compatible, _) = header[16..end].as_chunks::<4>();
    let mut brands =
        std::iter::once(&header[8..12]).chain(compatible.iter().map(|brand| &brand[..]));
    brands.any(|brand| {
        matches!(
            brand,
            b"isom" | b"iso2" | b"mp41" | b"mp42" | b"avc1" | b"qt  " | b"M4V "
        )
    })
}

fn has_video_doc_type(header: &[u8]) -> bool {
    let Some(header) = header.strip_prefix(&[0x1A, 0x45, 0xDF, 0xA3]) else {
        return false;
    };
    let Some((size, fields)) = ebml_size(header) else {
        return false;
    };
    let mut fields = &fields[..size.min(fields.len())];
    while let Some(&first) = fields.first() {
        let Ok(id_len) = usize::try_from(first.leading_zeros() + 1) else {
            return false;
        };
        if id_len > 4 || id_len > fields.len() {
            return false;
        }
        let (id, rest) = fields.split_at(id_len);
        let Some((size, value)) = ebml_size(rest) else {
            return false;
        };
        let Some((value, rest)) = value.split_at_checked(size) else {
            return false;
        };
        if id == [0x42, 0x82] {
            return matches!(value, b"matroska" | b"webm");
        }
        fields = rest;
    }
    false
}

fn ebml_size(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let first = *bytes.first()?;
    let len = usize::try_from(first.leading_zeros()).ok()? + 1;
    if len > 8 {
        return None;
    }
    let (encoded, rest) = bytes.split_at_checked(len)?;
    let mask = 0xFF_u8 >> (len - 1) >> 1;
    let size = encoded[1..]
        .iter()
        .try_fold(usize::from(first & mask), |size, &byte| {
            size.checked_mul(256)?.checked_add(usize::from(byte))
        })?;
    Some((size, rest))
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
