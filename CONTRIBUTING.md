# Contributing to `sel`

Thanks for your interest in improving `sel`! This document covers the local
development loop, project layout, review process, and release flow.

**Docs index:** [docs/README.md](docs/README.md) (usage, architecture, links to
API docs on docs.rs).

## Code of Conduct

This project adopts the [Contributor Covenant](CODE_OF_CONDUCT.md). By
participating you agree to abide by its terms.

## Getting the code

```bash
git clone https://github.com/InkyQuill/sel.git
cd sel
cargo build
```

Minimum supported Rust version (MSRV): **1.92** (2024 edition), as declared in
[`Cargo.toml`](Cargo.toml).

## Development loop

```bash
cargo fmt                                         # format
cargo clippy --all-targets -- -D warnings         # lint (CI treats warnings as errors)
cargo test                                        # unit + integration + doctests
cargo test --release                              # optional, catches release-only issues
cargo bench                                       # optional, criterion benches in benches/
```

All three of `cargo fmt --check`, `cargo clippy … -D warnings`, and
`cargo test` must be green on Linux, macOS, and Windows before a PR is merged
(see [`.github/workflows/ci.yml`](.github/workflows/ci.yml)).

## Checking CLI documentation and skill recipes

Build the current CLI with `cargo build --bin sel`. Put `target/debug` from the
checkout first on `PATH` and run the [CLI guide examples](docs/USAGE.md) in a
temporary directory. Compare stdout including prefix and caret spacing, and
check the nonzero exit and stderr for positional selectors on stdin.

From the checkout, run `./contrib/claude-skill/install.sh --dest DIR`, using a
temporary directory for `DIR`. Read the installed
`DIR/prefer-sel-over-sed/SKILL.md` and run its recipes in a fresh scratch
directory with the same binary. Use self-contained examples in the skill
because remote installation downloads only its `SKILL.md`. Check relative
links and section anchors when changing the docs.

## Project layout

```
src/
├── main.rs            Thin entry point; parses CLI, dispatches each file through
│                      the pipeline.
├── lib.rs             Re-exports the public API.
├── cli.rs             `clap` definitions + `Cli → App` wiring (per file / stdin).
├── app.rs             Typestate builder (`Stage1…Stage5 → App`). Encodes the
│                      invariant that positional selectors require a seekable
│                      source.
├── pipeline.rs        Single driver `run::<K>(App<K>)` that streams lines
│                      through matcher → expander → formatter → sink.
├── selector.rs        Parse/normalise `Selector` (lines, ranges, positions).
├── context.rs         `Expander` trait: `NoContext` and `LineContext` (merged
│                      `-c N` windows).
├── error.rs           `SelError`, typed via `thiserror`.
├── types.rs           `Line`, `MatchInfo`, `Role`, `Emit`.
├── matcher/           Per-line classifier: `AllMatcher`, `LineMatcher`,
│                      `PositionMatcher`, `RegexMatcher`.
├── source/            `Source` trait: `FileSource`, `StdinSource`.
├── format/            `Formatter` trait: `PlainFormatter`, `FragmentFormatter`
│                      (char-context), plus ANSI helpers.
└── sink/              `Sink` trait: `StdoutSink`, `FileSink` (refuses to
                       overwrite without `--force`).

tests/                 Black-box integration tests per feature
                       (selectors, regex, context, stdin, multi_file, …).

benches/large_file.rs  Criterion micro-benchmarks for the streaming path.
docs/                  User docs: README index, USAGE, ARCHITECTURE.
```

See [`docs/README.md`](docs/README.md) for the full documentation index and
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for the pipeline design.

## Writing tests

- Prefer **integration tests** under `tests/` — they exercise the binary
  through `assert_cmd` / in-process `App`s and document end-user behaviour.
- Keep unit tests next to the code they cover (`#[cfg(test)] mod tests`).
- For properties of the selector parser and context expander, consider adding a
  [`proptest`](https://github.com/proptest-rs/proptest) case (already a
  dev-dependency).
- Test both **success** and **error** paths. Error messages are part of the UX
  and should be covered.
- Avoid touching files outside `tempfile::TempDir` — tests run in parallel.

Run an individual suite with:

```bash
cargo test --test regex -- position
cargo test selector::tests::parse_position
```

## Commit convention

