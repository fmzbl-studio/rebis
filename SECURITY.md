# Security policy

Mosaic is a language and evaluator. It performs no network I/O, holds no credentials
and grants no tools by itself. A host embedding Mosaic supplies model providers,
evidence records, tools, storage and runtime limits, and is responsible for
enforcing permissions and protecting secrets.

Review host implementations and program source before running untrusted workflows.
Keep private prompts, records, traces and credentials out of issues and pull
requests.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting option on the repository's Security
tab if available. Otherwise contact the maintainer through the GitHub profile
listed on the repository to arrange a private report. Do not publish exploit
details, credentials or private data while arranging disclosure.

Include the affected revision, platform, reproduction steps, impact and a minimal
example with sensitive data removed. Reports are reviewed on a best-effort basis;
there is no guaranteed response time.

## Supported revisions

Mosaic is under active development. Security fixes target the current `main`
branch; older revisions have no separate maintenance commitment.
