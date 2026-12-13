# Working on buttercandy

buttercandy is a music visualizer written in Rust (wgpu, winit) for Windows,
macOS and Linux. [README.md](README.md) says how it works and how it is
built, tested and released. [CONTRIBUTING.md](CONTRIBUTING.md) has the terms
for contributions and the conventions for presets and palettes.

`CLAUDE.md` and `AGENTS.md` hold the same text. Change both together: the
lint job fails if they differ.

## Before a change is done

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
shellcheck .github/scripts/*.sh
```

Anything visible can be checked without a window or an audio device:
`cargo run --release -- --shot out.png` (README, "Command line").

## Release notes

A release's notes open with its `## X.Y.Z` section of
[HISTORY.md](HISTORY.md), so that section is written with the change, before
the release. It must be clear and concise:

- One short line for each change a user would notice, in plain words.
- Say what changed for the user, not how it was done. No file names,
  internals or reasons that only matter to the code.
- Leave out what a user cannot see: refactors, tests, the pipeline.
- A fix is one line, and a whole release is usually a handful. An entry that
  needs a paragraph is too long.

## Commits and releases

- A commit message is a short subject that says what the change does, then
  why. No attribution trailers such as `Co-Authored-By`.
- Every push runs the whole pipeline
  ([release.yml](.github/workflows/release.yml)), and a release publishes to
  GitHub, Homebrew and winget. Push to `main` or release only when the owner
  asks.
