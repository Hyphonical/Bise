// SPDX-License-Identifier: AGPL-3.0-only
//! Indexing and search operations shared by the CLI and web UI.

use std::collections::BTreeSet;
use std::fs;
use std::fs::File;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::ensure;
use burn::tensor::Device;
use serde::Serialize;

use crate::cli::FileWarnings;
use crate::cli::IndexConfig;
use crate::cli::IndexFlags;
use crate::cli::SearchConfig;
use crate::download;
use crate::indexer::Action;
use crate::indexer::Candidate;
use crate::indexer::Media;
use crate::model;
use crate::store;
use crate::store::database::ContentHash;
use crate::store::database::Identity;
use crate::store::database::PieceLocation;
use crate::store::database::Store;
use crate::video;

// ── Types ────────────────────────────────────────────────────────────────────
#[rustfmt::skip]
#[derive(Debug, Serialize)]
pub(crate) struct SearchHit {
    pub path:     String,
    pub score:    f32,
    pub location: PieceLocation,
}

#[rustfmt::skip]
struct Encoders<'a> {
    files:  &'a download::ModelFiles,
    device: &'a Device,
    image:  Option<model::ImageEncoder>,
    text:   Option<model::TextEncoder>,
}

#[rustfmt::skip]
struct IndexRun<'a> {
    database:  &'a Store,
    root:      &'a Path,
    encoders:  Encoders<'a>,
    refreshed: BTreeSet<ContentHash>,
    video:     Option<video::Indexer>,
}

#[rustfmt::skip]
pub(crate) struct IndexSummary {
    pub counts:        MediaCounts,
    pub missing:       usize,
    pub video_warning: Option<String>,
}

#[derive(Default, Serialize)]
pub(crate) struct MediaCounts {
    pub images: usize,
    pub videos: usize,
}

