// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

// ── Impls ────────────────────────────────────────────────────────────────────
impl IndexFlags {
    pub(crate) fn with(mut self, flag: Self) -> Self {
        self.insert(flag);
        self
    }
}

#[test]
fn cluster_accepts_a_folder_and_optional_tuning() {
    let Ok(Action::Cluster(defaults)) = parse_cluster(&[], ColorChoice::Auto) else {
        panic!("expected cluster defaults");
    };
    assert_eq!(defaults.path, None);
    assert_eq!(defaults.options.min_cluster_size, 5);
    assert_eq!(defaults.options.min_samples, 5);

    let input = ["photos", "--min-cluster-size", "8", "--min-samples=3"];
    let args = input.map(str::to_owned);
    let Ok(Action::Cluster(config)) = parse_cluster(&args, ColorChoice::Never) else {
        panic!("expected cluster options");
    };
    assert_eq!(config.path.as_deref(), Some(Path::new("photos")));
    assert_eq!(config.options.min_cluster_size, 8);
    assert_eq!(config.options.min_samples, 3);
    assert_eq!(config.color, ColorChoice::Never);
}

#[test]
fn cluster_rejects_invalid_tuning_and_extra_arguments() {
    for args in [
        ["--min-cluster-size", "1"].as_slice(),
        &["--min-samples", "0"],
        &["--min-samples", "2.5"],
        &["--min-samples"],
        &["--unknown"],
        &["first", "second"],
    ] {
        let input: Vec<_> = args.iter().map(|arg| (*arg).to_owned()).collect();
        assert!(
            parse_cluster(&input, ColorChoice::Never).is_err(),
            "{args:?}"
        );
    }
}

#[test]
fn cluster_prints_cohesion_representative_and_unassigned_paths() -> anyhow::Result<()> {
    let result = store::ImageGroups {
        groups: vec![store::ImageGroup {
            cohesion: 0.95,
            unique_images: 2,
            representative: "b.jpg".into(),
            paths: vec!["a.jpg".into(), "b.jpg".into(), "copy.jpg".into()],
        }],
        unassigned: vec!["other.jpg".into()],
    };
    let mut output = Vec::new();
    print_groups(
        &Term::stdout(ColorChoice::Never),
        &mut output,
        Path::new("root"),
        &result,
    )?;

    assert_eq!(
        String::from_utf8(output)?,
        concat!(
            "\n  Cluster 1   95% cohesion · 3 files · 2 unique\n",
            "    b.jpg  · representative\n    a.jpg\n    copy.jpg\n",
            "\n  Unassigned  1 file\n    other.jpg\n"
        )
    );
    Ok(())
}

#[test]
fn prune_warning_reuses_the_index_folder() -> anyhow::Result<()> {
    let term = Term::stderr(ColorChoice::Never);
    for (path, expected) in [
        (None, "bise index --prune"),
        (Some(Path::new("demo")), "bise index --prune demo"),
        (
            Some(Path::new("my photos")),
            "bise index --prune 'my photos'",
        ),
    ] {
        let mut output = Vec::new();
        FileWarnings::new(&term, &mut output).warn_missing(3, path);
        assert!(String::from_utf8(output)?.ends_with(&format!("run {expected}\n")));
    }
    Ok(())
}

#[test]
fn accepts_image_only_and_mixed_queries() {
    let image = vec!["-i".to_string(), "cat.jpg".to_string()];
    let Ok(Action::Search(config)) = parse_search(&image, ColorChoice::Never) else {
        panic!("expected image search");
    };
    assert!(config.query.is_none());
    assert_eq!(config.image, Some(PathBuf::from("cat.jpg")));

    let mixed = vec![
        "cat".to_string(),
        "-i".to_string(),
        "cat.jpg".to_string(),
        "-w".to_string(),
        "0.7".to_string(),
        "--not".to_string(),
        "dog".to_string(),
    ];
    let Ok(Action::Search(config)) = parse_search(&mixed, ColorChoice::Never) else {
        panic!("expected mixed search");
    };
    assert_eq!(config.query.as_deref(), Some("cat"));
    assert_eq!(config.not.as_deref(), Some("dog"));
    assert_eq!(config.weight, 0.7);
}

