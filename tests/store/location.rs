// SPDX-License-Identifier: AGPL-3.0-only

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> anyhow::Result<Self> {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("bise-store-test-{}-{id}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn creates_and_resolves_exact_index() -> anyhow::Result<()> {
    let test_dir = TestDir::new()?;
    let outer = create(Some(&test_dir.0))?;
    let inner_root = test_dir.0.join("nested");
    let inner = create(Some(&inner_root))?;
    let child = inner_root.join("child");
    fs::create_dir_all(&child)?;

    let found = resolve(Some(&inner_root))?.ok_or_else(|| anyhow::anyhow!("index not found"))?;
    assert_eq!(found.root, inner.root);
    assert_eq!(found.file, inner.file);
    assert!(outer.file.parent().is_some_and(Path::is_dir));
    assert!(resolve(Some(&child))?.is_none());
    assert!(!inner_root.join(INDEX_DIR).join("index.redb.lock").exists());
    Ok(())
}

#[test]
fn reports_missing_index() -> anyhow::Result<()> {
    let test_dir = TestDir::new()?;
    let missing = test_dir.0.join("missing");
    assert!(resolve(Some(&missing))?.is_none());
    Ok(())
}

#[test]
fn finds_exact_and_nested_indexes_without_touching_them() -> anyhow::Result<()> {
    let dir = TestDir::new()?;
    let outer = create(Some(&dir.0))?;
    let nested = create(Some(&dir.0.join("photos")))?;
    let unrelated = dir.0.join("other");
    fs::create_dir_all(&unrelated)?;
    let indexes = discover_indexes(&dir.0)?;
    assert_eq!(indexes.len(), 2);
    assert!(indexes.iter().any(|index| index.root == outer.root));
    assert!(indexes.iter().any(|index| index.root == nested.root));
    let inside = discover_indexes(&unrelated)?;
    assert!(inside.is_empty());
    Ok(())
}
