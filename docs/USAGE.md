# CLI usage

Run `sel --help` for the option list available in your binary. The examples below
use plain output and these inputs in a scratch directory.

```bash
printf 'INFO start\nERROR disk\nINFO stop\nDONE\n' > app.log
printf 'INFO start\nERROR network\n' > worker.log
printf 'éABC\n' > utf8.txt
```

## Select lines

The first positional argument can be a selector. A line number starts at 1.
Ranges include both ends, and lists combine single lines and ranges.
Give just a file path to print every line. Prefix a name such as `42` with
`./` to pass it as a file path.

```bash
sel --color never 2 app.log
sel --color never 2-3 app.log
sel --color never 1,3-4 app.log
```

The list prints:

```text
   1: INFO start
   3: INFO stop
   4: DONE
```

Selections are emitted in input order. Overlapping ranges and duplicate line
numbers select each line once.

## Search with context

With `-e PATTERN`, every positional argument is an input path. Patterns use
Rust regex syntax. For example, `sel -v -e '^\s*#' app.log` selects lines that
do not start with optional whitespace followed by `#`.

```bash
sel --color never -c 1 -e ERROR app.log
```

```text
   1: INFO start
>    2: ERROR disk
   3: INFO stop
```

`-c N` includes up to N lines on each side of a match and merges overlapping
windows. Plain output marks matches with `> ` when `-c N` is greater than zero.

## Read a position

`L:C` uses 1-based line and column numbers in a seekable file. By default,
each extended Unicode grapheme cluster occupies one column in the selector.
A letter with combining marks or a joined emoji counts as one grapheme.
A comma-separated list can contain multiple positions, such as `1:3,2:4`.
Keep line/range lists and position lists in separate selectors. For multiple
positions on the same line, the lowest column is used.

Without `-n`, a position selects its full line. Add `-n N` (`--char-context N`)
to show up to N graphemes on either side of the target. For a regex, the target
is the grapheme at the start of the first match on the line. A column beyond
a nonempty line points to the last grapheme. An empty line gets a caret at
its start. The caret accounts for filename and line number prefixes, wide
characters, and tabs at eight-column stops. Color added by `sel` takes no
display space.

Input SGR styles and complete OSC 8 hyperlinks (terminated by ST or BEL)
take no grapheme or display columns. A full window preserves these sequences.
A clipped window displays the visible text without them.

For a file whose first line is `éABC`, this selects `A` with one grapheme
of context on each side.

```bash
sel --color never -l -n 1 1:2 utf8.txt
```

```text
éAB
 ^
```

### Migrate byte-based commands

Add `-B` (`--bytes`) to existing commands that use byte columns or byte
context. In `éABC`, `A` starts at byte 3.

```bash
sel --color never -B -n 0 1:3 utf8.txt
```

```text
   1: A
      ^
```

Byte mode can split a UTF-8 character, and the caret counts bytes in the
window and prefix. The default mode reports invalid UTF-8 with the input
path and line number. Use `-B` to process such input as before, with
replacement characters for invalid bytes in the output.

## Read stdin

With no input path, `sel` reads stdin. The path `-` explicitly selects stdin.
Both commands print the same numbered line.

```bash
sel --color never 2 < app.log
sel --color never 2 - < app.log
```

```text
   2: ERROR disk
```

Position selectors require a seekable file. Both `sel 1:3 < utf8.txt` and
`sel 1:3 - < utf8.txt` exit with an error on stderr.

## Format or save output

Line numbers are padded to at least four columns and followed by `: `.
Multiple inputs automatically add their path as a prefix. Use `-H` to
include that prefix for a single input. Use `-l` to omit line numbers.

```bash
sel --color never -e ERROR app.log worker.log
```

```text
app.log:   2: ERROR disk
worker.log:   2: ERROR network
```

```bash
sel --color never -l 2-3 app.log -o excerpt.txt
cat excerpt.txt
```

```text
ERROR disk
INFO stop
```

`-o FILE` refuses to replace an existing file unless you pass `--force`.
Without `-o`, output goes to stdout. Use `-o -` to specify stdout explicitly.

## Options summary

| Option | Meaning |
|--------|---------|
| `-c`, `--context N` | Include N lines before and after each match |
| `-n`, `--char-context N` | Print a grapheme window and caret for a position or regex |
| `-B`, `--bytes` | Use legacy byte columns, context and caret offsets |
| `-l`, `--no-line-numbers` | Omit line numbers |
| `-e`, `--regex PATTERN` | Search by regex and treat all positional arguments as input paths |
| `-v`, `--invert-match` | Emit lines that do not match the regex |
| `-H`, `--with-filename` | Include the path prefix even for one input |
| `--color WHEN` | `auto` (default) for terminal output, `always`, or `never` |
| `-o`, `--output FILE` | Write to a file (`-` means stdout) |
| `--force` | Allow `-o` to replace an existing file |
| `-h`, `--help` | Show help |
| `-V`, `--version` | Show version |

Nonzero exits indicate failures such as invalid arguments or I/O errors.
See the [technical reference](REFERENCE.md#7-selector-grammar) for the full
selector grammar.