#[test]
fn rejects_missing_input_and_invalid_weights() {
    assert!(parse_search(&[], ColorChoice::Never).is_err());
    for value in ["NaN", "inf", "-0.1", "1.1"] {
        assert!(parse_weight(value).is_err());
    }
}

#[test]
fn download_accepts_only_global_color_option() {
    assert!(matches!(
        parse_download(&[], ColorChoice::Auto),
        Ok(Action::Download(ColorChoice::Auto))
    ));
    assert!(matches!(
        parse_download(&["--no-color".into()], ColorChoice::Never),
        Ok(Action::Download(ColorChoice::Never))
    ));
    assert!(parse_download(&["--force".into()], ColorChoice::Auto).is_err());
}

#[test]
fn index_rejects_unknown_options() {
    let result = parse_index(&["--unknown".into()], ColorChoice::Never);
    assert!(result.is_err());
}

#[test]
fn index_combines_force_prune_and_images_flags() {
    let args = ["--force".into(), "--prune".into(), "--images".into()];
    let Ok(Action::Index(config)) = parse_index(&args, ColorChoice::Never) else {
        panic!("expected index");
    };
    assert!(config.flags.contains(IndexFlags::FORCE));
    assert!(config.flags.contains(IndexFlags::PRUNE));
    assert!(config.flags.contains(IndexFlags::IMAGES));
}

#[test]
fn index_rejects_no_video_flag() {
    assert!(parse_index(&["--no-video".into()], ColorChoice::Never).is_err());
}

#[test]
fn search_results_align_scores() -> anyhow::Result<()> {
    use crate::store::database::PieceLocation;

    let root = Path::new("root");
    let hits = vec![
        engine::SearchHit {
            path: root.join("a.jpg").display().to_string(),
            score: 0.2013846,
            location: PieceLocation::Image,
        },
        engine::SearchHit {
            path: root.join("nested").join("b.jpg").display().to_string(),
            score: 0.13369778,
            location: PieceLocation::Image,
        },
    ];
    let term = Term::stdout(ColorChoice::Never);
    let mut output = Vec::new();
    print_hits(&term, &mut output, root, &hits);
    let output = String::from_utf8(output)?;
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[1].contains("a.jpg"));
    assert!(lines[2].contains("b.jpg"));
    assert_eq!(lines[1].find("(20%)"), lines[2].find("(13%)"));
    assert!(!output.contains('\u{1b}'));
    Ok(())
}

#[test]
fn search_results_handle_empty_and_external_paths() -> anyhow::Result<()> {
    use crate::store::database::PieceLocation;

    let term = Term::stdout(ColorChoice::Never);
    let mut output = Vec::new();
    print_hits(&term, &mut output, Path::new("root"), &[]);
    assert!(output.is_empty());

    let hit = engine::SearchHit {
        path: "outside.jpg".into(),
        score: -0.125,
        location: PieceLocation::Image,
    };
    print_hits(&term, &mut output, Path::new("root"), &[hit]);
    let output = String::from_utf8(output)?;
    assert!(output.contains("outside.jpg  (-12%)"), "{output}");
    Ok(())
}

#[test]
fn search_results_round_small_percentages() -> anyhow::Result<()> {
    let hit = engine::SearchHit {
        path: "small.jpg".into(),
        score: 0.004,
        location: crate::store::database::PieceLocation::Image,
    };
    let mut output = Vec::new();
    print_hits(
        &Term::stdout(ColorChoice::Never),
        &mut output,
        Path::new("root"),
        &[hit],
    );

    assert!(String::from_utf8(output)?.contains("small.jpg  (0%)"));
    Ok(())
}
