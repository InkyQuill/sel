# sel Diagnostics Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make `sel` diagnose common sed-shaped or misplaced arguments, move character context into positional selectors, and emit a helpful notice when a line selector extends past EOF.

**Architecture:** Keep argument-shape validation in `src/cli.rs` so errors happen before any file is opened. Keep grammar parsing in `src/selector.rs`, output window math in `src/output.rs`, and runtime EOF notices in `src/main.rs` after processing each file.

**Tech Stack:** Rust 2024, clap 4.5 derive parser, thiserror, regex, existing integration tests using `cargo run --quiet --`.

---

## File Structure

- Modify `src/cli.rs`: rename line-context flag to `-L/--line-context`, keep hidden legacy diagnostic fields for `-n`, `-c`, and `--char-context`, classify positional arguments, validate sed-shaped mistakes before file reads.
- Modify `src/selector.rs`: parse line selectors, positional selectors, and embedded character windows; reject bare positions unless line context is active.
- Modify `src/output.rs`: change `Fragment` construction from symmetric context to total window semantics.
- Modify `src/main.rs`: use `line_context`, remove regex character-context paths, process positional embedded windows, and emit EOF notices after processing.
- Modify `src/error.rs`: add targeted diagnostic variants or use `SelError::Message` with exact guidance.
- Modify `README.md`: document `-L/--line-context`, `L:C+W`, no `-n`, no `-c`, and whole-file usage without selectors.
- Create `tests/diagnostics.rs`: focused integration tests for the new diagnostic and notice behavior.
- Modify `tests/context.rs`, `tests/positions.rs`, `tests/regex.rs`, `tests/selectors.rs`, and `tests/basic.rs`: replace old `-c` and `-n` expectations with the new syntax.

## Task 1: Add Failing Diagnostic Tests

**Files:**
- Create: `tests/diagnostics.rs`
- Test: `tests/diagnostics.rs`

- [ ] **Step 1: Add the diagnostics integration test file**

Create `tests/diagnostics.rs` with this content:

```rust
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
    assert!(stderr.contains("selector '2-3' appears after file path"), "{stderr}");
    assert!(stderr.contains(&format!("sel 2-3 {path}")), "{stderr}");
}

#[test]
fn regex_rejects_selector_shaped_argument() {
    let file = create_test_file(&["ERROR here"]);
    let (stdout, stderr, code) = run_sel(&["-e", "ERROR", "20:32+100", file.path().to_str().unwrap()]);

    assert_ne!(code, 0);
    assert!(stdout.is_empty());
    assert!(stderr.contains("regex mode uses line context only"), "{stderr}");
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
```

- [ ] **Step 2: Run the new diagnostics tests and confirm they fail**

Run:

```bash
cargo test --test diagnostics
```

Expected: tests fail because `tests/diagnostics.rs` is new and the current CLI still accepts `1:100`, `-n`, `-c`, and selector-after-file behavior.

- [ ] **Step 3: Commit the failing tests**

Run:

```bash
git add tests/diagnostics.rs
git commit -m "test: cover sel diagnostic misuse cases"
```

Expected: commit succeeds with only `tests/diagnostics.rs`.

## Task 2: Implement CLI Argument Diagnostics

**Files:**
- Modify: `src/cli.rs`
- Modify: `src/error.rs`
- Test: `tests/diagnostics.rs`

- [ ] **Step 1: Add diagnostic helper methods and hidden legacy flags**

In `src/cli.rs`, update `Cli` fields so line context uses `-L`, legacy flags are hidden and diagnostic-only, and the positional args remain in one vector:

```rust
/// Show N lines of context before and after matches
#[arg(short = 'L', long = "line-context", value_name = "N")]
pub line_context: Option<usize>,

/// Diagnostic-only legacy flag. Do not use for behavior.
#[arg(short = 'c', value_name = "N", hide = true)]
pub legacy_c: Option<String>,

/// Diagnostic-only sed-shaped flag. Do not use for behavior.
#[arg(short = 'n', hide = true, action = clap::ArgAction::SetTrue)]
pub legacy_n: bool,

/// Diagnostic-only removed flag. Do not use for behavior.
#[arg(long = "char-context", value_name = "N", hide = true)]
pub legacy_char_context: Option<String>,
```

Remove the current `context` and `char_context` fields.

- [ ] **Step 2: Add selector-shape classification**

