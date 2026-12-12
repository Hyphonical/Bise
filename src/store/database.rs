// SPDX-License-Identifier: AGPL-3.0-only
//! Transactional content-addressed index storage.

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::hash::Hasher;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;

use anyhow::Context;
use anyhow::ensure;
use redb::Database;
use redb::ReadOnlyDatabase;
use redb::ReadableDatabase;
use redb::ReadableTable;
use redb::TableDefinition;
use serde::Deserialize;
use serde::Serialize;

use super::quant::CODE_BYTES;
use super::quant::Code;
use super::quant::Quantizer;
use super::quant::Query;

// ── Constants ────────────────────────────────────────────────────────────────
const META: TableDefinition<&str, &[u8]> = TableDefinition::new("meta");
const PATHS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("paths");
const FILES: TableDefinition<&[u8], &[u8]> = TableDefinition::new("files");
const EMBEDDINGS: TableDefinition<&[u8], &[u8]> = TableDefinition::new("embeddings");
const FORMAT_VERSION: &[u8] = b"2";
const LOCATION_BYTES: usize = 17;
const HASH_BYTES: usize = 32;
const SEGMENT_KEY_BYTES: usize = HASH_BYTES + size_of::<u32>();
const EMBEDDING_BYTES: usize = LOCATION_BYTES + CODE_BYTES;

// ── Types ────────────────────────────────────────────────────────────────────
pub(crate) type ContentHash = [u8; HASH_BYTES];

#[rustfmt::skip]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Identity {
    pub model:         String,
    pub preprocessing: String,
    pub dimensions:    u32,
}

