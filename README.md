# sel — Select Slices from Text Files

[![CI](https://github.com/InkyQuill/sel/actions/workflows/ci.yml/badge.svg)](https://github.com/InkyQuill/sel/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/sel-rs.svg)](https://crates.io/crates/sel-rs)
[![docs.rs](https://docs.rs/sel-rs/badge.svg)](https://docs.rs/sel-rs)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Extract lines and fragments from files or stdin with the `sel` CLI.

## Quick start

Select lines 2 through 3 from a three-line input.

```bash
printf 'INFO start\nERROR disk\nINFO stop\n' | sel --color never 2-3
```

```text
   2: ERROR disk
   3: INFO stop
```

Use `2` for one line, `2-3` for an inclusive range, or `1,3-4` for a list.
A position `L:C` uses 1-based line and Unicode grapheme columns. Positions
require a seekable file. Add `-n N` to show N graphemes on each side of the
target and a caret. Add `-B` (`--bytes`) to existing scripts that use byte
offsets or depend on the old byte window.
For lines or regex matches, pass `-` or omit the input path to read stdin.

## Documentation

- [CLI usage](docs/USAGE.md) covers selectors, regex, stdin and output examples.
- [Contributing](CONTRIBUTING.md) covers the local build, tests and doc checks.
- [Claude Code skill](contrib/claude-skill/README.md) covers installation and use.
- [Documentation index](docs/README.md) links to architecture, library internals and release notes.

## Installation

```bash
# From crates.io (the crate is published as `sel-rs`; the binary is still `sel`)
cargo install sel-rs

# From source
git clone https://github.com/InkyQuill/sel.git
cd sel && cargo install --path .
```

Pre-built binaries for Linux, macOS, and Windows are published on the
[Releases](https://github.com/InkyQuill/sel/releases) page via
[`cargo-dist`](https://opensource.axo.dev/cargo-dist/).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT License ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual-licensed as above, without any additional terms or conditions.

## Author

Pavel Obruchnikov a.k.a InkyQuill — <https://github.com/InkyQuill>