In `src/cli.rs`, add this enum and helper functions below `ColorMode` or inside the `impl Cli` block:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgShape {
    NotSelector,
    LineSelector,
    BarePosition,
    WindowedPosition,
}

impl Cli {
    pub fn classify_arg(s: &str) -> ArgShape {
        if s.is_empty() {
            return ArgShape::NotSelector;
        }

        if Self::is_line_selector_shape(s) {
            return ArgShape::LineSelector;
        }

        if Self::is_windowed_position_shape(s) {
            return ArgShape::WindowedPosition;
        }

        if Self::is_bare_position_shape(s) {
            return ArgShape::BarePosition;
        }

        ArgShape::NotSelector
    }

    fn is_line_selector_shape(s: &str) -> bool {
        s.split(',').all(|part| {
            if part.is_empty() {
                return false;
            }

            if let Some((start, end)) = part.split_once('-') {
                !start.is_empty()
                    && !end.is_empty()
                    && start.chars().all(|c| c.is_ascii_digit())
                    && end.chars().all(|c| c.is_ascii_digit())
            } else {
                part.chars().all(|c| c.is_ascii_digit())
            }
        })
    }

    fn is_bare_position_shape(s: &str) -> bool {
        s.split(',').all(|part| {
            let Some((line, column)) = part.split_once(':') else {
                return false;
            };
            !line.is_empty()
                && !column.is_empty()
                && line.chars().all(|c| c.is_ascii_digit())
                && column.chars().all(|c| c.is_ascii_digit())
        })
    }

    fn is_windowed_position_shape(s: &str) -> bool {
        s.split(',').all(|part| {
            let Some((position, window)) = part.split_once('+') else {
                return false;
            };
            !window.is_empty()
                && window.chars().all(|c| c.is_ascii_digit())
                && Self::is_bare_position_shape(position)
        })
    }
}
```

- [ ] **Step 3: Update selector and file extraction**

Replace `get_selector`, `get_files`, and `looks_like_selector` logic with versions based on `classify_arg`:

```rust
pub fn get_selector(&self) -> Option<String> {
    if self.regex.is_some() || self.args.is_empty() {
        return None;
    }

    match Self::classify_arg(&self.args[0]) {
        ArgShape::LineSelector | ArgShape::BarePosition | ArgShape::WindowedPosition => {
            Some(self.args[0].clone())
        }
        ArgShape::NotSelector => None,
    }
}