This project follows [Conventional Commits](https://www.conventionalcommits.org/).
Prefixes we use:

| prefix      | meaning                                          |
|-------------|--------------------------------------------------|
| `feat:`     | new user-visible feature                         |
| `fix:`      | bug fix                                          |
| `perf:`     | performance improvement                          |
| `refactor:` | internal change with no behaviour change         |
| `docs:`     | README/CONTRIBUTING/rustdoc/comments             |
| `test:`     | added or refined tests                           |
| `chore:`    | tooling, formatting, dependency bumps            |
| `ci:`       | GitHub Actions / release pipeline                |

Scopes are optional. Breaking changes go in a `BREAKING CHANGE:` footer (or a
`!` after the type) and trigger a major version bump under semver.

Examples:

```
feat: support `-o -` as an explicit stdout sentinel
fix: handle CRLF newlines in position matcher
refactor(pipeline): drop unused EmitOwned alias
```

## Pull request checklist

Before opening a PR:

- [ ] `cargo fmt --check` passes.
- [ ] `cargo clippy --all-targets -- -D warnings` is clean.
- [ ] `cargo test` is green.
- [ ] New features come with integration tests under `tests/`.
- [ ] Rustdoc comments on new public items.

[Release Please](https://github.com/googleapis/release-please) updates the
package version and changelog in the release PR. Use Conventional Commits
in changes destined for `main`.

Keep PRs focused. Prefer smaller diffs with clear intent.

## Release process (maintainers)

1. Push or merge Conventional Commits into `main`.
   [Release Please](.github/workflows/release-please.yml) opens or updates the
   release PR with the proposed version in `Cargo.toml` and the release manifest,
   plus the new changelog entry. Docs, CI and tests alone do not open a release PR.
2. While the package is on `0.x`, breaking changes and `feat:` raise the minor
   version. `fix:` raises the patch version. Moving to `1.0.0` requires a
   maintainer decision. Review the changelog's Added, Fixed and Changed sections
   and wait for CI before merging the release PR.
3. After merge, Release Please creates the `vX.Y.Z` tag and GitHub Release.
   To request a prerelease, use a commit footer such as `Release-As: 0.3.0-rc.1`.
   The workflow sets the prerelease flag in the creation request, so it is
   already set while builds run and stays set if distribution fails.
   It passes the tag and commit to the [Release workflow](.github/workflows/release.yml).
   cargo-dist builds the binaries, installers and checksums from that commit.
4. The Release workflow uploads the artifacts to the existing GitHub Release,
   then publishes `sel-rs` to crates.io for stable releases. Prereleases receive
   GitHub assets and skip crates.io publishing.

### Credentials

The release PR uses the `RELEASE_PLEASE_TOKEN` repository secret so GitHub
automatically runs the usual PR checks. A repository-scoped token needs write
access to contents, pull requests and issues. During migration, the existing
`RELEASE_PLZ_TOKEN` can supply the same credentials until
`RELEASE_PLEASE_TOKEN` is set. GitHub's built-in token creates the release and
uploads its assets. Stable publishing uses the existing `CARGO_REGISTRY_TOKEN`
with publish access to `sel-rs`.

### Retry a release

If the release exists and a downstream job fails, re-run the failed jobs or
run **Release → Run workflow** on `main` with the existing release tag.
The workflow builds the tagged commit, replaces release assets by name and
skips crates.io publishing when that exact version is already present. The
GitHub Release can be visible while builds are still in progress.
The tagged commit must contain `.release-please-manifest.json` with the
matching version. Releases from before the Release Please migration cannot
be retried through this workflow. Release tags use SemVer without build metadata.
If an older prerelease tag has a release that was incorrectly marked stable,
the workflow repairs its status before uploading assets.

If the tag and release are still missing, re-run **Release Please** from a
push to `main` so it can process the merged release PR.

### Test release creation locally

Download the pinned bundle at `RELEASE_PLEASE_BUNDLE` in
[Release Please](.github/workflows/release-please.yml), then run the same
mock GitHub API test as CI from the repository root:

```sh
RELEASE_PLEASE_ACTION=/path/to/release-please.cjs node --test .github/scripts/create-release.test.cjs
```

The test uses a fake token and records the creation payload for stable and
prerelease tags.

## Reporting bugs / requesting features

Open an issue with:

- `sel --version` output,
- exact command you ran,
- input that reproduces the behaviour (or a minimal synthetic one),
- actual vs. expected output.

## License of contributions

By contributing, you agree that your work is dual-licensed under
**MIT OR Apache-2.0**, matching the project license (see
[`LICENSE-MIT`](LICENSE-MIT) and [`LICENSE-APACHE`](LICENSE-APACHE)).