#[rustfmt::skip]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PathRecord {
    pub hash:        ContentHash,
    pub size:        u64,
    pub modified_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct FileRecord {
    pub media_type: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum PieceLocation {
    Image,
    Video { start_ms: u64, end_ms: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Segment {
    pub location: PieceLocation,
    pub code: Code,
}

#[rustfmt::skip]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SearchHit {
    pub path:     PathBuf,
    pub score:    f32,
    pub location: PieceLocation,
}

pub(super) struct IndexedImage {
    pub code: Code,
    pub paths: Vec<PathBuf>,
}

pub(crate) struct Store {
    database: Database,
    seed: u64,
}

#[derive(Clone, Copy)]
struct SegmentMatch {
    similarity: f32,
    location: PieceLocation,
}

type SegmentMatches = BTreeMap<ContentHash, SegmentMatch>;

// ── Impls ────────────────────────────────────────────────────────────────────
impl Store {
    pub(crate) fn create(path: &Path, identity: &Identity) -> anyhow::Result<Self> {
        ensure!(
            identity.dimensions == 1024,
            "expected 1024-dimensional embeddings"
        );
        let database = Database::create(path).context("failed to create index database")?;
        let transaction = database.begin_write()?;
        let seed = {
            let mut meta = transaction.open_table(META)?;
            load_or_initialize_metadata(&mut meta, identity)?
        };
        transaction.open_table(PATHS)?;
        transaction.open_table(FILES)?;
        transaction.open_table(EMBEDDINGS)?;
        transaction.commit()?;
        Ok(Self { database, seed })
    }

    pub(crate) fn open(path: &Path, identity: &Identity) -> anyhow::Result<Self> {
        let database = Database::open(path).context("failed to open index database")?;
        let seed = {
            let transaction = database.begin_read()?;
            let meta = transaction.open_table(META)?;
            validate_format(&meta)?;
            let stored = meta.get("identity")?.context("index identity is missing")?;
            validate_identity(stored.value(), identity)?;
            ensure!(
                identity.dimensions == 1024,
                "expected 1024-dimensional embeddings"
            );
            read_seed(&meta)?
        };
        Ok(Self { database, seed })
    }

    pub(super) fn quantizer(&self) -> Quantizer {
        Quantizer::new(self.seed)
    }

    pub(crate) fn put_image(
        &self,
        path: &Path,
        record: &PathRecord,
        embedding: &[f32],
    ) -> anyhow::Result<()> {
        let code = self.quantizer().encode(embedding)?;
        let file = FileRecord {
            media_type: "image".to_owned(),
        };
        let segment = Segment {
            location: PieceLocation::Image,
            code,
        };
        self.put(path, record, &file, &[segment])
    }

    pub(super) fn put(
        &self,
        path: &Path,
        path_record: &PathRecord,
        file: &FileRecord,
        segments: &[Segment],
    ) -> anyhow::Result<()> {
        let key = path_key(path)?;
        validate_segments(segments)?;
        let path_data = serde_json::to_vec(path_record)?;
        let file_data = serde_json::to_vec(file)?;
        let transaction = self.database.begin_write()?;
        {
            let mut paths = transaction.open_table(PATHS)?;
            let mut files = transaction.open_table(FILES)?;
            let mut embeddings = transaction.open_table(EMBEDDINGS)?;
            let hash = &path_record.hash;
            check_media_type(&files, hash, &file.media_type)?;
            let previous = read_path_record(&paths, &key)?;
            replace_embeddings(&mut embeddings, hash, segments)?;
            files.insert(path_record.hash.as_slice(), file_data.as_slice())?;
            paths.insert(key.as_slice(), path_data.as_slice())?;
            if let Some(previous) = previous
                && previous.hash != path_record.hash
            {
                remove_unreferenced(&paths, &mut files, &mut embeddings, &previous.hash)?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn search(&self, input: &[f32], limit: usize) -> anyhow::Result<Vec<SearchHit>> {
        self.search_scoped(input, limit, Path::new(""), &[])
    }

    pub(crate) fn search_scoped(
        &self,
        input: &[f32],
        limit: usize,
        scope: &Path,
        excluded: &[PathBuf],
    ) -> anyhow::Result<Vec<SearchHit>> {
        let query = self.quantizer().prepare_query(input)?;
        if limit == 0 {
            return Ok(Vec::new());
        }

        let transaction = self.database.begin_read()?;
        let embeddings = transaction.open_table(EMBEDDINGS)?;
        let paths = transaction.open_table(PATHS)?;
        let best = best_segments(&embeddings, &query)?;
        let mut hits = matching_paths(&paths, &best, scope, excluded)?;
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.path.cmp(&b.path))
        });
        hits.truncate(limit);
        Ok(hits)
    }

    pub(crate) fn paths(&self) -> anyhow::Result<Vec<PathBuf>> {
        let transaction = self.database.begin_read()?;
        let paths = transaction.open_table(PATHS)?;
        let mut result = Vec::new();
        for entry in paths.iter()? {
            let (key, _) = entry?;
            result.push(decode_path(key.value())?);
        }
        Ok(result)
    }

    pub(crate) fn get_path(&self, path: &Path) -> anyhow::Result<Option<PathRecord>> {
        let key = path_key(path)?;
        let transaction = self.database.begin_read()?;
        let paths = transaction.open_table(PATHS)?;
        read_path_record(&paths, &key)
    }

    pub(crate) fn contains_file(&self, hash: &ContentHash) -> anyhow::Result<bool> {
        let transaction = self.database.begin_read()?;
        let files = transaction.open_table(FILES)?;
        let found = files.get(hash.as_slice())?.is_some();
        Ok(found)
    }

    pub(crate) fn matches_type(
        &self,
        hash: &ContentHash,
        media_type: &str,
    ) -> anyhow::Result<bool> {
        let transaction = self.database.begin_read()?;
        let files = transaction.open_table(FILES)?;
        check_media_type(&files, hash, media_type)
    }

    pub(crate) fn attach_path(&self, path: &Path, record: &PathRecord) -> anyhow::Result<()> {
        let key = path_key(path)?;
        let value = serde_json::to_vec(record)?;
        let transaction = self.database.begin_write()?;
        {
            let mut paths = transaction.open_table(PATHS)?;
            let mut files = transaction.open_table(FILES)?;
            let mut embeddings = transaction.open_table(EMBEDDINGS)?;
            ensure!(
                files.get(record.hash.as_slice())?.is_some(),
                "file content is not indexed"
            );
            let previous = read_path_record(&paths, &key)?;
            paths.insert(key.as_slice(), value.as_slice())?;
            if let Some(previous) = previous
                && previous.hash != record.hash
            {
                remove_unreferenced(&paths, &mut files, &mut embeddings, &previous.hash)?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn get_file(
        &self,
        hash: &ContentHash,
    ) -> anyhow::Result<Option<(FileRecord, Vec<Segment>)>> {
        let transaction = self.database.begin_read()?;
        let files = transaction.open_table(FILES)?;
        let Some(value) = files.get(hash.as_slice())? else {
            return Ok(None);
        };
        let file = serde_json::from_slice(value.value())?;
        let embeddings = transaction.open_table(EMBEDDINGS)?;
        let mut segments = Vec::new();
        let start = segment_key(hash, 0);
        let end = segment_key(hash, u32::MAX);
        for entry in embeddings.range(start.as_slice()..=end.as_slice())? {
            let (key, value) = entry?;
            ensure!(key.value().len() == SEGMENT_KEY_BYTES, "invalid embedding key");
            let (location, code) = decode_embedding(value.value())?;
            segments.push(Segment { location, code: *code });
        }
        ensure!(!segments.is_empty(), "file has no embeddings");
        Ok(Some((file, segments)))
    }

    pub(crate) fn remove_path(&self, path: &Path) -> anyhow::Result<bool> {
        let key = path_key(path)?;
        let transaction = self.database.begin_write()?;
        let removed;
        {
            let mut paths = transaction.open_table(PATHS)?;
            let mut files = transaction.open_table(FILES)?;
            let mut embeddings = transaction.open_table(EMBEDDINGS)?;
            let previous = paths
                .remove(key.as_slice())?
                .map(|value| serde_json::from_slice::<PathRecord>(value.value()))
                .transpose()?;
            removed = previous.is_some();
            if let Some(previous) = previous {
                remove_unreferenced(&paths, &mut files, &mut embeddings, &previous.hash)?;
            }
        }
        transaction.commit()?;
        Ok(removed)
    }
}

// ── Functions ────────────────────────────────────────────────────────────────
pub(super) fn indexed_images(path: &Path) -> anyhow::Result<Vec<IndexedImage>> {
    let database = ReadOnlyDatabase::open(path)?;
    let transaction = database.begin_read()?;
    let meta = transaction.open_table(META)?;
    validate_format(&meta)?;
    let identity = meta.get("identity")?.context("index identity is missing")?;
    let identity: Identity = serde_json::from_slice(identity.value())?;
    ensure!(
        identity.dimensions == 1024,
        "expected 1024-dimensional embeddings"
    );
    read_seed(&meta)?;

    let mut images = image_segments(&transaction.open_table(EMBEDDINGS)?)?;
    let paths = transaction.open_table(PATHS)?;
    for entry in paths.iter()? {
        let (key, value) = entry?;
        let record: PathRecord = serde_json::from_slice(value.value())?;
        if let Some(image) = images.get_mut(&record.hash) {
            image.paths.push(decode_path(key.value())?);
        }
    }

    let images = images.into_values().filter(|image| !image.paths.is_empty());
    Ok(images.collect())
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn load_or_initialize_metadata(
    meta: &mut redb::Table<&str, &[u8]>,
    identity: &Identity,
) -> anyhow::Result<u64> {
    if let Some(existing) = meta.get("identity")? {
        validate_format(meta)?;
        validate_identity(existing.value(), identity)?;
        return read_seed(meta);
    }

    ensure!(meta.get("seed")?.is_none(), "index metadata is incomplete");
    let mut hasher = RandomState::new().build_hasher();
    hasher.write(b"bise rotation seed");
    let seed = hasher.finish();
    meta.insert("identity", serde_json::to_vec(identity)?.as_slice())?;
    meta.insert("format", FORMAT_VERSION)?;
    meta.insert("seed", seed.to_le_bytes().as_slice())?;

    Ok(seed)
}

fn validate_format(meta: &impl ReadableTable<&'static str, &'static [u8]>) -> anyhow::Result<()> {
    ensure!(
        meta.get("format")?
            .is_some_and(|version| version.value() == FORMAT_VERSION),
        "index format changed; delete the index and re-index"
    );
    Ok(())
}

fn validate_identity(bytes: &[u8], identity: &Identity) -> anyhow::Result<()> {
    let stored: Identity = serde_json::from_slice(bytes)?;
    ensure!(&stored == identity, "index model identity does not match");
    Ok(())
}

fn read_seed(meta: &impl ReadableTable<&'static str, &'static [u8]>) -> anyhow::Result<u64> {
    let seed = meta.get("seed")?.context("index seed is missing")?;
    read_u64(seed.value())
}

fn validate_segments(segments: &[Segment]) -> anyhow::Result<()> {
    ensure!(!segments.is_empty(), "file must have at least one embedding");
    ensure!(u32::try_from(segments.len()).is_ok(), "too many segments");
    for segment in segments {
        encode_location(segment.location)?;
    }
    Ok(())
}

fn check_media_type(
    files: &impl ReadableTable<&'static [u8], &'static [u8]>,
    hash: &ContentHash,
    media_type: &str,
) -> anyhow::Result<bool> {
    let Some(value) = files.get(hash.as_slice())? else {
        return Ok(false);
    };
    let record: FileRecord = serde_json::from_slice(value.value())?;
    ensure!(
        record.media_type == media_type,
        "identical content has conflicting file types"
    );
    Ok(true)
}

fn read_path_record(
    paths: &impl ReadableTable<&'static [u8], &'static [u8]>,
    key: &[u8],
) -> anyhow::Result<Option<PathRecord>> {
    let record = paths
        .get(key)?
        .map(|value| serde_json::from_slice(value.value()))
        .transpose()?;
    Ok(record)
}

fn image_segments(
    embeddings: &impl ReadableTable<&'static [u8], &'static [u8]>,
) -> anyhow::Result<BTreeMap<ContentHash, IndexedImage>> {
    let mut images = BTreeMap::new();
    for entry in embeddings.iter()? {
        let (key, value) = entry?;
        let key = key.value();
        ensure!(key.len() == SEGMENT_KEY_BYTES, "invalid embedding key");
        let (location, code) = decode_embedding(value.value())?;
        if location != PieceLocation::Image {
            continue;
        }

        let hash = key[..HASH_BYTES].try_into()?;
        let image = IndexedImage {
            code: *code,
            paths: Vec::new(),
        };
        ensure!(
            images.insert(hash, image).is_none(),
            "multiple embeddings for an image"
        );
    }
    Ok(images)
}

fn replace_embeddings(
    embeddings: &mut redb::Table<&[u8], &[u8]>,
    hash: &ContentHash,
    segments: &[Segment],
) -> anyhow::Result<()> {
    remove_embeddings(embeddings, hash)?;
    let mut bytes = [0; EMBEDDING_BYTES];
    for (index, segment) in segments.iter().enumerate() {
        let key = segment_key(hash, u32::try_from(index)?);
        bytes[..LOCATION_BYTES].copy_from_slice(&encode_location(segment.location)?);
        bytes[LOCATION_BYTES..].copy_from_slice(&segment.code);
        embeddings.insert(key.as_slice(), bytes.as_slice())?;
    }
    Ok(())
}

fn best_segments(
    embeddings: &impl ReadableTable<&'static [u8], &'static [u8]>,
    query: &Query,
) -> anyhow::Result<SegmentMatches> {
    let mut best = SegmentMatches::new();
    for entry in embeddings.iter()? {
        let (key, value) = entry?;
        let key = key.value();
        ensure!(key.len() == SEGMENT_KEY_BYTES, "invalid embedding key");
        let (location, code) = decode_embedding(value.value())?;
        let hash: ContentHash = key[..HASH_BYTES].try_into()?;
        let similarity = query.score(code);
        ensure!(similarity.is_finite(), "query score is not finite");

        let candidate = SegmentMatch { similarity, location };
        best.entry(hash)
            .and_modify(|previous| {
                if similarity > previous.similarity {
                    *previous = candidate;
                }
            })
            .or_insert(candidate);
    }
    Ok(best)
}

fn matching_paths(
    paths: &impl ReadableTable<&'static [u8], &'static [u8]>,
    best: &SegmentMatches,
    scope: &Path,
    excluded: &[PathBuf],
) -> anyhow::Result<Vec<SearchHit>> {
    let mut hits = Vec::new();
    for entry in paths.iter()? {
        let (key, value) = entry?;
        let path = decode_path(key.value())?;
        if !path.starts_with(scope) || excluded.iter().any(|root| path.starts_with(root)) {
            continue;
        }

        let record: PathRecord = serde_json::from_slice(value.value())?;
        if let Some(segment) = best.get(&record.hash) {
            #[rustfmt::skip]
            let hit = SearchHit {
                path,
                score:    segment.similarity,
                location: segment.location,
            };
            hits.push(hit);
        }
    }
    Ok(hits)
}

fn decode_embedding(bytes: &[u8]) -> anyhow::Result<(PieceLocation, &Code)> {
    ensure!(bytes.len() == EMBEDDING_BYTES, "invalid embedding length");
    let (location, code) = bytes.split_at(LOCATION_BYTES);
    Ok((decode_location(location)?, code.try_into()?))
}

fn encode_location(location: PieceLocation) -> anyhow::Result<[u8; LOCATION_BYTES]> {
    let (kind, start, end) = match location {
        PieceLocation::Image => (0, 0, 0),
        PieceLocation::Video { start_ms, end_ms } => (2, start_ms, end_ms),
    };
    ensure!(start <= end, "invalid piece location");
    let mut bytes = [0; LOCATION_BYTES];
    bytes[0] = kind;
    bytes[1..9].copy_from_slice(&start.to_le_bytes());
    bytes[9..17].copy_from_slice(&end.to_le_bytes());
    Ok(bytes)
}

fn decode_location(bytes: &[u8]) -> anyhow::Result<PieceLocation> {
    ensure!(bytes.len() == LOCATION_BYTES, "invalid piece location");
    let start = read_u64(&bytes[1..9])?;
    let end = read_u64(&bytes[9..17])?;
    ensure!(start <= end, "invalid piece location");
    match bytes[0] {
        0 if start == 0 && end == 0 => Ok(PieceLocation::Image),
        2 => Ok(PieceLocation::Video {
            start_ms: start,
            end_ms: end,
        }),
        _ => anyhow::bail!("invalid piece location"),
    }
}

fn read_u64(bytes: &[u8]) -> anyhow::Result<u64> {
    let bytes = bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("invalid integer in index"))?;
    Ok(u64::from_le_bytes(bytes))
}

fn segment_key(hash: &ContentHash, index: u32) -> [u8; SEGMENT_KEY_BYTES] {
    let mut key = [0; SEGMENT_KEY_BYTES];
    key[..HASH_BYTES].copy_from_slice(hash);
    key[HASH_BYTES..].copy_from_slice(&index.to_be_bytes());
    key
}

fn remove_embeddings(
    table: &mut redb::Table<&[u8], &[u8]>,
    hash: &ContentHash,
) -> anyhow::Result<()> {
    let start = segment_key(hash, 0);
    let end = segment_key(hash, u32::MAX);
    let keys: Vec<Vec<u8>> = table
        .range(start.as_slice()..=end.as_slice())?
        .map(|entry| entry.map(|(key, _)| key.value().to_vec()))
        .collect::<Result<_, _>>()?;
    for key in keys {
        table.remove(key.as_slice())?;
    }
    Ok(())
}

fn remove_unreferenced(
    paths: &redb::Table<&[u8], &[u8]>,
    files: &mut redb::Table<&[u8], &[u8]>,
    embeddings: &mut redb::Table<&[u8], &[u8]>,
    hash: &ContentHash,
) -> anyhow::Result<()> {
    for entry in paths.iter()? {
        let (_, value) = entry?;
        let record: PathRecord = serde_json::from_slice(value.value())?;
        if &record.hash == hash {
            return Ok(());
        }
    }
    files.remove(hash.as_slice())?;
    remove_embeddings(embeddings, hash)
}

fn path_key(path: &Path) -> anyhow::Result<Vec<u8>> {
    let mut parts = Vec::new();
    for component in path.components() {
        let Component::Normal(name) = component else {
            anyhow::bail!("path must be relative and contain no parent traversal");
        };
        let name = name.to_str().context("path is not valid UTF-8")?;
        ensure!(
            !name.contains(['\\', ':']),
            "path contains non-portable characters"
        );
        parts.push(name);
    }
    ensure!(!parts.is_empty(), "path is empty");
    Ok(parts.join("/").into_bytes())
}

fn decode_path(bytes: &[u8]) -> anyhow::Result<PathBuf> {
    let text = std::str::from_utf8(bytes).context("invalid UTF-8 path in index")?;
    let mut path = PathBuf::new();
    for part in text.split('/') {
        ensure!(!part.is_empty(), "invalid path in index");
        path.push(part);
    }
    ensure!(path_key(&path)? == bytes, "invalid path in index");
    Ok(path)
}

#[cfg(test)]
#[path = "../../tests/store/mod.rs"]
mod tests;
