# Contributing to Mosaic

Mosaic is intentionally small. Contributions should strengthen the model
interface without smuggling application policy or provider behavior into the
language.

Before submitting a change, run:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features --locked
RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features
cargo run --locked --bin mosaic-dev -- doc-check all
cargo run --locked --bin mosaic-dev -- digests
```

Repository tooling is Rust (`mosaic-dev`, dependency-free in `tools/mosaic_dev`):
the standalone Mosaic crate has no Fresco Script runtime and embeds no dependencies,
so documentation checks, PDF orchestration, fixture validation and the paper
builders live in this binary rather than in external scripts. Fresco tooling uses
Fresco Script for automation, Mosaic for workflow logic and Rust for host,
security and performance-critical work.

Language changes must include all of the following:

1. A normative update to `src/reference_docs/docs/SPEC.md`.
2. Canonical parse/format fixtures, including nested boundary cases.
3. Malformed-input and resource-limit tests.
4. Graph schema compatibility notes and editor impact.
5. Runtime tests for call order, provider failure, and each affected limit.
6. Security analysis for any new data or capability crossing the provider
   boundary.
7. A `CHANGELOG.md` entry.

The following changes need an explicit language-version proposal rather than a
small patch:

- adding loops, recursion, mutation, variables, imports, or implicit calls;
- changing branch ordering or the input seen by a `[]` branch;
- treating `<-` as an inverse operation;
- flattening singleton scopes from the AST, graph, plan, or trace;
- allowing provider responses to execute tools directly;
- embedding a vendor SDK, secret loader, application schema, or hidden prompt
  into the core crate.

Provider adapters belong outside the language core. They may translate the
Mosaic provider contract to local inference or a remote service, but must keep
model selection, credentials, timeouts, retry policy, logging, and response
validation explicit. Tests should use deterministic doubles and must not
contact a live service by default.

Documentation examples must label illustrative provider transcripts as such.
Do not publish invented latency, quality, cost, or benchmark results.

The reference sources in `src/reference_docs` are a pinned snapshot and are
checked by CI. Update the local reference documents and their manifest together;
and commit the updated `src/reference_docs` snapshot.

## Licensing of contributions

Contributions are accepted under [AGPL-3.0-or-later](LICENSE). To keep the
[commercial dual-licensing option](LICENSING.md) available, maintainers may ask
contributors to sign the [contributor license agreement](CONTRIBUTOR_AGREEMENT.md),
which permits @@FMZBL STUDIO_SAS@@ to sublicense contributions under both
open-source and proprietary terms. Submitting a pull request does not by itself
grant commercial relicensing rights. Preserve third-party notices and identify
anything you cannot license.
