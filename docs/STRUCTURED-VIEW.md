# JSON and CSV highlighting

Design proposal for a future release. The current CLI examples below already
select the indicated lines. The proposed change adds color to those lines.

## CLI contract

Use the existing selectors and physical line numbers for every input. Apply
highlighting per named input path using its final extension, with an
ASCII case-insensitive match for `.json` or `.csv`. For multiple inputs,
select the highlighter and initialize its state separately for each file.
Unknown extensions, extensionless files and stdin use the existing renderer.
Input and output filenames serve different purposes, so the extension of a
file passed to `-o` has no effect on format detection.

For the new highlighting, omitted `--color` and `--color auto` require a
terminal stdout sink with ANSI color support. Use the existing terminal check
as the first gate, treat `TERM=dumb` as incapable, and check ANSI support on
Windows. When support cannot be established, omit the new styles.
`--color never` disables color. `--color always` explicitly forces color
even to a pipe or a file. With automatic color, a pipe, redirected stdout
or a named `-o` file receives the existing plain output. `-o -` follows
stdout. Existing search, prefix and marker colors keep their current rules.

For any given selection, removing the added ANSI sequences must recover the
current output for the same flags and sink. This preserves order, original
line labels, indentation, field quotes and whitespace inside lines under the
existing renderer's rules. The baseline uses lossy UTF-8 conversion, strips
CRLF input terminators and emits LF after each displayed line, including an
unterminated final line. Default line numbers, filename prefixes and context
markers still apply. Use `-l` to omit line numbers and a single input without
`-H` to omit the filename. A selection can start or end inside a document or
record. Output is a text excerpt with optional ANSI styling.

## JSON

