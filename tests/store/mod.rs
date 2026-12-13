// SPDX-License-Identifier: AGPL-3.0-only

use std::path::PathBuf;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

use super::*;

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> anyhow::Result<Self> {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("bise-database-test-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Store {
    fn search(&self, input: &[f32], limit: usize) -> anyhow::Result<Vec<SearchHit>> {
        self.search_scoped(input, limit, Path::new(""), &[])
    }

    fn get_file(&self, hash: &ContentHash) -> anyhow::Result<Option<(FileRecord, Vec<Segment>)>> {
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
}

fn identity() -> Identity {
    Identity {
        model: "weights fingerprint".into(),
        preprocessing: "processor fingerprint".into(),
        dimensions: 1024,
    }
}

fn path_record(hash: u8) -> PathRecord {
    PathRecord {
        hash: [hash; 32],
        size: 12,
        modified_ns: 34,
    }
}

fn file_record() -> FileRecord {
    FileRecord {
        media_type: "image".into(),
    }
}

fn segment(value: u8) -> Segment {
    Segment {
        location: PieceLocation::Video {
            start_ms: 0,
            end_ms: 1,
        },
        code: [value; CODE_BYTES],
    }
}

#[test]
fn cluster_reads_one_index_and_ranks_groups_by_cohesion() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let location = crate::store::create(Some(&dir.0))?;
    let store = Store::create(&location.file, &identity())?;
    for (hashes, code) in [(1..7, 0x44), (7..14, 0xBB), (14..15, 0x0F)] {
        for hash in hashes {
            let path = PathBuf::from(format!("image-{hash}.jpg"));
            let mut packed = [code; CODE_BYTES];
            if hash == 13 {
                packed[..CODE_BYTES / 4].fill(0x99);
            }
            let image = Segment {
                location: PieceLocation::Image,
                code: packed,
            };
            store.put(&path, &path_record(hash), &file_record(), &[image])?;
        }
    }
    for path in ["copy-a.jpg", "copy-b.jpg"] {
        store.attach_path(Path::new(path), &path_record(1))?;
    }
    drop(store);

    let before = std::fs::read(&location.file)?;
    let result = crate::store::group_images(&dir.0, crate::cluster::Options::default())?;
    let large: Vec<_> = [10, 11, 12, 13, 7, 8, 9]
        .map(|hash| PathBuf::from(format!("image-{hash}.jpg")))
        .into();
    let small: Vec<_> = ["copy-a.jpg", "copy-b.jpg"]
        .into_iter()
        .map(PathBuf::from)
        .chain((1..7).map(|hash| PathBuf::from(format!("image-{hash}.jpg"))))
        .collect();
    assert_eq!(result.groups.len(), 2);
    let first = &result.groups[0];
    let second = &result.groups[1];
    assert!(first.cohesion > second.cohesion);
    assert_eq!(first.paths, small);
    assert_eq!(first.unique_images, 6);
    assert_eq!(first.representative, Path::new("copy-a.jpg"));
    assert_eq!(second.paths, large);
    assert_eq!(second.unique_images, 7);
    assert_eq!(result.unassigned, vec![PathBuf::from("image-14.jpg")]);
    assert_eq!(std::fs::read(&location.file)?, before);
    Ok(())
}

#[test]
fn cluster_requires_an_index_at_the_requested_root() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let nested = dir.0.join("nested");
    let location = crate::store::create(Some(&nested))?;
    let store = Store::create(&location.file, &identity())?;
    drop(store);

    let result = crate::store::group_images(&dir.0, crate::cluster::Options::default());
    assert_eq!(
        result.err().map(|error| error.to_string()),
        Some("no index found; run `bise index` first".into())
    );

    let empty = crate::store::group_images(&nested, crate::cluster::Options::default())?;
    assert!(empty.groups.is_empty());
    assert!(empty.unassigned.is_empty());
    Ok(())
}

#[test]
fn persists_and_shares_content_until_last_path_is_removed() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let database = dir.0.join("index.redb");
    let first = Path::new("first.jpg");
    let second = Path::new("second.jpg");
    let record = path_record(1);
    let store = Store::create(&database, &identity())?;
    let input = [1.0; 1024];
    let code = store.quantizer().encode(&input)?;
    store.put(first, &record, &file_record(), &[segment(3)])?;
    store.put(second, &record, &file_record(), &[segment(3)])?;
    drop(store);

    let store = Store::open(&database, &identity())?;
    assert_eq!(store.quantizer().encode(&input)?, code);
    assert_eq!(store.get_path(first)?, Some(record.clone()));
    assert_eq!(
        store.get_file(&record.hash)?,
        Some((file_record(), vec![segment(3)]))
    );
    assert!(store.remove_path(first)?);
    assert!(store.get_file(&record.hash)?.is_some());
    assert!(store.remove_path(second)?);
    assert!(store.get_file(&record.hash)?.is_none());
    assert!(!store.remove_path(second)?);
    Ok(())
}