#[derive(Clone, Copy)]
pub(crate) enum Report<'a> {
    IndexReady(&'a store::IndexLocation, usize),
    FileFinished { done: usize, total: usize },
    FilesFinished,
    FileError(&'a Path, &'a anyhow::Error),
    DeviceSelected { name: &'a str, is_gpu: bool },
    Notice(&'a str),
    DirectorySummary(&'a MediaCounts),
}

#[rustfmt::skip]
struct SearchQuery<'a> {
    identity:  &'a Identity,
    embedding: &'a [f32],
    limit:     usize,
}

// ── Traits ───────────────────────────────────────────────────────────────────
pub(crate) trait Reporter {
    fn report(&mut self, event: Report<'_>);

    fn record(&mut self, path: &Path, error: &anyhow::Error) {
        self.report(Report::FileError(path, error));
    }
}

// ── Impls ────────────────────────────────────────────────────────────────────
impl<'a> Encoders<'a> {
    fn new(files: &'a download::ModelFiles, device: &'a Device) -> Self {
        Self {
            files,
            device,
            image: None,
            text: None,
        }
    }

    fn image(&mut self) -> anyhow::Result<&mut model::ImageEncoder> {
        if self.image.is_none() {
            self.image = Some(model::ImageEncoder::load(&self.files.vision, self.device)?);
        }
        self.image.as_mut().context("image encoder unavailable")
    }

    fn text(&mut self) -> anyhow::Result<&mut model::TextEncoder> {
        if self.text.is_none() {
            self.text = Some(model::TextEncoder::load(
                &self.files.text,
                &self.files.tokenizer,
                self.device,
            )?);
        }
        self.text.as_mut().context("text encoder unavailable")
    }
}

impl IndexRun<'_> {
    fn process(
        &mut self,
        candidates: Vec<Candidate>,
        progress: &dyn Fn(String),
        reporter: &mut impl Reporter,
    ) -> MediaCounts {
        let mut counts = MediaCounts::default();
        let total = candidates.len();
        progress(format!("indexing {total} files"));

        for (index, candidate) in candidates.into_iter().enumerate() {
            let path = self.root.join(&candidate.path);
            let done = index + 1;
            progress(format!("indexing {done} of {total}"));
            match self.index_file(&candidate, &path) {
                Ok(()) => match candidate.media {
                    Media::Image(_) => counts.images += 1,
                    Media::Video => counts.videos += 1,
                },
                Err(error) => reporter.record(&path, &error),
            }
            reporter.report(Report::FileFinished { done, total });
        }
        reporter.report(Report::FilesFinished);
        counts
    }

    fn index_file(&mut self, candidate: &Candidate, path: &Path) -> anyhow::Result<()> {
        let Candidate {
            path: relative,
            record,
            action,
            media,
        } = candidate;
        if *action == Action::Unchanged {
            return Ok(());
        }
        if self.can_reuse(candidate)? {
            return self.database.attach_path(relative, record);
        }

        match media {
            Media::Image(format) => {
                let bytes = read_checked(path, &record.hash)?;
                let embedding = self.encoders.image()?.encode(&bytes, *format)?;
                self.database.put_image(relative, record, &embedding)?;
            }
            Media::Video => {
                let video = self
                    .video
                    .as_mut()
                    .context("video indexing is unavailable")?;
                let device = self.encoders.device;
                let vision = self.encoders.image()?.vision();
                let embedded = video.embed(path, vision, device)?;
                crate::indexer::verify_file(path, record)?;
                self.database.put_video(relative, record, &embedded)?;
            }
        }
        self.refreshed.insert(record.hash);
        Ok(())
    }

    fn can_reuse(&self, candidate: &Candidate) -> anyhow::Result<bool> {
        let hash = &candidate.record.hash;
        match candidate.action {
            Action::Duplicate => Ok(self.refreshed.contains(hash)),
            Action::Reuse => self.database.matches_type(hash, candidate.media.kind()),
            Action::Unchanged | Action::Embed => Ok(false),
        }
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn run_index_with_progress(
    config: &IndexConfig,
    progress: &dyn Fn(String),
) -> anyhow::Result<IndexSummary> {
    FileWarnings::on_stderr(config.color, |output| {
        let summary = index_folder(config, progress, output)?;
        output.report(Report::DirectorySummary(&summary.counts));
        output.warn_missing(summary.missing, config.path.as_deref());
        output.summary();
        Ok(summary)
    })
}

pub(crate) fn search(
    config: &SearchConfig,
    image_bytes: Option<&[u8]>,
) -> anyhow::Result<Vec<SearchHit>> {
    FileWarnings::on_stderr(config.color, |output| {
        let hits = search_with_reporter(config, image_bytes, output)?;
        output.summary();
        Ok(hits)
    })
}

pub(crate) fn search_with_reporter(
    config: &SearchConfig,
    image_bytes: Option<&[u8]>,
    output: &mut impl Reporter,
) -> anyhow::Result<Vec<SearchHit>> {
    let requested = store::requested_root(config.path.as_deref())?;
    let indexes = store::discover_indexes(&requested)?;
    ensure!(
        !indexes.is_empty(),
        "no index found; run `bise index` first"
    );
    let files = download::resolve_model_files()?;
    let identity = model_identity();
    search_indexes(config, image_bytes, &indexes, (&files, &identity), output)
}

pub(crate) fn index_folder(
    config: &IndexConfig,
    progress: &dyn Fn(String),
    reporter: &mut impl Reporter,
) -> anyhow::Result<IndexSummary> {
    let requested = store::requested_root(config.path.as_deref())?;
    let (video, video_warning) = video_tools(config.flags);
    if let Some(warning) = &video_warning {
        reporter.report(Report::Notice(warning));
    }
    let files = download::resolve_model_files()?;
    let identity = model_identity();
    let location = store::create(Some(&requested))?;
    let database = Store::create(&location.file, &identity)
        .with_context(|| format!("opening index {}", location.file.display()))?;

    let mut flags = config.flags;
    if video.is_none() {
        flags.insert(IndexFlags::IMAGES);
    }
    let candidates = crate::indexer::scan(&location.root, &database, flags, |path, error| {
        reporter.record(path, error);
    })?;
    let (device, name, is_gpu) = model::preferred_device();
    reporter.report(Report::DeviceSelected {
        name: &name,
        is_gpu,
    });
    reporter.report(Report::IndexReady(&location, candidates.len()));
    #[rustfmt::skip]
    let mut run = IndexRun {
        database:  &database,
        root:      &location.root,
        encoders:  Encoders::new(&files, &device),
        refreshed: BTreeSet::new(),
        video,
    };
    let counts = run.process(candidates, progress, reporter);
    let missing = prune_missing(&database, &location.root, config.flags, reporter)?;
    let summary = IndexSummary {
        counts,
        missing,
        video_warning,
    };
    Ok(summary)
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn video_tools(flags: IndexFlags) -> (Option<video::Indexer>, Option<String>) {
    if flags.contains(IndexFlags::IMAGES) {
        return (None, None);
    }
    match video::Indexer::detect() {
        Ok(tools) => (Some(tools), None),
        Err(error) => (None, Some(format!("{error}; indexing images only."))),
    }
}

fn search_indexes(
    config: &SearchConfig,
    image_bytes: Option<&[u8]>,
    indexes: &[store::IndexLocation],
    (files, identity): (&download::ModelFiles, &Identity),
    reporter: &mut impl Reporter,
) -> anyhow::Result<Vec<SearchHit>> {
    let (device, name, is_gpu) = model::preferred_device();
    reporter.report(Report::DeviceSelected {
        name: &name,
        is_gpu,
    });

    let mut encoders = Encoders::new(files, &device);
    let embedding = search_embedding(config, image_bytes, &mut encoders)?;
    let excluded_image = if image_bytes.is_none() {
        config.image.as_deref().map(fs::canonicalize).transpose()?
    } else {
        None
    };
    #[rustfmt::skip]
    let query = SearchQuery {
        identity,
        embedding: &embedding,
        limit:     config.limit,
    };
    collect_hits_excluding(indexes, &query, excluded_image.as_deref(), reporter)
}

fn prune_missing(
    database: &Store,
    root: &Path,
    flags: IndexFlags,
    reporter: &mut impl Reporter,
) -> anyhow::Result<usize> {
    let missing = missing_paths(database, root, |path, error| reporter.record(path, error))?;
    if !flags.contains(IndexFlags::PRUNE) {
        return Ok(missing.len());
    }
    for path in missing {
        if let Err(error) = database.remove_path(&path) {
            reporter.record(&root.join(path), &error);
        }
    }
    Ok(0)
}

fn missing_paths(
    database: &Store,
    root: &Path,
    mut warn: impl FnMut(&Path, &anyhow::Error),
) -> anyhow::Result<Vec<PathBuf>> {
    let mut missing = Vec::new();
    for path in database.paths()? {
        let absolute = root.join(&path);
        match inside_nested_index(root, &path) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(error) => {
                warn(&absolute, &error);
                continue;
            }
        }
        match fs::symlink_metadata(&absolute) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => missing.push(path),
            Err(error) => warn(&absolute, &error.into()),
        }
    }
    Ok(missing)
}

fn inside_nested_index(root: &Path, path: &Path) -> anyhow::Result<bool> {
    let mut directory = root.to_path_buf();
    let Some(parent) = path.parent() else {
        return Ok(false);
    };
    for part in parent.components() {
        directory.push(part.as_os_str());
        if store::has_index(&directory)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn model_identity() -> Identity {
    Identity {
        model: "mistral-multimodal-embed-1b-burn-931c3a452521e3292ff48543574c86c1aee4d1f3"
            .to_owned(),
        preprocessing: "rgb-bilinear-max896-pad-grid28-v2".to_owned(),
        dimensions: 1024,
    }
}

fn search_embedding(
    config: &SearchConfig,
    image_bytes: Option<&[u8]>,
    encoders: &mut Encoders<'_>,
) -> anyhow::Result<Vec<f32>> {
    let text = config
        .query
        .as_deref()
        .map(|query| encoders.text()?.encode(query))
        .transpose()?;
    let image = query_image(config.image.as_deref(), image_bytes, encoders)?;
    let negative = config
        .not
        .as_deref()
        .map(|query| encoders.text()?.encode(query))
        .transpose()?;
    combine_query(text, image, negative, config.weight as f32)
}

fn query_image(
    path: Option<&Path>,
    uploaded: Option<&[u8]>,
    encoders: &mut Encoders<'_>,
) -> anyhow::Result<Option<Vec<f32>>> {
    let bytes;
    let source = match (uploaded, path) {
        (Some(bytes), _) => bytes,
        (None, Some(path)) => {
            bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
            &bytes
        }
        (None, None) => return Ok(None),
    };
    let label = path.map_or_else(
        || "uploaded image".to_owned(),
        |path| path.display().to_string(),
    );
    let format = crate::indexer::sniff_image(source)
        .with_context(|| format!("{label}: unrecognized image format"))?;
    encoders
        .image()?
        .encode(source, format)
        .map(Some)
        .with_context(|| format!("processing {label}"))
}

fn combine_query(
    text: Option<Vec<f32>>,
    image: Option<Vec<f32>>,
    negative: Option<Vec<f32>>,
    weight: f32,
) -> anyhow::Result<Vec<f32>> {
    let mut query = match (text, image) {
        (Some(text), Some(image)) => {
            ensure!(text.len() == image.len(), "query dimensions do not match");
            text.into_iter()
                .zip(image)
                .map(|(text, image)| weight * text + (1.0 - weight) * image)
                .collect()
        }
        (Some(vector), None) | (None, Some(vector)) => vector,
        (None, None) => anyhow::bail!("expected query text or an image"),
    };

    let magnitude = query.iter().map(|value| value * value).sum::<f32>().sqrt();
    ensure!(
        magnitude.is_finite() && magnitude > 0.0,
        "query has zero magnitude"
    );
    for value in &mut query {
        *value /= magnitude;
    }
    if let Some(negative) = negative {
        ensure!(
            negative.len() == query.len(),
            "negative query dimensions do not match"
        );
        for (value, negative) in query.iter_mut().zip(negative) {
            *value -= 0.5 * negative;
        }
    }
    Ok(query)
}

fn collect_hits_excluding(
    indexes: &[store::IndexLocation],
    query: &SearchQuery<'_>,
    excluded_image: Option<&Path>,
    reporter: &mut impl Reporter,
) -> anyhow::Result<Vec<SearchHit>> {
    let mut hits = Vec::new();
    for location in indexes {
        let mut excluded: Vec<_> = indexes
            .iter()
            .filter_map(|other| other.root.strip_prefix(&location.root).ok())
            .filter(|path| !path.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        if let Some(path) = excluded_image.and_then(|path| path.strip_prefix(&location.root).ok()) {
            excluded.push(path.to_path_buf());
        }
        let database = Store::open(&location.file, query.identity)
            .with_context(|| format!("opening index {}", location.file.display()))?;
        let matches =
            database.search_scoped(query.embedding, query.limit, Path::new(""), &excluded)?;
        for hit in matches {
            let path = location.root.join(&hit.path);
            hits.push(build_hit(&path, &hit, reporter));
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.path.cmp(&b.path))
    });
    hits.truncate(query.limit);
    Ok(hits)
}

fn build_hit(
    path: &Path,
    hit: &store::database::SearchHit,
    reporter: &mut impl Reporter,
) -> SearchHit {
    if let Err(error) = check_result_file(path) {
        reporter.record(path, &error);
    }
    #[rustfmt::skip]
    let result = SearchHit {
        path:     path.to_string_lossy().into_owned(),
        score:    hit.score,
        location: hit.location,
    };
    result
}

fn check_result_file(path: &Path) -> anyhow::Result<()> {
    let metadata = fs::metadata(path).context("checking result file")?;
    ensure!(metadata.is_file(), "result is not a regular file");
    File::open(path).context("opening result file")?;
    Ok(())
}

fn read_checked(path: &Path, hash: &ContentHash) -> anyhow::Result<Vec<u8>> {
    let bytes = fs::read(path).context("reading file")?;
    ensure!(
        blake3::hash(&bytes).as_bytes() == hash,
        "file changed since scanning"
    );
    Ok(bytes)
}

#[cfg(test)]
#[path = "../../tests/engine/mod.rs"]
mod tests;
