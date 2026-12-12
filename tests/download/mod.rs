// SPDX-License-Identifier: AGPL-3.0-only

use std::path::PathBuf;

use super::{find_file, verify_file};

#[test]
fn finds_files_in_priority_order_and_reports_missing() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("bise-download-test-{}", std::process::id()));
    let first = root.join("first");
    let second = root.join("second");
    std::fs::create_dir_all(&first)?;
    std::fs::create_dir_all(&second)?;
    let directories = vec![first.clone(), second.clone()];
    std::fs::write(second.join("text.bpk"), b"second")?;
    assert_eq!(
        find_file(&directories, "text.bpk")?,
        second.join("text.bpk")
    );
    std::fs::write(first.join("text.bpk"), b"first")?;
    assert_eq!(find_file(&directories, "text.bpk")?, first.join("text.bpk"));
    let error = find_file(&directories, "missing.bpk").unwrap_err();
    assert!(error.to_string().contains("bise download"));
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn verifies_sha256_and_rejects_bad_data() -> anyhow::Result<()> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("bise-checksum-test-{}", std::process::id()));
    std::fs::write(&path, b"abc")?;
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    verify_file(&path, expected)?;
    std::fs::write(&path, b"abcd")?;
    assert!(verify_file(&path, expected).is_err());
    std::fs::remove_file(path)?;
    Ok(())
}