pub fn get_files(&self) -> Vec<PathBuf> {
    if self.args.is_empty() {
        return Vec::new();
    }

    if self.regex.is_some() {
        return self.args.iter().map(PathBuf::from).collect();
    }

    let start = if self.get_selector().is_some() { 1 } else { 0 };
    self.args[start..].iter().map(PathBuf::from).collect()
}
```

Update unit tests in `src/cli.rs` to call `Cli::classify_arg`.

- [ ] **Step 4: Implement early diagnostics in `validate`**

Replace `validate` with this behavior:

```rust
pub fn validate(&self) -> crate::Result<()> {
    if self.legacy_n {
        return Err(crate::SelError::Message(
            "Error: '-n' is sed syntax and is not supported by sel.\nUse 'sel 1,3 file.txt' to select individual lines, or 'sel 1-3 file.txt' to select a range.".to_string(),
        ));
    }

    if let Some(value) = &self.legacy_c {
        return Err(crate::SelError::Message(format!(
            "Error: '-c' is not supported by sel.\nUse '-L {value}' or '--line-context {value}' for line context."
        )));
    }

    if self.legacy_char_context.is_some() {
        return Err(crate::SelError::Message(
            "Error: '--char-context' is not supported by sel.\nUse a positional selector with an embedded window, such as '20:32+100 file.txt'.".to_string(),
        ));
    }

    if self.args.is_empty() {
        return Err(crate::SelError::Message("No input files specified".to_string()));
    }

    if self.regex.is_some() {
        for arg in &self.args {
            match Self::classify_arg(arg) {
                ArgShape::BarePosition | ArgShape::WindowedPosition => {
                    return Err(crate::SelError::Message(
                        "Error: regex mode uses line context only.\nUse '-L N -e PATTERN file.txt' for regex context.".to_string(),
                    ));
                }
                ArgShape::LineSelector | ArgShape::NotSelector => {}
            }
        }
        return Ok(());
    }

    let selector = self.get_selector();

    if let Some(selector) = &selector
        && Self::classify_arg(selector) == ArgShape::BarePosition
        && self.line_context.is_none()
    {
        let replacement = selector.replace(':', "-");
        return Err(crate::SelError::Message(format!(
            "Error: sel uses '-' for line ranges. Use '{replacement}' to select lines {} through {}.\nFor positional selectors, use '{selector}+N' for a character window or '-L N {selector}' for line context.",
            replacement.split('-').next().unwrap_or(""),
            replacement.split('-').nth(1).unwrap_or("")
        )));
    }

    let file_start = usize::from(selector.is_some());
    for arg in &self.args[file_start..] {
        match Self::classify_arg(arg) {
            ArgShape::LineSelector | ArgShape::BarePosition | ArgShape::WindowedPosition => {
                let first_file = self.args.get(file_start).map(String::as_str).unwrap_or("<file>");
                return Err(crate::SelError::Message(format!(
                    "Error: selector '{arg}' appears after file path '{first_file}'.\nPut the selector before file paths: sel {arg} {first_file}"
                )));
            }
            ArgShape::NotSelector => {}
        }
    }

    if self.get_files().is_empty() {
        return Err(crate::SelError::Message("No input files specified".to_string()));
    }

    Ok(())
}
```

Adjust the bare-position message construction if needed to avoid calling `split` twice; the final message must include `1-100`, `1:100+N`, and `-L N 1:100`.

- [ ] **Step 5: Run diagnostics tests**

Run:

```bash
cargo test --test diagnostics
```

Expected: the first five diagnostics tests pass. The EOF notice test still fails until Task 5.

- [ ] **Step 6: Commit CLI diagnostics**

Run:

```bash
git add src/cli.rs src/error.rs tests/diagnostics.rs
git commit -m "feat: diagnose sed-shaped sel arguments"
```

Expected: commit succeeds.

## Task 3: Implement New Selector Grammar

**Files:**
- Modify: `src/selector.rs`
- Modify: `src/lib.rs`
- Modify: `tests/positions.rs`
- Test: `src/selector.rs`, `tests/positions.rs`, `tests/diagnostics.rs`

- [ ] **Step 1: Add selector parser unit tests**

In the `#[cfg(test)]` module in `src/selector.rs`, replace positional parser tests with:

```rust
#[test]
fn parse_windowed_position() {
    let sel = Selector::parse("23:260+100", false).unwrap();
    assert_eq!(
        sel,
        Selector::Positions(vec![Position::with_char_window(23, 260, 100)])
    );
}

#[test]
fn parse_bare_position_when_line_context_allows_it() {
    let sel = Selector::parse("23:260", true).unwrap();
    assert_eq!(sel, Selector::Positions(vec![Position::new(23, 260)]));
}

#[test]
fn reject_bare_position_without_line_context() {
    let result = Selector::parse("23:260", false);
    assert!(result.is_err());
}

#[test]
fn reject_zero_position_window() {
    let result = Selector::parse("23:260+0", false);
    assert!(result.is_err());
}
```

Update line selector tests to call `Selector::parse("42", false)` and `Selector::parse("10-20", false)`.

- [ ] **Step 2: Update `Position` and parser signatures**

In `src/selector.rs`, change `Position` to carry an optional total window:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: usize,
    pub column: usize,
    pub char_window: Option<usize>,
}

impl Position {
    pub fn new(line: usize, column: usize) -> Self {
        Self {
            line,
            column,
            char_window: None,
        }
    }

