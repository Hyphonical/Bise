// SPDX-License-Identifier: AGPL-3.0-only

use std::fs;

use super::*;
use crate::cli::ColorChoice;
use crate::cli::Term;
use crate::indexer::scan;
use crate::store::database::PathRecord;

#[test]
fn model_identity_rejects_indexes_with_old_hashes() -> anyhow::Result<()> {
    let root = test_root("model-identity")?;
    let path = root.join("index.redb");
    let identity = model_identity();
    let mut old_identity = identity.clone();
    old_identity.model = "a".repeat(64);
    let store = Store::create(&path, &old_identity)?;
    drop(store);

    assert!(Store::open(&path, &identity).is_err());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn combines_text_image_and_negative_queries() -> anyhow::Result<()> {
    let mixed = combine_query(Some(vec![1.0, 0.0]), Some(vec![0.0, 1.0]), None, 0.5)?;
    assert!((mixed[0] - 0.5_f32.sqrt()).abs() < 1e-6);
    assert!((mixed[1] - 0.5_f32.sqrt()).abs() < 1e-6);
    let image_only = combine_query(None, Some(vec![0.0, 1.0]), Some(vec![1.0, 0.0]), 0.5)?;
    assert_eq!(image_only, vec![-0.5, 1.0]);
    let text_only = combine_query(Some(vec![1.0, 0.0]), None, None, 0.5)?;
    assert_eq!(text_only, vec![1.0, 0.0]);
    Ok(())
}

#[test]
fn rejects_invalid_combined_queries() {
    assert!(combine_query(None, None, None, 0.5).is_err());
    assert!(combine_query(Some(vec![0.0]), None, None, 0.5).is_err());
    assert!(combine_query(Some(vec![1.0]), Some(vec![1.0, 0.0]), None, 0.5).is_err());
    assert!(combine_query(Some(vec![1.0]), None, Some(vec![1.0, 0.0]), 0.5).is_err());
}

#[test]
fn missing_entries_can_be_pruned_without_deleting_shared_embeddings() -> anyhow::Result<()> {
    let root = test_root("prune")?;
    let identity = test_identity();
    let store = Store::create(&root.join("index.redb"), &identity)?;
    let record = PathRecord {
        hash: [7; 32],
        size: 1,
        modified_ns: 1,
    };
    std::fs::write(root.join("present.jpg"), b"x")?;
    std::fs::create_dir_all(root.join("child/.bise"))?;
    store.put_image(Path::new("present.jpg"), &record, &[1.0; 1024])?;
    store.put_image(Path::new("missing.jpg"), &record, &[1.0; 1024])?;
    store.put_image(Path::new("child/missing.jpg"), &record, &[1.0; 1024])?;
    let gone = PathRecord {
        hash: [8; 32],
        ..record.clone()
    };
    store.put_image(Path::new("gone.jpg"), &gone, &[1.0; 1024])?;
    let flags = IndexFlags::FORCE.with(IndexFlags::PRUNE);

    let mut log = Vec::new();
    let term = Term::stderr(ColorChoice::Never);
    let mut warnings = FileWarnings::new(&term, &mut log);
    prune_missing(&store, &root, flags, &mut warnings)?;
    assert_eq!(warnings.count, 0);
    assert_eq!(
        store.paths()?,
        [
            PathBuf::from("child/missing.jpg"),
            PathBuf::from("present.jpg")
        ]
    );
    assert!(!store.contains_file(&gone.hash)?);
    assert!(store.contains_file(&record.hash)?);
    assert!(root.join("present.jpg").is_file());
    drop(store);
    std::fs::remove_dir_all(&root)?;
    Ok(())
}

#[test]
fn rejects_changed_image_bytes() -> anyhow::Result<()> {
    let root = test_root("changed-image")?;
    let path = root.join("image.png");
    let bytes = b"\x89PNG\r\n\x1A\n";
    fs::write(&path, bytes)?;
    let hash = *blake3::hash(bytes).as_bytes();
    assert_eq!(read_checked(&path, &hash)?, bytes);

    fs::write(&path, [0xff])?;
    assert!(read_checked(&path, &hash).is_err());

    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn logs_broken_image_and_continues_indexing() -> anyhow::Result<()> {
    let root = test_root("file-diagnostics")?;
    let location = store::create(Some(&root))?;
    let database = Store::create(&location.file, &test_identity())?;
    let cached = b"\x89PNG\r\n\x1A\n\0";
    let record = PathRecord {
        hash: *blake3::hash(cached).as_bytes(),
        size: u64::try_from(cached.len())?,
        modified_ns: 0,
    };
    database.put_image(Path::new("cached"), &record, &[1.0; 1024])?;
    fs::write(root.join("a-broken"), b"\x89PNG\r\n\x1A\n")?;
    fs::write(root.join("b-unsupported"), b"plain data")?;
    fs::write(root.join("c-not-an-image.jpg"), b"plain data")?;
    fs::write(root.join("d-extensionless"), cached)?;
    fs::write(root.join("e-video"), b"RIFF\x04\0\0\0AVI ")?;

    let mut log = Vec::new();
    let term = Term::stderr(ColorChoice::Never);
    let mut warnings = FileWarnings::new(&term, &mut log);
    let candidates = scan(&root, &database, IndexFlags::default(), |path, error| {
        warnings.record(path, error);
    })?;
    let files = download::ModelFiles {
        text: root.join("unused-text-model"),
        vision: root.join("a-broken"),
        tokenizer: root.join("unused-tokenizer"),
    };
    let device = Device::flex();
    let encoders = Encoders {
        files: &files,
        device: &device,
        image: None,
        text: None,
    };
    let mut run = IndexRun {
        database: &database,
        root: &root,
        encoders,
        refreshed: BTreeSet::new(),
        video: None,
    };
    run.process(candidates, &|_| {}, &mut warnings);
    warnings.summary();
    assert_eq!(warnings.count, 2);
    let log = String::from_utf8(log)?;
    assert!(log.contains("a-broken: decoding image"), "{log}");
    assert!(
        log.contains("e-video: video indexing is unavailable"),
        "{log}"
    );
    assert!(
        log.lines().any(|line| line.ends_with("failed    2")),
        "{log}"
    );
    assert!(!log.contains("b-unsupported"), "{log}");
    assert!(
        database
            .get_path(Path::new("c-not-an-image.jpg"))?
            .is_none()
    );
    assert!(database.get_path(Path::new("d-extensionless"))?.is_some());
    drop(database);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn search_logs_unreadable_results_and_still_returns_matches() -> anyhow::Result<()> {
    let root = test_root("search-diagnostics")?;
    let location = store::create(Some(&root))?;
    let identity = test_identity();
    let database = Store::create(&location.file, &identity)?;
    let embedding = [1.0; 1024];
    let record = PathRecord {
        hash: [5; 32],
        size: 2,
        modified_ns: 0,
    };
    database.put_image(Path::new("missing-image"), &record, &embedding)?;
    database.put_image(Path::new("replaced-image"), &record, &embedding)?;
    drop(database);
    fs::create_dir(root.join("replaced-image"))?;

    let mut log = Vec::new();
    let term = Term::stderr(ColorChoice::Never);
    let mut warnings = FileWarnings::new(&term, &mut log);
    let query = SearchQuery {
        identity: &identity,
        embedding: &embedding,
        limit: 2,
    };
    let hits = collect_hits_excluding(&[location], &query, None, &mut warnings)?;

    assert_eq!(hits.len(), 2);
    assert_eq!(warnings.count, 2);
    let log = String::from_utf8(log)?;
    assert!(log.contains("missing-image"), "{log}");
    assert!(
        log.contains("replaced-image: result is not a regular file"),
        "{log}"
    );
    fs::remove_dir_all(root)?;
    Ok(())
}

#[cfg(windows)]
#[test]
fn logs_locked_file_and_keeps_scanning() -> anyhow::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;

    let root = test_root("locked-file")?;
    let location = store::create(Some(&root))?;
    let database = Store::create(&location.file, &test_identity())?;
    let locked_path = root.join("a-locked");
    fs::write(&locked_path, "locked")?;
    fs::write(root.join("b-readable"), b"\x89PNG\r\n\x1A\n")?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&locked_path)?;

    let mut failures = Vec::new();
    let candidates = scan(&root, &database, IndexFlags::default(), |path, error| {
        failures.push((path.to_path_buf(), error.to_string()));
    })?;
    assert_eq!(failures, [(locked_path, "opening file".into())]);
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].path, Path::new("b-readable"));
    drop(lock);
    drop(database);
    fs::remove_dir_all(root)?;
    Ok(())
}

fn test_root(name: &str) -> anyhow::Result<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("bise-{name}-{}", std::process::id()));
    fs::create_dir_all(&root)?;
    Ok(root)
}

fn test_identity() -> Identity {
    Identity {
        model: "test".into(),
        preprocessing: "test".into(),
        dimensions: 1024,
    }
}