Use a lightweight, line-local lexer for JSON tokens. Distinguish keys,
string values, numbers, booleans and `null` visually. Identify a key by a
complete quoted string followed by optional whitespace and a colon on the
same line. A key whose colon is on a later line receives string styling.
Handle escaped quotes and backslashes while finding string boundaries,
keeping their source spelling. Leave punctuation and spaces in the default
style. The token vocabulary follows [RFC 8259](https://www.rfc-editor.org/rfc/rfc8259).

Given `config.json`:

```json
{
  "service": {
    "status": "ERROR",
    "retries": 2,
    "enabled": true,
    "reason": null
  }
}
```

`sel -l 3-6 config.json` displays:

```text
    "status": "ERROR",
    "retries": 2,
    "enabled": true,
    "reason": null
```

In a color-capable terminal, the quoted keys share a style and the four
values use their respective token styles. This works even though the excerpt
has no braces. `sel --color never -l 3-6 config.json` and
`sel -l 3-6 config.json > fragment.txt` produce the text above with LF after
each line. `sel -c 1 -e ERROR config.json` keeps the existing line numbers
and target marker. The match in `"ERROR"` takes precedence over its string
color only over the matched span.

An unfinished string or an unrecognized token is rendered plain. An
unfinished string ends lexical analysis for that physical line. Start fresh
on the next physical line, since JSON strings cannot contain a literal
newline. Recognizable tokens in otherwise malformed input may still be
colored. Syntax issues produce no new stderr messages or exit codes.

## CSV

Use two alternating foreground styles by column ordinal and keep delimiting
commas in the default style. Reset the ordinal at the start of each logical
record. Empty fields advance the ordinal without adding characters. Quoted
fields include their quotes in the column style. A quoted comma and a
doubled quote stay within the field. A quoted field can span physical
lines, so its continuation keeps the same style. The initial dialect is
comma-delimited CSV with double quotes, following the quoting conventions
in [RFC 4180](https://www.rfc-editor.org/rfc/rfc4180). There is no delimiter
guessing.

Given `data.csv`:

```csv
id,note,status
1,"plain",ok
2,"first, ""quoted""
second",pending
3,,ok
```

`sel -l 1,3-5 data.csv` displays:

```text
id,note,status
2,"first, ""quoted""
second",pending
3,,ok
```

Both pieces of the quoted note share the second column's style. The last
field on each record uses the first column's style again. `sel -l 4 data.csv`
starts at `second",pending` and still knows which column continues from
line 3. Since selection is by physical line, choosing line 3 alone displays
only the first part of the quoted field.

The existing `1,500-510` idiom is sufficient for a header on line 1.
For a multiline header, select its physical range explicitly. The renderer
treats the header like any other record. Showing or repeating it
automatically would add lines the user did not select. Alternating column
colors make long records easier to scan without padding, truncating or
reflowing fields.

Accept uneven field counts. If a quote occurs inside an unquoted field, or
an unexpected character follows a closing quote, render that physical line
plain and start with a fresh record on the next line. An unclosed quoted
field can still be a valid continuation, so carry its state until a closing
quote or EOF. On a truncated file this can color the remaining lines as
one field. No recovery reads ahead or changes what gets selected. Syntax
issues produce no new stderr messages or exit codes.

## Rendering and streaming

The current [pipeline](ARCHITECTURE.md) reads physical lines, matches raw
bytes, expands context and formats emitted lines. Color existing full-line
output after selection. Keep the priority of inverse regex highlighting
over token or column styles. Split style spans at match boundaries and
restore the underlying style after a match. Apply this to target and
context lines using the spans already provided by the matcher. Keep
prefixes and markers outside the content spans and reset the style before
the newline.

A plain `line:column` selector still matches the same byte position and
prints the full line, with format highlighting when enabled. By default,
`-n` crops on grapheme boundaries and preserves UTF-8 sequences. With
`-B`, context is measured in bytes and a crop can split a UTF-8 sequence.
Both modes retain their match highlighting and caret. Leave new syntax
colors out of fragment mode in the first version, where a crop can split
tokens. Existing input,
argument, matching and I/O error behavior stays the same.

JSON can be lexed when a line is emitted. CSV needs to observe physical
lines in source order before selection or context expansion. A formatter
that sees only emitted lines cannot infer the quote state across a gap.
On the enabled CSV path, track the current quote state and column parity
as each line is read, and carry the state at the beginning of each line
through the context buffer with that line. Use that snapshot to produce
column spans at render time. Keep this metadata internal to the CLI
pipeline and preserve existing library entry points.

The input pass is linear in bytes read and rendering is linear in bytes
emitted. CSV state is constant-sized, with a constant-sized snapshot per
buffered line. Color spans and rendered text need space proportional to
one emitted line, in addition to the existing context buffer. Neither
format requires whole-document buffering or a second file pass. When the
new styles are disabled, skip their scanning work.

## Implementation recommendation

- **JSON.** Implement the line-local lexer first. It recognizes the
  token types needed for reading a slice, adds no runtime dependency and
  keeps the same streaming path. A document parser would add structural
  work and complicate recovery on partial input, while giving the viewer
  little additional information.
- **CSV.** Implement comma and quote handling as a small streaming state
  machine. Splitting each emitted line on commas has low overhead but
  would show incorrect colors for common quoted and multiline fields.
  A record parser can handle these cases but would need to expose exact
  source spans and avoid buffering an entire multiline record. Column
  coloring and the existing header selector cover the agreed workflow.
- **Future formats.** Keep format recognition and byte-span rendering
  separate from selectors. A grammar-based highlighter would offer more
  languages, at the potential cost of grammar initialization, extra
  dependencies and larger binaries. Revisit it when more languages are
  needed, measuring release binary size and throughput on representative
  files. These costs have not been benchmarked for this proposal.

## Verification for a future implementation

Run the JSON and CSV examples through a color-capable PTY, with
`--color never` on that PTY, and through redirected stdout and `-o`. Compare
the unstyled content byte for byte with the current renderer and check
the expected color spans. Exercise `--color always` with a pipe, auto mode
with `TERM=dumb`, mixed file extensions, stdin, regex with line context,
positional selection, and `-n`. Cover quoted commas, escaped quotes,
empty columns, selections across gaps and inside multiline fields, and
malformed or truncated input. Check that a large file is read in a single
pass with memory bounded by line length and the configured context.