    pub fn with_char_window(line: usize, column: usize, window: usize) -> Self {
        Self {
            line,
            column,
            char_window: Some(window),
        }
    }
}
```

Change `Selector::parse` to:

```rust
pub fn parse(s: &str, allow_bare_position: bool) -> Result<Self>
```

Then update all call sites and tests.

- [ ] **Step 3: Implement position parsing with windows**

Replace `Position::parse` with:

```rust
pub fn parse(s: &str, allow_bare: bool) -> Result<Self> {
    let (position, window) = match s.split_once('+') {
        Some((position, window)) => {
            let window = window.parse::<usize>().map_err(|_| {
                SelError::InvalidSelector(format!("Invalid character window: '{window}'"))
            })?;
            if window == 0 {
                return Err(SelError::InvalidSelector(
                    "Character window must be >= 1".to_string(),
                ));
            }
            (position, Some(window))
        }
        None => {
            if !allow_bare {
                return Err(SelError::InvalidSelector(format!(
                    "Bare position '{s}' requires -L/--line-context or an embedded window such as '{s}+100'"
                )));
            }
            (s, None)
        }
    };

    let (line_str, col_str) = position.split_once(':').ok_or_else(|| {
        SelError::InvalidSelector(format!("Invalid position format: '{s}'"))
    })?;

    let line = line_str.parse::<usize>().map_err(|_| {
        SelError::InvalidSelector(format!("Invalid line number in position: '{line_str}'"))
    })?;
    let column = col_str.parse::<usize>().map_err(|_| {
        SelError::InvalidSelector(format!("Invalid column number in position: '{col_str}'"))
    })?;

    if line == 0 || column == 0 {
        return Err(SelError::InvalidSelector(
            "Line and column numbers must be >= 1".to_string(),
        ));
    }

    Ok(Position {
        line,
        column,
        char_window: window,
    })
}
```

- [ ] **Step 4: Run selector tests**

Run:

```bash
cargo test selector
```

Expected: selector unit tests pass after all call sites are updated.

- [ ] **Step 5: Commit selector grammar**

Run:

```bash
git add src/selector.rs src/lib.rs tests/positions.rs
git commit -m "feat: parse positional character windows"
```

Expected: commit succeeds.

## Task 4: Wire Runtime Behavior for `-L` and Embedded Windows

**Files:**
- Modify: `src/main.rs`
- Modify: `src/output.rs`
- Modify: `tests/context.rs`
- Modify: `tests/positions.rs`
- Modify: `tests/regex.rs`
- Test: `tests/context.rs`, `tests/positions.rs`, `tests/regex.rs`, `tests/diagnostics.rs`

- [ ] **Step 1: Add fragment total-window unit tests**

In `src/output.rs`, replace symmetric context expectations with:

```rust
#[test]
fn test_fragment_total_window_middle() {
    let line = "abcdefghi";
    let frag = Fragment::new_window(line, 5, 5);
    assert_eq!(frag.content, "cdefg");
    assert_eq!(frag.pointer_offset(), 2);
}

#[test]
fn test_fragment_total_window_even_size() {
    let line = "abcdefghi";
    let frag = Fragment::new_window(line, 5, 4);
    assert_eq!(frag.content, "defg");
    assert_eq!(frag.pointer_offset(), 1);
}

#[test]
fn test_fragment_total_window_clamps_start() {
    let line = "abcdefghi";
    let frag = Fragment::new_window(line, 1, 5);
    assert_eq!(frag.content, "abc");
    assert_eq!(frag.pointer_offset(), 0);
}
```

- [ ] **Step 2: Implement `Fragment::new_window`**

In `src/output.rs`, replace `Fragment::new` with `Fragment::new_window`:

```rust
pub fn new_window(line: &str, column: usize, total_window: usize) -> Self {
    let line_bytes = line.as_bytes();
    let line_len = line_bytes.len();
    let col_idx = column.saturating_sub(1).min(line_len.saturating_sub(1));

    let before = total_window.saturating_sub(1) / 2;
    let after = total_window.saturating_sub(1).saturating_sub(before);

    let start = col_idx.saturating_sub(before).min(line_len);
    let end = line_len.min(col_idx.saturating_add(after).saturating_add(1));

    let content = if start < end {
        String::from_utf8_lossy(&line_bytes[start..end]).to_string()
    } else {
        String::new()
    };

    Fragment {
        line_number: 0,
        content,
        start_column: start + 1,
        target_column: column,
    }
}
```

Update all callers from `Fragment::new` to `Fragment::new_window`.

- [ ] **Step 3: Update `src/main.rs` for renamed line context**

Replace all `cli.context` references with `cli.line_context`. Remove all `cli.char_context` references. Parse selectors with:

```rust
let allow_bare_position = cli.line_context.is_some();
let selector = if cli.regex.is_some() {
    sel::selector::Selector::All
} else {
    match cli.get_selector() {
        Some(s) => Selector::parse(&s, allow_bare_position)?,
        None => Selector::All,
    }
};
```

- [ ] **Step 4: Remove regex character-context processing**

In `process_regex`, keep only simple and line-context branches:

```rust
let line_context = cli.line_context.unwrap_or(0);

