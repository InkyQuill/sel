use std::io::Write;
use std::process::Command;
use tempfile::NamedTempFile;

fn create_test_file(lines: &[&str]) -> NamedTempFile {
    let mut file = NamedTempFile::new().unwrap();
    for line in lines {
        writeln!(file, "{}", line).unwrap();
    }
    file.flush().unwrap();
    file
}

fn run_sel(args: &[&str]) -> (String, String, i32) {
    let output = Command::new("cargo")
        .args(["run", "--quiet", "--"])
        .args(args)
        .output()
        .expect("Failed to execute sel");

    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code().unwrap_or(-1),
    )
}

#[test]
fn colon_range_without_context_fails_with_range_hint() {
    let file = create_test_file(&["one", "two", "three"]);
    let (stdout, stderr, code) = run_sel(&["1:100", file.path().to_str().unwrap()]);

    assert_ne!(code, 0);
    assert!(stdout.is_empty(), "diagnostics must not print file content");
    assert!(stderr.contains("1-100"), "{stderr}");
    assert!(stderr.contains("1:100+N"), "{stderr}");
    assert!(stderr.contains("-L N 1:100"), "{stderr}");
}

#[test]
fn sed_n_fails_with_line_selector_hint() {
    let file = create_test_file(&["one", "two", "three"]);
    let (stdout, stderr, code) = run_sel(&["-n", "1,3", file.path().to_str().unwrap()]);

    assert_ne!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.contains("sed syntax"), "{stderr}");
    assert!(stderr.contains("sel 1,3"), "{stderr}");
    assert!(stderr.contains("sel 1-3"), "{stderr}");
}

#[test]
fn old_c_flag_fails_with_line_context_hint() {
    let file = create_test_file(&["one", "two", "three"]);
    let (stdout, stderr, code) = run_sel(&["-c", "2", "2", file.path().to_str().unwrap()]);

    assert_ne!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.contains("-L 2"), "{stderr}");
    assert!(stderr.contains("--line-context 2"), "{stderr}");
}

#[test]
fn selector_after_file_fails_before_printing_file() {
    let file = create_test_file(&["one", "two", "three"]);
    let path = file.path().to_str().unwrap();
    let (stdout, stderr, code) = run_sel(&[path, "2-3"]);

    assert_ne!(code, 0);
    assert!(stdout.is_empty(), "must fail before reading {path}");
    assert!(
        stderr.contains("selector '2-3' appears after file path"),
        "{stderr}"
    );
    assert!(stderr.contains(&format!("sel 2-3 {path}")), "{stderr}");
}

#[test]
fn regex_rejects_selector_shaped_argument() {
    let file = create_test_file(&["ERROR here"]);
    let (stdout, stderr, code) =
        run_sel(&["-e", "ERROR", "20:32+100", file.path().to_str().unwrap()]);

    assert_ne!(code, 0);
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("regex mode uses line context only"),
        "{stderr}"
    );
    assert!(stderr.contains("-L N -e PATTERN"), "{stderr}");
}

#[test]
fn eof_notice_for_range_beyond_file_keeps_stdout() {
    let file = create_test_file(&["one", "two", "three"]);
    let path = file.path().to_str().unwrap();
    let (stdout, stderr, code) = run_sel(&["1-200", path]);

    assert_eq!(code, 0);
    assert!(stdout.contains("1:one"));
    assert!(stdout.contains("2:two"));
    assert!(stdout.contains("3:three"));
    assert!(stderr.contains("Notice:"), "{stderr}");
    assert!(stderr.contains("1-200"), "{stderr}");
    assert!(stderr.contains("has 3 lines"), "{stderr}");
    assert!(stderr.contains(&format!("sel {path}")), "{stderr}");
}

#[test]
fn eof_notice_for_single_line_beyond_file_keeps_stdout_empty() {
    let file = create_test_file(&["one", "two", "three"]);
    let path = file.path().to_str().unwrap();
    let (stdout, stderr, code) = run_sel(&["10", path]);

    assert_eq!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.contains("Notice:"), "{stderr}");
    assert!(stderr.contains("10"), "{stderr}");
    assert!(stderr.contains("has 3 lines"), "{stderr}");
    assert!(stderr.contains(&format!("sel {path}")), "{stderr}");
}

#[test]
fn regex_mode_does_not_emit_eof_notice() {
    let file = create_test_file(&["one", "two", "three"]);
    let path = file.path().to_str().unwrap();
    let (stdout, stderr, code) = run_sel(&["-L", "200", "-e", "missing", path]);

    assert_eq!(code, 0);
    assert!(stdout.is_empty());
    assert!(!stderr.contains("Notice:"), "{stderr}");
}

#[test]
fn positional_selector_does_not_emit_eof_notice() {
    let file = create_test_file(&["one", "two", "three"]);
    let path = file.path().to_str().unwrap();
    let (stdout, stderr, code) = run_sel(&["10:1+5", path]);

    assert_eq!(code, 0);
    assert!(stdout.is_empty());
    assert!(!stderr.contains("Notice:"), "{stderr}");
}