#[test]
fn replaces_records_and_rejects_bad_input_without_changes() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let store = Store::create(&dir.0.join("index.redb"), &identity())?;
    let path = Path::new("nested/image.jpg");
    let old = path_record(1);
    let new = path_record(2);
    store.put(path, &old, &file_record(), &[segment(4)])?;
    assert!(store.put(path, &new, &file_record(), &[]).is_err());
    assert!(
        store
            .put(Path::new("../bad"), &new, &file_record(), &[segment(5)])
            .is_err()
    );
    assert_eq!(store.get_path(path)?, Some(old.clone()));
    store.put(path, &new, &file_record(), &[segment(5), segment(6)])?;
    assert!(store.get_file(&old.hash)?.is_none());
    assert_eq!(
        store.get_file(&new.hash)?,
        Some((file_record(), vec![segment(5), segment(6)]))
    );
    Ok(())
}

#[test]
fn rejects_mismatched_identity_and_conflicting_open() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let database = dir.0.join("index.redb");
    let store = Store::create(&database, &identity())?;
    assert!(Store::open(&database, &identity()).is_err());
    drop(store);
    let mut different = identity();
    different.model = "other".into();
    assert!(Store::open(&database, &different).is_err());
    assert!(Store::open(&dir.0.join("missing.redb"), &identity()).is_err());
    Ok(())
}

#[test]
fn rejects_malformed_embedding() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let store = Store::create(&dir.0.join("index.redb"), &identity())?;
    let record = path_record(1);
    store.put(
        Path::new("image.jpg"),
        &record,
        &file_record(),
        &[segment(1)],
    )?;
    let transaction = store.database.begin_write()?;
    {
        let mut table = transaction.open_table(EMBEDDINGS)?;
        let key = segment_key(&record.hash, 0);
        table.insert(key.as_slice(), &[1u8][..])?;
    }
    transaction.commit()?;
    assert!(store.get_file(&record.hash).is_err());
    assert!(store.search(&[1.0; 1024], 1).is_err());
    Ok(())
}

#[test]
fn searches_codes_and_returns_shared_paths_and_best_segment() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let store = Store::create(&dir.0.join("index.redb"), &identity())?;
    let quantizer = store.quantizer();
    let query = [1.0; 1024];
    let opposite = [-1.0; 1024];
    let matching = Segment {
        location: PieceLocation::Video {
            start_ms: 10,
            end_ms: 20,
        },
        code: quantizer.encode(&query)?,
    };
    let other = Segment {
        location: PieceLocation::Video {
            start_ms: 0,
            end_ms: 10,
        },
        code: quantizer.encode(&opposite)?,
    };
    let first = path_record(1);
    let second = path_record(2);
    store.put(
        Path::new("one.jpg"),
        &first,
        &file_record(),
        &[other.clone(), matching.clone()],
    )?;
    store.put(
        Path::new("nested/two.jpg"),
        &first,
        &file_record(),
        &[other.clone(), matching],
    )?;
    store.put(Path::new("other.jpg"), &second, &file_record(), &[other])?;
    let hits = store.search(&query, 10)?;
    assert_eq!(hits.len(), 3);
    assert!(hits[0].score > hits[2].score);
    assert_eq!(hits[0].score, hits[1].score);
    assert_eq!(
        hits[0].location,
        PieceLocation::Video {
            start_ms: 10,
            end_ms: 20
        }
    );
    assert!(hits[..2].iter().any(|hit| hit.path == Path::new("one.jpg")));
    assert!(
        hits[..2]
            .iter()
            .any(|hit| hit.path == Path::new("nested/two.jpg"))
    );
    assert_eq!(store.search(&query, 1)?.len(), 1);
    assert!(store.search(&query, 0)?.is_empty());
    assert!(store.search(&[0.0; 1024], 1).is_err());
    Ok(())
}

