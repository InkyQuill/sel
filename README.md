# sel — Select Slices from Text Files

Compact CLI utility for extracting fragments from text files by line numbers, ranges, positions (line:column), or regex patterns.

## Features

- Extract by line numbers: `sel 30-35 file.txt`
- Extract by ranges and lists: `sel 1,5,10-15,20 file.txt`
- Extract by positions with character windows: `sel 23:260+100 file.txt`
- Line context: `sel -L 3 42 file.txt`
- Regex search: `sel -e ERROR log.txt`
- Regex search with line context: `sel -L 2 -e ERROR log.txt`
- Whole-file reads: `sel file.txt`
- Streaming: works with very large files without loading into memory
- Color output: `sel --color=always -e ERROR log.txt`

## Examples

```bash
# Output lines 30-35
sel 30-35 file.txt

# Output lines 10, 15-20, and 22
sel 10,15-20,22 file.txt

# Show line 42 with 3 lines of context
sel -L 3 42 file.txt

# Show a 100-character window around line 23, column 260
sel 23:260+100 file.txt

# Show a positional line with surrounding lines
sel -L 2 23:260 file.txt

# Search for ERROR pattern
sel -e ERROR log.txt

# Search with line context
sel -L 2 -e MARKER source.rs

# Output entire file with line numbers
sel file.txt
```

## Installation

```bash
cargo install sel
```

## Usage

```
sel [OPTIONS] [selector] <file>...
sel [OPTIONS] -e <pattern> <file>...

Arguments:
  [selector]  Optional line number, range (M-N), list (N,M-N,P), bare position
              (L:C) with -L/--line-context, or position with character window
              (L:C+W). Omit it to read the whole file.

Options:
  -L, --line-context <N>      Show N lines of context before and after matches
  -l, --no-line-numbers      Don't output line numbers
  -e, --regex <PATTERN>      Regular expression pattern
  -H, --with-filename        Always print filename prefix
      --color <WHEN>         Color output [auto, always, never] [default: auto]
  -h, --help                 Print help
  -V, --version              Print version
```

## Development

```bash
# Build
cargo build --release

# Run tests
cargo test

# Check formatting
cargo fmt --check

# Lint
cargo clippy
```

## License

MIT OR Apache-2.0

## Author

InkyQuill — <https://github.com/InkyQuill>
