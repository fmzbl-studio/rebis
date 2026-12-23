# Mosaic versioning and releases

Mosaic follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html). The
current public release line is `0.1.0`.

## Source of truth

- `VERSION` holds the canonical release version (`MAJOR.MINOR.PATCH`).
- `Cargo.toml` (`mosaic-lang`) and the CLI `--version` report the same version.
- `CHANGELOG.md` records every release, with additions and language or runtime
  changes grouped by release.
- `src/reference_docs/manifest.json` pins the embedded reference snapshot and
  its digests.

`cargo test --locked` includes the crate metadata checks. `tools/mosaic_dev`
provides `doc-check`, `digests`, `pdf-check`, `build-docs`, `vendor` and
`fixtures-check` so releases stay reproducible without external tooling
languages.

## Compatibility policy

- **Major (`X.Y.Z` to `X+1.0.0`)**: incompatible language, syntax, module or host
  contract changes, or removals from public Rust APIs and the embedded standard
  library.
- **Minor (`X.Y.Z` to `X.Y+1.0`)**: additive language or standard-library
  modules/macros, new host capabilities, new CLI commands and compatible
  feature work.
- **Patch (`X.Y.Z` to `X.Y.Z+1`)**: compatible fixes, diagnostics, parser edge
  cases, documentation and maintenance.

`std` is pinned to the crate release. Renames and removals in the standard
library are major changes; additions are minor. The embedded reference snapshot
and its manifest move together with any documented language change.

## Release process

1. Update `VERSION`, `Cargo.toml`, `CHANGELOG.md` and any version references in
   documentation.
2. Run `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
   `cargo test --locked --all-features`, `cargo doc --no-deps --all-features`, and
   `cargo run --bin mosaic-dev -- doc-check all` plus `digests` and `pdf-check`.
3. Commit the release snapshot and create a signed or annotated tag `vX.Y.Z`.
4. Push the tag. The `release` workflow builds platform binaries, generates
   `.sha256` checksums, packages the `mosaic-lang` crate and rebuilds the
   documentation PDFs, then publishes a GitHub Release with all artifacts.
5. Mosaic is a language and programming tool, so updates are manual: install the
   new binary or dependency from the release assets or repository tag. There is
   no background self-update.

## Release artifacts

Each `vX.Y.Z` release publishes raw binaries named
`mosaic-<version>-<target>` with matching `.sha256` files for Linux, macOS and
Windows targets, a `mosaic-lang-<version>.crate` package with checksum, and the
rebuilt guide and specification PDFs. Use the checksum files to verify
downloads before installing. The repository license and contribution terms are
in `LICENSE`, `LICENSING.md` and `CONTRIBUTING.md`.