#[test]
fn finds_duplicates_renames_and_changes() -> anyhow::Result<()> {
    use crate::cli::IndexFlags;
    use crate::indexer::{self, Action};

    let dir = TestDir::new()?;
    let root = &dir.0;
    std::fs::create_dir_all(root.join("nested"))?;
    std::fs::create_dir_all(root.join(".bise"))?;
    std::fs::write(root.join("first.jpg"), b"\x89PNG\r\n\x1A\nsame image")?;
    std::fs::write(root.join("nested/copy"), b"\x89PNG\r\n\x1A\nsame image")?;
    std::fs::write(root.join(".bise/ignored.jpg"), b"hidden")?;
    std::fs::write(root.join("notes.pdf"), [0xFF])?;
    let store = Store::create(&root.join(".bise/index.redb"), &identity())?;
    let scan = |flags| {
        indexer::scan(root, &store, flags, |path, error| {
            panic!("{}: {error:#}", path.display())
        })
    };
    let candidates = scan(IndexFlags::default())?;
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].action, Action::Embed);
    assert_eq!(candidates[1].action, Action::Duplicate);
    let first = &candidates[0];
    store.put(&first.path, &first.record, &file_record(), &[segment(7)])?;
    let candidates = scan(IndexFlags::default())?;
    assert_eq!(candidates[0].action, Action::Unchanged);
    assert_eq!(candidates[1].action, Action::Reuse);
    let mut force = IndexFlags::default();
    force.insert(IndexFlags::FORCE);
    let forced = scan(force)?;
    assert_eq!(forced[0].action, Action::Embed);
    assert_eq!(forced[1].action, Action::Duplicate);
    store.attach_path(&candidates[1].path, &candidates[1].record)?;
    assert_eq!(
        store.get_file(&candidates[0].record.hash)?.map(|(_, v)| v),
        Some(vec![segment(7)])
    );
    std::fs::rename(root.join("first.jpg"), root.join("renamed.jpg"))?;
    let candidates = scan(IndexFlags::default())?;
    let renamed = candidates
        .iter()
        .find(|item| item.path == Path::new("renamed.jpg"))
        .context("renamed file missing")?;
    assert_eq!(renamed.action, Action::Reuse);
    std::fs::write(root.join("renamed.jpg"), b"\x89PNG\r\n\x1A\nchanged bytes")?;
    let candidates = scan(IndexFlags::default())?;
    let changed = candidates
        .iter()
        .find(|item| item.path == Path::new("renamed.jpg"))
        .context("changed file missing")?;
    assert_eq!(changed.action, Action::Embed);
    assert!(
        store
            .attach_path(Path::new("bad.jpg"), &path_record(99))
            .is_err()
    );
    Ok(())
}

#[test]
fn paths_are_portable_utf8_and_reject_invalid_entries() -> anyhow::Result<()> {
    let path = Path::new("photos").join("café.jpg");
    assert_eq!(path_key(&path)?, "photos/café.jpg".as_bytes());
    assert_eq!(decode_path("photos/café.jpg".as_bytes())?, path);
    assert!(decode_path(b"photos/../secret").is_err());
    assert!(decode_path(b"photos//image.jpg").is_err());
    assert!(decode_path(b"photos\\image.jpg").is_err());
    Ok(())
}

#[test]
fn scoped_search_excludes_child_indexes_before_limiting() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let store = Store::create(&dir.0.join("index.redb"), &identity())?;
    let query = [1.0; 1024];
    let code = store.quantizer().encode(&query)?;
    let entry = Segment {
        location: PieceLocation::Image,
        code,
    };
    store.put(
        Path::new("photos/child.jpg"),
        &path_record(1),
        &file_record(),
        &[entry.clone()],
    )?;
    store.put(
        Path::new("other/parent.jpg"),
        &path_record(2),
        &file_record(),
        &[entry],
    )?;
    let hits = store.search_scoped(&query, 1, Path::new(""), &[PathBuf::from("photos")])?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, Path::new("other/parent.jpg"));
    let hits = store.search_scoped(&query, 5, Path::new("photos"), &[])?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, Path::new("photos/child.jpg"));
    Ok(())
}

#[test]
fn index_can_be_moved_with_its_folder() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let original = dir.0.join("original");
    let moved = dir.0.join("moved");
    std::fs::create_dir_all(&original)?;
    let store = Store::create(&original.join("index.redb"), &identity())?;
    let record = path_record(1);
    store.put_image(Path::new("photos/café.jpg"), &record, &[1.0; 1024])?;
    drop(store);
    std::fs::rename(&original, &moved)?;
    let store = Store::open(&moved.join("index.redb"), &identity())?;
    assert_eq!(store.get_path(Path::new("photos/café.jpg"))?, Some(record));
    assert_eq!(
        store.search(&[1.0; 1024], 1)?[0].path,
        Path::new("photos/café.jpg")
    );
    Ok(())
}

#[test]
fn rejects_old_index_format() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let path = dir.0.join("index.redb");
    let store = Store::create(&path, &identity())?;
    let transaction = store.database.begin_write()?;
    {
        let mut meta = transaction.open_table(META)?;
        meta.insert("format", b"1".as_slice())?;
    }
    transaction.commit()?;
    drop(store);

    let error = Store::open(&path, &identity())
        .err()
        .context("old format was accepted")?;
    assert!(error.to_string().contains("re-index"));
    Ok(())
}
