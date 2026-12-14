use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::tempdir;

fn run(args: &[&str], file: Option<&Path>, stdin: &[u8]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sel"));
    command.args(args);
    if let Some(path) = file {
        command
            .current_dir(path.parent().unwrap())
            .arg(path.file_name().unwrap());
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(output: Output) -> String {
    assert!(output.status.success(), "{:?}", output);
    assert!(output.stderr.is_empty(), "{:?}", output);
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn same_file_supports_grapheme_and_legacy_byte_columns() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("input.txt");
    std::fs::write(&path, "éABC\n世界A\nЯe\u{301}👩‍💻Ж\n").unwrap();
    let file = Some(path.as_path());

    assert_eq!(
        stdout(run(&["-l", "-n", "1", "1:2,2:3,3:3"], file, b"")),
        "éAB\n ^\n界A\n  ^\ne\u{301}👩‍💻Ж\n ^\n"
    );
    for flag in ["-B", "--bytes"] {
        assert_eq!(
            stdout(run(&[flag, "-l", "-n", "1", "1:3,2:7"], file, b"")),
            "�AB\n ^\n�A\n ^\n"
        );
    }

    assert_eq!(stdout(run(&["-l", "-n", "0", "3:3"], file, b"")), "👩‍💻\n^\n");
    assert_eq!(stdout(run(&["-l", "1:2"], file, b"")), "éABC\n");
    assert_eq!(
        stdout(run(&["-l", "-n", "9", "2:3,3:4"], file, b"")),
        "世界A\n    ^\nЯe\u{301}👩‍💻Ж\n    ^\n"
    );
}

#[test]
fn empty_and_out_of_range_columns_are_clamped() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("input.txt");
    std::fs::write(&path, "\né界\n").unwrap();
    assert_eq!(
        stdout(run(&["-l", "-n", "0", "1:999,2:999"], Some(&path), b"")),
        "\n^\n界\n^\n"
    );
}

#[test]
fn regex_highlight_expands_to_grapheme_and_caret_uses_display_columns() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("文.txt");
    let input = "世界\te\u{301}!\n";
    std::fs::write(&path, input).unwrap();

    // The 13-column prefix and two wide characters reach column 17.
    // The tab takes the caret to column 24.
    let padding = " ".repeat(24);
    assert_eq!(
        stdout(run(
            &["-H", "--color=always", "-n", "9", "-e", "\u{301}"],
            Some(&path),
            b""
        )),
        format!("文.txt:   1: 世界\t\x1b[7me\u{301}\x1b[0m!\n{padding}\x1b[32m^\x1b[0m\n")
    );

    assert_eq!(
        stdout(run(
            &["-l", "-n", "0", "-e", "\u{301}"],
            None,
            input.as_bytes()
        )),
        "e\u{301}\n^\n"
    );
    for flag in ["-B", "--bytes"] {
        assert_eq!(
            stdout(run(
                &[flag, "-l", "-n", "0", "-e", "\u{301}"],
                None,
                input.as_bytes()
            )),
            "�\n^\n"
        );
    }
    assert_eq!(
        stdout(run(&["-l", "-n", "9", "-e", "e"], None, input.as_bytes())),
        "世界\te\u{301}!\n        ^\n"
    );
}

#[test]
fn input_ansi_styles_do_not_add_display_columns() {
    let input = "é\x1b[31mA\x1b[0m\n".as_bytes();
    let args = ["--color", "never", "-l", "-n", "20", "-e", "A"];
    assert_eq!(stdout(run(&args, None, input)), "é\x1b[31mA\x1b[0m\n ^\n");
    assert_eq!(
        stdout(run(&[&["-B"], args.as_slice()].concat(), None, input)),
        "é\x1b[31mA\x1b[0m\n       ^\n"
    );
    assert_eq!(
        stdout(run(
            &["--color=always", "-l", "-n", "20", "-e", "A"],
            None,
            input
        )),
        "é\x1b[31m\x1b[7mA\x1b[0m\x1b[0m\n \x1b[32m^\x1b[0m\n"
    );
}

