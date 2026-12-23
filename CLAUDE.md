# Mosaic contributor notes for AI assistants

- Read [CONTRIBUTING.md](CONTRIBUTING.md) and the language guide before
  changing syntax, runtime behavior or the embedded reference. Run
  `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D
  warnings`, `cargo test --all-features --locked` and the `mosaic-dev doc-check`
  and `digests` checks for documentation changes.
- Keep the language std-only and auditable: no new runtime crates, no Python
  tooling, and no ambient host authority in the library.
- Releases use the `v*` tag contract in `.github/workflows/release.yml`; keep
  `VERSION`, `Cargo.toml` and `CHANGELOG.md` aligned. See `LICENSING.md` for
  the AGPL-3.0-or-later plus generic commercial dual-licensing policy.
