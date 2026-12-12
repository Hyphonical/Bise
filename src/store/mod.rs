// SPDX-License-Identifier: AGPL-3.0-only
//! Per-folder index location and discovery.

pub(crate) mod database;
mod quant;

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::ensure;

use crate::cluster::Options;

// ── Constants ────────────────────────────────────────────────────────────────
pub(super) const INDEX_DIR: &str = ".bise";
const INDEX_FILE: &str = "index.redb";

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
pub(crate) struct IndexLocation {
    pub root: PathBuf,
    pub file: PathBuf,
    #[cfg(test)]
    pub dir:  PathBuf,
}

pub(crate) struct ImageGroups {
    pub groups: Vec<ImageGroup>,
    pub unassigned: Vec<PathBuf>,
}

#[rustfmt::skip]
pub(crate) struct ImageGroup {
    pub cohesion:       f64,
    pub unique_images:  usize,
    pub representative: PathBuf,
    pub paths:          Vec<PathBuf>,
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl IndexLocation {
    fn new(root: PathBuf) -> Self {
        let dir = root.join(INDEX_DIR);
        Self {
            root,
            file: dir.join(INDEX_FILE),
            #[cfg(test)]
            dir,
        }
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn create(explicit: Option<&Path>) -> anyhow::Result<IndexLocation> {
    let root = root_path(explicit)?;
    let directory = root.join(INDEX_DIR);
    fs::create_dir_all(&directory)
        .map_err(|error| anyhow::anyhow!("failed to create {}: {error}", directory.display()))?;

    Ok(IndexLocation::new(root))
}

pub(crate) fn discover_indexes(root: &Path) -> anyhow::Result<Vec<IndexLocation>> {
    let mut indexes = Vec::new();
    if let Some(exact) = resolve(Some(root))? {
        indexes.push(exact);
    }

    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let nested_index = directory != root && has_index(&directory)?;
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() && entry.file_name() != INDEX_DIR {
                pending.push(entry.path());
            }
        }
        if nested_index {
            indexes.push(IndexLocation::new(directory));
        }
    }

    Ok(indexes)
}

pub(crate) fn has_index(root: &Path) -> anyhow::Result<bool> {
    match fs::metadata(root.join(INDEX_DIR)) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn requested_root(explicit: Option<&Path>) -> anyhow::Result<PathBuf> {
    Ok(fs::canonicalize(root_path(explicit)?)?)
}

pub(crate) fn group_images(root: &Path, options: Options) -> anyhow::Result<ImageGroups> {
    let location = IndexLocation::new(root.to_path_buf());
    ensure!(
        location.file.try_exists()?,
        "no index found; run `bise index` first"
    );
    let images = database::indexed_images(&location.file)
        .with_context(|| format!("reading index {}", location.file.display()))?;
    let (codes, paths): (Vec<_>, Vec<_>) = images
        .into_iter()
        .map(|image| (image.code, image.paths))
        .unzip();
    let labels = cluster_codes(&codes, options)?;
    group_paths(labels, paths, &codes)
}

/// Cluster codes from one index; codes from different rotation seeds cannot be mixed.
pub(crate) fn cluster_codes(
    codes: &[quant::Code],
    options: Options,
) -> anyhow::Result<Vec<Option<usize>>> {
    crate::cluster::labels(codes.len(), options, |a, b| {
        quant::distance(&codes[a], &codes[b])
    })
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn group_paths(
    labels: Vec<Option<usize>>,
    paths: Vec<Vec<PathBuf>>,
    codes: &[quant::Code],
) -> anyhow::Result<ImageGroups> {
    let mut grouped = BTreeMap::<_, Vec<_>>::new();
    let mut unassigned = Vec::new();
    for (index, (label, paths)) in labels.into_iter().zip(paths).enumerate() {
        if let Some(label) = label {
            grouped.entry(label).or_default().push((index, paths));
        } else {
            unassigned.extend(paths);
        }
    }

    let mut groups = grouped
        .into_values()
        .map(|images| describe_group(images, codes))
        .collect::<anyhow::Result<Vec<_>>>()?;
    groups.sort_by(|left, right| {
        right
            .cohesion
            .total_cmp(&left.cohesion)
            .then_with(|| right.unique_images.cmp(&left.unique_images))
            .then_with(|| left.representative.cmp(&right.representative))
    });
    unassigned.sort_unstable();
    Ok(ImageGroups { groups, unassigned })
}

fn describe_group(
    images: Vec<(usize, Vec<PathBuf>)>,
    codes: &[quant::Code],
) -> anyhow::Result<ImageGroup> {
    let unique_images = images.len();
    let group_codes: Vec<_> = images.iter().map(|(index, _)| &codes[*index]).collect();
    let (cohesion, center) = quant::group_quality(&group_codes).context("empty image group")?;
    let representative = images[center]
        .1
        .iter()
        .min()
        .context("image has no indexed paths")?;
    let representative = representative.clone();
    let mut paths: Vec<_> = images.into_iter().flat_map(|(_, paths)| paths).collect();
    paths.sort_unstable();
    Ok(ImageGroup {
        cohesion,
        unique_images,
        representative,
        paths,
    })
}

fn resolve(explicit: Option<&Path>) -> anyhow::Result<Option<IndexLocation>> {
    let root = root_path(explicit)?;
    Ok(has_index(&root)?.then(|| IndexLocation::new(root)))
}

fn root_path(explicit: Option<&Path>) -> anyhow::Result<PathBuf> {
    match explicit {
        Some(path) if path.is_absolute() => Ok(path.to_path_buf()),
        Some(path) => Ok(std::env::current_dir()?.join(path)),
        None => Ok(std::env::current_dir()?),
    }
}

#[cfg(test)]
#[path = "../../tests/store/location.rs"]
mod tests;