if cli.line_context.is_some() {
    process_regex_line_context(reader, formatter, &regex, line_context, cli)?;
} else {
    process_regex_simple(reader, formatter, &regex, cli)?;
}
```

Delete `process_regex_char_context` and `process_regex_both_contexts`.

- [ ] **Step 5: Update positional processing**

In `process_positions_with_context`, remove `char_context` from `Cli` and read windows from each position:

```rust
let line_context = cli.line_context.unwrap_or(0);
```

When writing a target position, use:

```rust
if let Some(window) = pos.char_window {
    let fragment = sel::output::Fragment::new_window(&line, pos.column, window);
    formatter.write_fragment(line_no, &fragment.content, fragment.pointer_offset())?;
} else {
    formatter.write_target_line(line_no, &line)?;
}
```

In the no-line-context branch, write fragments for windowed positions and target lines for bare positions. Bare positions without `-L` are rejected by validation/parser, but keeping the branch straightforward makes tests easier.

- [ ] **Step 6: Update integration tests to new syntax**

In `tests/context.rs`:

- Replace `-c` with `-L`.
- Replace `cli.context` expectations in helper comments with line context wording.
- Replace combined `-c 1 -n 5 2:3` command with `-L 1 2:3+5`.

In `tests/positions.rs`:

- Replace `-n 10 2:9` with `2:9+21` because old `-n 10` was 10 chars on each side plus target.
- Replace `-c 1 -n 5 2:11` with `-L 1 2:11+11`.
- Replace bare position commands without `-L` or `+W` with either `-L 0 L:C` or `L:C+W`, depending on the assertion.
- Add a test that `sel -L 1 2:5 file.txt` accepts a bare position.

In `tests/regex.rs`:

- Replace context tests using `-c` with `-L`.
- Remove regex character-context tests if present; replace with a diagnostic test in `tests/diagnostics.rs`.

- [ ] **Step 7: Run targeted runtime tests**

Run:

```bash
cargo test --test positions --test context --test regex --test diagnostics
```

Expected: all tests pass except the EOF notice test if Task 5 has not been completed yet.

- [ ] **Step 8: Commit runtime syntax changes**

Run:

```bash
git add src/main.rs src/output.rs tests/context.rs tests/positions.rs tests/regex.rs tests/diagnostics.rs
git commit -m "feat: use embedded positional character windows"
```

Expected: commit succeeds.

## Task 5: Add EOF Notices for Overlong Line Selectors

**Files:**
- Modify: `src/selector.rs`
- Modify: `src/main.rs`
- Test: `tests/diagnostics.rs`, `tests/selectors.rs`

- [ ] **Step 1: Add selector metadata helpers**

In `src/selector.rs`, add:

```rust
impl Selector {
    pub fn max_requested_line(&self) -> Option<usize> {
        match self {
            Selector::All | Selector::Positions(_) => None,
            Selector::LineNumbers(specs) => specs.iter().map(LineSpec::end).max(),
        }
    }
}

impl LineSpec {
    pub fn end(&self) -> usize {
        match self {
            LineSpec::Single(n) => *n,
            LineSpec::Range(_, end) => *end,
        }
    }
}
```

- [ ] **Step 2: Keep original selector text in `run`**

In `src/main.rs`, store selector text before parsing:

```rust
let selector_text = if cli.regex.is_some() {
    None
} else {
    cli.get_selector()
};
```

Use `selector_text.as_deref()` for parsing instead of calling `get_selector()` again.

- [ ] **Step 3: Emit notice after processing each file**

After `process_selector` or `process_regex` and before or after `formatter.flush()`, inspect `reader.current_line()`:

```rust
let last_line = reader.current_line();
if cli.regex.is_none()
    && let Some(selector_text) = &selector_text
    && let Some(max_line) = selector.max_requested_line()
    && max_line > last_line
{
    eprintln!(
        "Notice: selector {selector_text} extends past the end of {}, which has {last_line} lines. If you just need to read a whole file, omit the selector: sel {}",
        file_path.display(),
        file_path.display()
    );
}
```

Use `line` versus `lines` grammar if desired:

```rust
let noun = if last_line == 1 { "line" } else { "lines" };
```

The notice must go to stderr and must not change stdout.

- [ ] **Step 4: Run EOF notice tests**

Run:

```bash
cargo test --test diagnostics eof_notice_for_range_beyond_file_keeps_stdout
```

Expected: the EOF notice test passes.

- [ ] **Step 5: Run selector tests**

Run:

```bash
cargo test --test selectors
```

Expected: selector integration tests pass after syntax updates.

- [ ] **Step 6: Commit EOF notice behavior**

Run:

```bash
git add src/selector.rs src/main.rs tests/diagnostics.rs tests/selectors.rs
git commit -m "feat: notice overlong line selectors"
```

Expected: commit succeeds.

## Task 6: Update Help and README

**Files:**
- Modify: `src/cli.rs`
- Modify: `README.md`
- Test: `tests/basic.rs`

- [ ] **Step 1: Update clap long help examples**

In `src/cli.rs`, update the `long_about` examples to:

```text
EXAMPLES:
    sel 30-35 file.txt             Output lines 30-35
    sel 10,15-20,22 file.txt       Output lines 10, 15-20, and 22
    sel -L 3 42 file.txt           Show line 42 with 3 lines of context
    sel 23:260+100 file.txt        Show a 100-character window around line 23, column 260
    sel -L 2 23:260 file.txt       Show a positional line with surrounding lines
    sel -e ERROR log.txt           Search for 'ERROR' pattern
    sel -L 2 -e MARKER source.rs   Search with line context
    sel file.txt                   Output entire file with line numbers
