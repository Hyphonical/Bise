// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

#[rustfmt::skip]
const CASES: &[(u64, &str)] = &[
    (0,           "1970-01-01T00:00:00Z"),
    (1_704_067_200, "2024-01-01T00:00:00Z"),
    (1_709_208_000, "2024-02-29T12:00:00Z"),
];

fn plain_term() -> Term {
    Term {
        tty: true,
        color: false,
        clock: false,
        path_links: false,
    }
}

#[test]
fn path_links_leave_redirected_and_no_color_streams_plain() {
    let path = Path::new("one file.txt");
    for (tty, choice) in [(false, ColorChoice::Auto), (true, ColorChoice::Never)] {
        let term = Term::for_stream(tty, choice, !tty);
        assert_eq!(term.path_label(path, "one file.txt"), "one file.txt");
    }
}

#[test]
fn path_links_encode_targets_and_neutralize_controls_in_labels() {
    #[cfg(windows)]
    let cases = [
        (
            r"\\?\C:\some dir\café #%.txt",
            "file:///C:/some%20dir/caf%C3%A9%20%23%25.txt",
        ),
        (
            r"\\server\share\one file.txt",
            "file://server/share/one%20file.txt",
        ),
    ];
    #[cfg(not(windows))]
    let cases = [
        (
            "/some dir/café #%.txt",
            "file:///some%20dir/caf%C3%A9%20%23%25.txt",
        ),
        ("/tmp/a\\b", "file:///tmp/a%5Cb"),
    ];

    let term = Term {
        path_links: true,
        ..plain_term()
    };
    for (path, uri) in cases {
        let label = term.path_label(Path::new(path), "safe\u{1b}\nname");
        assert_eq!(
            label,
            format!("\x1b]8;;{uri}\x1b\\safe\u{fffd}\u{fffd}name\x1b]8;;\x1b\\")
        );
    }
}

#[test]
fn displays_paths_relative_to_the_working_directory() {
    #[cfg(windows)]
    #[rustfmt::skip]
    let (base, cases) = (r"C:\work\bise", [
        (r"\\?\C:\work\bise\demo",                 "demo"),
        (r"\\?\C:\work\bise\demo\.bise\index.redb", r"demo\.bise\index.redb"),
        (r"\\?\C:\work\photos",                    r"..\photos"),
        (r"\\?\C:\work\bise",                      "."),
    ]);
    #[cfg(not(windows))]
    #[rustfmt::skip]
    let (base, cases) = ("/work/bise", [
        ("/work/bise/demo",                 "demo"),
        ("/work/bise/demo/.bise/index.redb", "demo/.bise/index.redb"),
        ("/work/photos",                    "../photos"),
        ("/work/bise",                      "."),
    ]);

    for (path, expected) in cases {
        assert_eq!(
            paths::display(Path::new(path), Some(Path::new(base))),
            expected,
            "path: {path}"
        );
    }
}

#[cfg(windows)]
#[test]
fn displays_full_paths_on_other_drives_and_shares() {
    #[rustfmt::skip]
    let cases = [
        (r"C:\work\bise",         r"D:\photos",                  r"D:\photos"),
        (r"C:\work\bise",         r"\\?\D:\photos",              r"D:\photos"),
        (r"\\server\photos\bise", r"\\?\UNC\server\other\demo",  r"\\server\other\demo"),
        (r"\\server\photos\bise", r"\\?\UNC\server\photos\demo", r"..\demo"),
    ];

    for (base, path, expected) in cases {
        assert_eq!(
            paths::display(Path::new(path), Some(Path::new(base))),
            expected,
            "path: {path}"
        );
    }
}

#[test]
fn relative_path_labels_keep_absolute_link_targets() -> io::Result<()> {
    let base = std::env::current_dir()?;
    let root = Path::new("demo folder");
    let index = root.join(".bise").join("index.redb");
    let term = Term {
        path_links: true,
        ..plain_term()
    };

    for relative in [root, index.as_path()] {
        let path = base.join(relative);
        let text = relative.to_string_lossy();
        assert_eq!(plain_term().relative_path_label(&path), text);

        let linked = term.relative_path_label(&path);
        assert!(linked.starts_with("\x1b]8;;file://"), "{linked:?}");
        assert!(linked.contains("demo%20folder"), "{linked:?}");
        assert_eq!(linked, term.path_label(&path, &text));
    }
    Ok(())
}

#[test]
fn formats_unix_seconds_as_utc() {
    for (secs, expected) in CASES {
        assert_eq!(timestamp_from_secs(*secs), *expected, "secs: {secs}");
    }
}

#[test]
fn current_timestamp_has_iso_shape() {
    let text = now_timestamp();
    assert_eq!(text.len(), 20);
    assert!(text.ends_with('Z'));
    assert_eq!(&text[4..5], "-");
    assert_eq!(&text[10..11], "T");
}

#[test]
fn prints_row_cmdline_done_and_error() {
    let term = plain_term();
    let mut out: Vec<u8> = Vec::new();
    term.row(&mut out, "input", "x.mp4", FOREGROUND);
    assert_eq!(String::from_utf8(out).unwrap(), "  input     x.mp4\n");
    let mut out: Vec<u8> = Vec::new();
    term.cmdline(&mut out, "chnk download");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "  \u{2726} chnk download\n"
    );
    let mut out: Vec<u8> = Vec::new();
    term.done(&mut out, "build", "done", None);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "  build     \u{2713}  done\n"
    );
    let mut out: Vec<u8> = Vec::new();
    term.error(
        &mut out,
        "missing input",
        Some("expected a file path"),
        None,
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "  \u{2715}  missing input\n     expected a file path\n"
    );
}

#[test]
fn warning_is_yellow_and_plain_without_color() {
    let mut out = Vec::new();
    plain_term().warn(&mut out, "3 missing files");
    assert_eq!(String::from_utf8_lossy(&out), "  !  3 missing files\n");

    let term = Term {
        tty: true,
        color: true,
        clock: false,
        path_links: false,
    };
    let mut out = Vec::new();
    term.warn(&mut out, "missing");
    assert_eq!(
        String::from_utf8_lossy(&out),
        "  \u{1b}[38;2;226;192;105m!  missing\u{1b}[0m\n"
    );
}
