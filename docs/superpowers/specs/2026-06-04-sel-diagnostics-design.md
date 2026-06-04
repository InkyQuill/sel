# sel Diagnostics and Selector Syntax Design

## Context

`sel` is mostly used by coding agents. Agents frequently apply `sed` habits to it even when given usage instructions, which creates confusing behavior:

- `sel 1:100 file.txt` is often intended as line range `1-100`, but currently looks like a positional selector.
- `sel -n 1,100 file.txt` is sed-shaped syntax, while `sel` currently uses `-n` for character context.
- `sel file.txt 10-20` treats `10-20` as a second file after already printing `file.txt`.
- `sel 1-200 file.txt` is often used just to read a whole file, even when the file has fewer than 200 lines.

The goal is to make these mistakes fail early or produce useful notices without changing successful stdout in ways that break agent consumption.

## Goals

- Detect common sed-shaped invocations before opening files.
- Print clear diagnostics that show the correct `sel` syntax.
- Remove normal `-n` and `-c` behavior so sed-like flags can be diagnostic paths.
- Keep short aliases that do not conflict with sed syntax.
- Make character context part of positional selectors.
- Keep regex behavior line-oriented.
- Preserve simple valid use cases such as `sel file.txt`, `sel 1,5,10-20 file.txt`, and `sel -e ERROR file.txt`.

## Non-Goals

- Provide a compatibility window for old `-n` or `-c` usage.
- Support sed syntax as aliases.
- Add character context to regex output.
- Redesign output formatting beyond the diagnostic and notice behavior described here.

## CLI Contract

Line selectors:

```bash
sel 42 file.txt
sel 1,5,10-20 file.txt
```

Positional selectors:

```bash
sel 20:32+100 file.txt
sel -L 2 20:32 file.txt
```

`20:32+100` means a total character window of 100 characters around line 20, column 32. The window includes the target column when that column exists in the line. The implementation should allocate `(W - 1) / 2` characters before the target and the remaining characters after it, then clamp at line boundaries. `W` must be at least 1.

Line context:

```bash
sel -L 2 42 file.txt
sel --line-context 2 42 file.txt
sel -L 2 -e ERROR file.txt
```

Regex:

```bash
sel -e ERROR file.txt
sel -L 2 -e ERROR file.txt
```

Regex supports line context only. It must not accept positional character windows or any character-context flag.

Removed diagnostic flags:

- `-n` is not a valid `sel` flag.
- `-c` is not a valid `sel` flag.
- `--char-context` is not a valid `sel` flag.

`-L, --line-context N` is the short and long line-context spelling.

## Selector Grammar

Line selector:

- `N`
- `M-N`
- comma-separated lists of line selectors, such as `1,5,10-20`

Position selector:

- `L:C+W` for a positional selector with a total character window.
- `L:C` only when line context is explicitly requested with `-L/--line-context`.

Bare `L:C` without line context is invalid because it is too easily confused with a mistaken line range. It should produce a targeted diagnostic.

Selectors must appear before file paths unless regex mode is used. In regex mode, all positional arguments after the regex pattern are files, except selector-looking arguments should be rejected with regex-specific guidance instead of treated as files.

## Diagnostics

Diagnostics go to stderr and exit with a non-zero status. They must run before any input file is opened.

Colon-delimited range mistake:

```bash
sel 1:100 file.txt
```

Expected diagnostic:

```text
Error: sel uses '-' for line ranges. Use '1-100' to select lines 1 through 100.
For positional selectors, use '1:100+N' for a character window or '-L N 1:100' for line context.
```

Sed-style `-n`:

```bash
sel -n 1,100 file.txt
```

Expected diagnostic:

```text
Error: '-n' is sed syntax and is not supported by sel.
Use 'sel 1,100 file.txt' to select individual lines, or 'sel 1-100 file.txt' to select a range.
```

Old line-context flag:

```bash
sel -c 2 42 file.txt
```

Expected diagnostic:

```text
Error: '-c' is not supported by sel.
Use '-L 2' or '--line-context 2' for line context.
```

Selector after file path:

```bash
sel file.txt 10-20
```

Expected diagnostic:

```text
Error: selector '10-20' appears after file path 'file.txt'.
Put the selector before file paths: sel 10-20 file.txt
```

Character context in regex mode:

```bash
sel -e ERROR 20:32+100 file.txt
```

Expected diagnostic:

```text
Error: regex mode uses line context only.
Use '-L N -e PATTERN file.txt' for regex context.
```

The exact text can vary, but each diagnostic must include the mistaken syntax, the correct replacement, and enough surrounding command shape for an agent to retry correctly.

## EOF Notice

When a valid line selector extends past the end of a file, `sel` should still output matching available lines to stdout and print a non-fatal notice to stderr.

Example:

```bash
sel 1-200 file.txt
```

If `file.txt` has 87 lines, stderr should include:

```text
Notice: selector 1-200 extends past the end of file.txt, which has 87 lines. If you just need to read a whole file, omit the selector: sel file.txt
```

This applies to line selectors and ranges. It does not apply to regex selectors or positional selectors. The notice should be emitted after processing, when the file length is known, and must not alter stdout.

## Implementation Shape

`src/cli.rs` should own argument-shape validation before files are opened:

- Detect removed flags and sed-like syntax.
- Detect selectors after file paths.
- Detect regex mode misuse.
- Determine selector and files only after diagnostics pass.

`src/selector.rs` should own grammar parsing:

- Parse line selectors.
- Parse positional selectors with optional embedded character windows.
- Reject bare positions unless the caller indicates line context is active.

The processing path should carry enough selector metadata to know when a line selector extended beyond EOF and emit the notice after reading a file.

## Testing

Add integration tests for:

- `sel 1:100 file.txt` fails before reading the file and suggests `1-100`.
- `sel -n 1,100 file.txt` fails with sed-syntax guidance.
- `sel -c 2 42 file.txt` fails with `-L/--line-context` guidance.
- `sel file.txt 10-20` fails before outputting file contents.
- `sel 20:32+100 file.txt` emits a positional character window.
- `sel -L 2 20:32 file.txt` accepts bare position with line context.
- `sel 20:32 file.txt` fails without context.
- `sel -L 2 -e ERROR file.txt` works.
- Regex mode rejects positional character-window arguments.
- `sel 1-200 short-file.txt` outputs available lines and prints an EOF notice to stderr.

Update unit tests around selector parsing and CLI argument splitting to match the new grammar.

## Documentation

Update README and clap help examples to show:

- `-L, --line-context N`
- `L:C+W` positional character windows
- regex with line context only
- no `-n`, no `-c`, no `--char-context`

The examples should emphasize that a selector is optional when reading a whole file.