```

Update field docs so usage shows:

```text
-L, --line-context <N>
```

and does not show `-c`, `-n`, or `--char-context`.

- [ ] **Step 2: Update README usage and examples**

In `README.md`, update the features and usage sections to include:

```markdown
- Extract by positions with character windows: `sel 23:260+100 file.txt`
- Line context: `sel -L 3 42 file.txt`
- Regex search with line context: `sel -L 2 -e ERROR log.txt`
- Whole-file reads: `sel file.txt`
```

Update options:

```text
-L, --line-context <N>      Show N lines of context before and after matches
```

Remove `-c`, `-n`, and `--char-context` from documented normal usage.

- [ ] **Step 3: Update help tests if needed**

If `tests/basic.rs::test_help_flag` only checks broad text, leave it broad. If it starts failing after help changes, update it to assert:

```rust
assert!(stdout.contains("--line-context"));
assert!(!stdout.contains("--char-context"));
```

- [ ] **Step 4: Run docs-adjacent tests**

Run:

```bash
cargo test --test basic test_help_flag
```

Expected: help test passes.

- [ ] **Step 5: Commit docs and help**

Run:

```bash
git add src/cli.rs README.md tests/basic.rs
git commit -m "docs: document sel diagnostic syntax"
```

Expected: commit succeeds.

## Task 7: Full Verification and Cleanup

**Files:**
- Modify only files needed to fix verification failures.
- Test: all tests and formatting.

- [ ] **Step 1: Run formatting**

Run:

```bash
cargo fmt --check
```

Expected: pass. If it fails, run:

```bash
cargo fmt
```

Then commit formatting with the relevant task commit if still in that task, or as:

```bash
git add src tests
git commit -m "style: format sel diagnostics changes"
```

- [ ] **Step 2: Run full test suite**

Run:

```bash
cargo test
```

Expected: all tests pass.

- [ ] **Step 3: Run clippy**

Run:

```bash
cargo clippy --all-targets --all-features -- -D warnings
```

Expected: no warnings.

- [ ] **Step 4: Check final diff**

Run:

```bash
git status --short
git log --oneline -8
```

Expected: working tree is clean after commits, and recent commits show the diagnostic implementation broken into small reviewable changes.

## Self-Review

Spec coverage:

- Sed-shaped `1:100`, `-n`, and `-c` diagnostics are covered by Tasks 1 and 2.
- Selector-after-file diagnostics are covered by Tasks 1 and 2.
- Embedded `L:C+W` syntax is covered by Tasks 3 and 4.
- Regex line-context-only behavior is covered by Tasks 2 and 4.
- EOF notice behavior is covered by Task 5.
- README/help updates are covered by Task 6.
- Full verification is covered by Task 7.

Placeholder scan:

- The plan contains no incomplete requirement placeholders.
- Code snippets define the functions and fields they reference.

Type consistency:

- `Cli::line_context`, `Position::char_window`, `Position::with_char_window`, `Selector::parse(selector, allow_bare_position)`, and `Fragment::new_window` are used consistently across tasks.
