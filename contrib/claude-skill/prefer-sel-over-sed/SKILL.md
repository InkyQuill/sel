---
name: prefer-sel-over-sed
description: Use sel to extract lines, inclusive ranges, comma-separated lists, Unicode grapheme positions, or regex matches from text when sel is installed. Apply when selecting lines from a file or stdin, including when you would otherwise use sed -n only to print lines.
---

# Extract text with sel

Check availability with `command -v sel` before using it. If unavailable, keep
the working shell command.

The recipes below use these scratch files.

```bash
printf 'INFO start\nERROR disk\nINFO stop\nDONE\n' > app.log
printf 'INFO start\nERROR network\n' > worker.log
printf 'éABC\n' > utf8.txt
```

## Select lines or read a pipe

`2` selects one line, `2-3` includes both ends, and `1,3-4` combines a line
with a range. Line numbers start at 1. Use `-l` when the caller expects text
without line numbers, as in a replacement for `sed -n '2,3p'` on one file.

```bash
sel --color never -l 2-3 app.log
sel --color never -l 1,3-4 app.log
cat app.log | sel --color never -l 2-3
cat app.log | sel --color never -l 2-3 -
```

The first command and both pipelines print:

```text
ERROR disk
INFO stop
```

Multiple input paths add filename prefixes even with `-l`. Keep them when
the caller needs to know the source, or run one file per invocation when
the caller expects the original lines without prefixes.

## Find matches with context

Use `-e` with a quoted Rust regex pattern. All positional arguments then
name input files. Add `-v` to select nonmatching lines.

```bash
sel --color never -c 1 -e ERROR app.log
sel --color never -e ERROR app.log worker.log
```

The first command prints:

```text
   1: INFO start
>    2: ERROR disk
   3: INFO stop
```

`-c N` adds context before and after each match. Keep an existing
`sed -n '/ERROR/,+3p'` when the match and the next three lines are required.

## Read a position

`L:C` selects a line in a seekable file using a 1-based line and grapheme
column. In `éABC`, `A` is grapheme 2. Add `-n N` for context on each side
of the target and a caret.

```bash
sel --color never 1:2 utf8.txt
sel --color never -n 0 1:2 utf8.txt
```

The second command prints:

```text
   1: A
      ^
```

Use `-B` (`--bytes`) if the caller supplies byte columns or expects byte
context. In the same example, `A` starts at byte 3.

```bash
sel --color never -B -n 0 1:3 utf8.txt
```

Use a seekable file for positions. Stdin accepts line selectors and regex.

## Save results

```bash
sel --color never -l 2-3 app.log -o excerpt.txt
```

The file contains the same two lines as the first selection recipe. Use
`--force` only when replacing the existing output is intended.

Keep the existing tool for transformations, in-place edits, multi-line
scripts, and address forms such as `$p` or `/start/,/end/p`.