#[test]
fn short_windows_count_visible_graphemes_in_styled_input() {
    let input = "é\x1b[31mA\x1b[0m\n";
    let dir = tempdir().unwrap();
    let path = dir.path().join("color.txt");
    std::fs::write(&path, input).unwrap();
    assert_eq!(
        stdout(run(
            &["--color=never", "-l", "-n", "1", "-e", "A"],
            None,
            input.as_bytes()
        )),
        input.to_owned() + " ^\n"
    );
    assert_eq!(
        stdout(run(
            &["--color=never", "-l", "-n", "0", "1:2"],
            Some(&path),
            b""
        )),
        "A\n^\n"
    );
    assert_eq!(
        stdout(run(
            &["--color=never", "-l", "-n", "1", "-e", "A"],
            None,
            "Xé\x1b[31mA\x1b[0m\n".as_bytes()
        )),
        "éA\n ^\n"
    );
}

#[test]
fn sgr_inside_a_grapheme_does_not_split_regex_context() {
    let input = "Xe\x1b[31m\u{301}\x1b[0mZ\n";
    assert_eq!(
        stdout(run(
            &["--color=always", "-l", "-n", "0", "-e", "\u{301}"],
            None,
            input.as_bytes()
        )),
        "\x1b[7me\u{301}\x1b[0m\n\x1b[32m^\x1b[0m\n"
    );
}

#[test]
fn osc8_windows_count_only_visible_graphemes() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("link.txt");
    for terminator in ["\x1b\\", "\x07"] {
        let line =
            format!("é\x1b]8;id=link;https://example.org{terminator}A\x1b]8;;{terminator}\n");
        let longer_line = format!("X{line}");
        let full = format!("{line} ^\n");
        for (input, context, position, expected) in [
            (line.as_str(), "40", "1:2", full.as_str()),
            (line.as_str(), "1", "1:2", full.as_str()),
            (longer_line.as_str(), "1", "1:3", "éA\n ^\n"),
            (line.as_str(), "0", "1:2", "A\n^\n"),
        ] {
            std::fs::write(&path, input).unwrap();
            let args = ["--color=never", "-l", "-n", context];
            assert_eq!(
                stdout(run(
                    &[args.as_slice(), &[position]].concat(),
                    Some(&path),
                    b""
                )),
                expected,
                "file position {position}, context {context}, terminator {terminator:?}"
            );
            assert_eq!(
                stdout(run(
                    &[args.as_slice(), &["-e", "A"]].concat(),
                    None,
                    input.as_bytes()
                )),
                expected,
                "stdin regex, context {context}, terminator {terminator:?}"
            );
        }
    }
}

#[test]
fn osc8_and_sgr_keep_the_regex_highlight_on_visible_text() {
    let input = "é\x1b]8;;https://example.org\x1b\\\x1b[31mA\x1b[0m\x1b]8;;\x07\n";
    assert_eq!(
        stdout(run(
            &["--color=always", "-l", "-n", "40", "-e", "A"],
            None,
            input.as_bytes()
        )),
        "é\x1b]8;;https://example.org\x1b\\\x1b[31m\x1b[7mA\x1b[0m\x1b[0m\x1b]8;;\x07\n \x1b[32m^\x1b[0m\n"
    );
}

#[test]
fn invalid_utf8_reports_input_and_line_and_bytes_mode_accepts_it() {
    let output = run(&["-l", "-e", "never matches"], None, b"ok\n\xff\n");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("-:2: invalid UTF-8"));
    assert!(stderr.contains("-B"));
    assert_eq!(stdout(run(&["-B", "-l"], None, b"\xff\n")), "�\n");
}

#[test]
fn help_describes_both_modes_and_chars_is_unknown() {
    let help = stdout(run(&["--help"], None, b""));
    assert!(help.contains("Unicode grapheme columns"));
    assert!(help.contains("-B, --bytes"));
    assert!(!help.contains("--chars"));
    let output = run(&["--chars"], None, b"");
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("unexpected argument '--chars'"));
}
