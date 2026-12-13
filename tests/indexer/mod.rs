// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

#[test]
fn recognizes_common_image_signatures() {
    #[rustfmt::skip]
    let cases: &[(&[u8], ImageFormat)] = &[
        (b"\xFF\xD8\xFF",                     ImageFormat::Jpeg),
        (b"\x89PNG\r\n\x1A\n",                ImageFormat::Png),
        (b"GIF89a",                           ImageFormat::Gif),
        (b"II\x2A\0",                         ImageFormat::Tiff),
        (b"BM\x20\0\0\0\0\0\0\0\x0E\0\0\0", ImageFormat::Bmp),
        (b"RIFF\x04\0\0\0WEBP",               ImageFormat::WebP),
    ];
    for (header, expected) in cases {
        assert_eq!(sniff_image(header), Some(*expected), "{header:?}");
    }
}

#[test]
fn checks_video_container_fields() {
    #[rustfmt::skip]
    let cases: &[(&[u8], bool)] = &[
        (b"RIFF\x04\0\0\0AVI ",                   true),
        (b"RIFF\x04\0\0\0WAVE",                  false),
        (b"\0\0\0\x10ftypisom\0\0\0\0",           true),
        (b"\0\0\0\x10ftypavif\0\0\0\0",          false),
        (b"\x1A\x45\xDF\xA3\x87\x42\x82\x84webm",  true),
        (b"\x1A\x45\xDF\xA3\x86\x42\x82\x84webm", false),
    ];
    for (header, expected) in cases {
        assert_eq!(
            video::content_type(header).is_some(),
            *expected,
            "{header:?}"
        );
    }
}

#[test]
fn missing_paths_are_errors() {
    let missing = Path::new("target/bise-no-such-directory-for-discovery");
    assert!(discover(missing, &mut |_, _| {}).is_err());
}

#[test]
fn skips_child_indexes_but_walks_other_subdirectories() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("bise-nested-scan-{}", std::process::id()));
    fs::create_dir_all(root.join("photos/.bise"))?;
    fs::create_dir_all(root.join("other"))?;
    fs::write(root.join("photos/hidden.jpg"), b"child")?;
    fs::write(root.join("other/visible.jpg"), b"parent")?;
    let found = discover(&root, &mut |_, _| {})?;
    assert_eq!(found, vec![root.join("other/visible.jpg")]);
    assert!(root.join("photos/hidden.jpg").is_file());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn respects_nested_biseignore_rules_and_exceptions() -> anyhow::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("bise-ignore-test-{}", std::process::id()));
    let nested = root.join("nested");
    fs::create_dir_all(&nested)?;
    fs::create_dir_all(root.join("excluded"))?;
    fs::write(root.join(".biseignore"), "*.png\n!keep.png\nexcluded/\n")?;
    fs::write(nested.join(".biseignore"), "!nested.png\n*.jpg\n")?;
    fs::write(root.join("visible.ignore"), "visible.jpg\n")?;
    for path in [
        "hidden.png",
        "keep.png",
        "visible.jpg",
        "excluded/photo.jpg",
        "nested/nested.png",
        "nested/hidden.jpg",
    ] {
        fs::write(root.join(path), b"image")?;
    }

    assert_eq!(
        discover(&root, &mut |_, _| {})?,
        vec![
            root.join("keep.png"),
            nested.join("nested.png"),
            root.join("visible.ignore"),
            root.join("visible.jpg"),
        ]
    );

    fs::remove_dir_all(root)?;
    Ok(())
}
