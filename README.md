<p align="center"><img src="assets/brand/mosaic-readme.svg" alt="Mosaic" width="128" height="128"></p>

<h1 align="center">Mosaic</h1>

<p align="center"><strong>Write a model workflow once, inspect its structure and run it with the provider you choose.</strong></p>

<p align="center">Mosaic is a small language for writing down a workflow that uses language models: the questions to ask, how answers pass from one step to the next, when to split into branches, and which decisions stay local. A workflow lives in a plain text file you can read, review in Git, check before running and run with the provider you choose. Mosaic ships as a command-line tool and a dependency-free Rust library.</p>

<p align="center"><a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-blue.svg" alt="License: AGPL-3.0-or-later"></a> <img src="https://img.shields.io/badge/rust-1.89%2B-orange.svg" alt="Rust 1.89 or newer"></p>

Fresco Script is a superset of Mosaic: its runtime includes this complete Mosaic language, orchestration engine and typechecker alongside Scheme. [Install](#install) · [What you can do](#what-you-can-do-with-mosaic) · [Language guide](src/reference_docs/docs/GUIDE.md) · [Examples](examples) · [Embed in Rust](#embed-in-rust) · [Specification](docs/mosaic.pdf) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## Install

Install Git and Rust 1.89 or newer, then clone Mosaic and install the CLI:

```sh
git clone https://github.com/fmzbl/mosaic.git
cd mosaic
cargo install --path . --locked
mosaic --help
```

Make sure `~/.cargo/bin` is on your `PATH`. The first task below uses only local commands, so you do not need a model provider or an API key yet.

### First task: build a release gate

Create `gate.mosaic` with a reusable comparison and an exact local decision:

```sh
cat > gate.mosaic <<'EOF'
(~ below (value limit) |([less] value limit)|)
(% (below 3 5) |($ 5 (^ 3))| |0|)
EOF
mosaic check gate.mosaic
mosaic typecheck gate.mosaic
mosaic run gate.mosaic
```

`check` prints `ok`. `typecheck` prints the inferred signature for `below` and finishes with `ok (0 declared, 1 inferred; nothing fires at the top level)`. `run` prints `2`.

Here `~` defines a reusable form, `|...|` selects the exact numeric plane, `[less]` compares two numbers and answers `0` or `1`, `^` negates in that plane, and `%` runs only the selected branch. Change `(below 3 5)` to `(below 5 5)` and run again: it prints `0`. No model call is made and the skipped branch never runs.

### Next: add a model workflow

Now create `review.mosaic`, where two branches answer first and a mediator receives both answers:

```sh
cat > review.mosaic <<'EOF'
(["Should we ship?"]
  "Review the code"
  "Check the tests")
EOF
mosaic check review.mosaic
mosaic typecheck review.mosaic
mosaic tree '(["Should we ship?"] "Review the code" "Check the tests")'
mosaic fmt review.mosaic
```

The prompt in brackets is the mediator. `check` prints `ok`, `typecheck` reports at least three model calls, `tree` shows the mediator and both branches, and `fmt` prints the canonical one-line source. None of these commands contacts a provider.

Execute the workflow in the interactive REPL (`mosaic repl`), which keeps definitions in memory. Echo mode answers each prompt with its own text for a deterministic dry run with no model call:

```sh
printf ':echo on\n:load review.mosaic\n:quit\n' | mosaic repl
```

Each branch prompt is displayed, then the mediator receives both answers (blank lines omitted; `mosaic>` is the prompt):

```text
? Review the code
? Check the tests
? Should we ship?
INPUT:
RESULT 1:
Review the code
RESULT 2:
Check the tests
= Should we ship?
INPUT:
RESULT 1:
Review the code
RESULT 2:
Check the tests
```

Run `mosaic repl` interactively to answer each prompt yourself, then use `:stats` and `:defs` to inspect the image. To use a real model, run the same file through [Fresco](https://github.com/fmzbl/fresco) with a provider configured:

```sh
fresco mosaic check review.mosaic
fresco mosaic run --dry review.mosaic
fresco mosaic run review.mosaic
```

## What you can do with Mosaic

- **Review code or changes before shipping.** Ask a model to review a diff or its tests, then use an exact local check to decide whether to continue or stop.
- **Turn a procedure into a readable file.** Save an investigation, review or decision process in a `.mosaic` file. A teammate can see which answers feed the next step, and changes show up in Git.
- **Compare independent answers.** Ask two branches the same question and pass both answers to a mediator that writes the verdict.
- **Send different stages to different models.** Route one stage through a host-defined model selector while keeping the rest on your default.
- **Control where inference happens.** Do arithmetic, thresholds and branch selection locally. Only the selected branch runs, so skipped work costs nothing.
- **Inspect before you run.** Check syntax, view the execution tree and ask the type checker what it can establish about model calls before connecting a provider.
- **Test without paying for inference.** Use echo mode, a dry run or a predictable Rust implementation of the model interface to exercise routing, failure handling and limits locally.
- **Keep the same workflow across hosts.** Embed the evaluator in an application or use [Fresco](https://github.com/fmzbl/fresco) for provider configuration, agent tools and visual replay.

## Reading a program

| Form | Meaning | Use it to |
|---|---|---|
| `"question"` | Send a prompt to the host | Request a judgment |
| `(-> A B)` | Pass the answer from A to B | Draft, then critique |
| `([M] A B)` | Run the branches and give their answers to M | Compare independent proposals |
| `(% C A B)` | Evaluate C and select one branch on an exact 1 or 0 | Skip work that is unnecessary |
| `(~ name (x) body)` | Define a reusable form with a parameter | Share a review procedure |
| `(/ model E)` | Request a host-defined model for E | Route one stage separately |
| `(? topic)` | Consult the run's record locally | Reuse evidence already collected |

Start with [prompt composition](examples/compose.mosaic), then explore [numeric decisions](examples/linear.mosaic) and [held programs](examples/held.mosaic). Use `mosaic repl` to experiment interactively. The [reference](src/reference_docs/docs/REFERENCE.md) and [standard library](src/reference_docs/docs/STD.md) cover the full language.

## Command line and REPL

| Command | What it does |
|---|---|
| `mosaic "<program>"` | Evaluate a program against the record on stdin |
| `mosaic check FILE` | Parse a file and report `ok` or the error |
| `mosaic typecheck FILE` | Solve types and report the model-call floor |
| `mosaic tree 'PROGRAM'` | Draw the execution tree |
| `mosaic fmt FILE` | Print canonical source |
| `mosaic run FILE` | Execute local forms without a model provider |
| `mosaic repl` | Interactive image: answer prompts yourself or use `:echo`, `:load`, `:defs`, `:stats` |
| `mosaic canvas FILE` | Draw the circuit with its promises and cost |

## Embed in Rust

Mosaic is not currently published on crates.io (version 0.1.0, first public release). The Cargo package is `mosaic-lang` and the Rust import is `mosaic_lang`. In an application beside a Mosaic checkout, add the path dependency to your manifest:

```toml
[dependencies]
mosaic-lang = { path = "../mosaic" }
```

This complete host uses a deterministic test double. The program asks one question and the test checks the returned value.

```rust
use mosaic_lang::{orchestrate, parse, ModelHost, Record};

struct TestModel;

impl ModelHost for TestModel {
    fn fire(&self, prompt: &str) -> Option<String> {
        assert_eq!(prompt, "Which release introduced the regression?");
        Some("v1.4".to_owned())
    }
}

fn main() {
    let program = parse(r#""Which release introduced the regression?""#).unwrap();
    let mut record = Record::from_texts::<&str>(&[]);
    let run = orchestrate(&program, &mut record, &TestModel);
    assert!(run.diagnostics.is_empty());
    assert_eq!(run.output.as_deref(), Some("v1.4"));
}
```

### What the host controls

The **record** contains evidence available to the run. The **model_host** handles model requests. Mosaic performs no network I/O itself. The host decides which data enters the record, how a model selector resolves, which modules are available and where results persist.

For production use, set runtime limits, enforce provider timeouts and handle failures explicitly. Use `try_fire` to distinguish a declined request from an error. Inspect diagnostics before accepting output and treat generated text as untrusted input. The [host guide](src/reference_docs/docs/HOSTS.md) covers routing, execution scopes and live events.

## How a run proceeds

### Sequence

```text
  source ── parse ── typecheck ── evaluate ── output
                        │            │
                        │            ├─ events    (in order, per step)
                        │            └─ diagnostics
                        └─ call count floor, no requests
```

Checking and type checking make no requests. Evaluation hands each model request to the host in program order, so the same source and the same host responses always produce the same event sequence.

### Branching

A branch runs only if its gate selects it. In `(% C A B)` the condition `C` is evaluated locally and exactly one of `A` or `B` fires; the skipped branch costs nothing. In `([M] A B)` both branches fire and `M` receives their results.

```text
  (% 1 A B) ── 1 ── A fires, B never runs ── 1 request (+ any inside C)
              └ 0 ── B fires, A never runs
```

### Recovery

The model_host has three outcomes; keep declines separate from failures so programs can handle them explicitly:

```text
  Ok(Some(text))  answered  ── the value continues through the program
  Ok(None)        declined  ── absent, not an error; the run reports it and continues or stops
  Err(message)    failed    ── a real fault, surfaced in diagnostics
```

Inspect `run.diagnostics` before accepting `run.output`, and use `try_fire` rather than `fire` when a declined request must be distinguishable from a failure. The [host guide](src/reference_docs/docs/HOSTS.md) covers routing, scopes and limits.

### Cost

The minimum number of model firings is visible from the source: **one written prompt is one firing**. It is a floor, not a bill. A numeric expression costs nothing, so running a file containing `|(+ 19 23)|` prints `42` with zero requests.

```text
  "review this"                1 firing
  (-> A B)                     A + B            two-stage handoff
  ([M] A B)                    A + B + M        branches, then mediator
  (% C A B)                    C + one branch   the other branch never fires
  (~ name (x) body)            0 by itself      costs what its body costs per use
  (? topic)                    0                local record lookup
```

`mosaic typecheck` reports a floor, not a bill. Token length, provider price, retries after a decline and generated-output length all move the final figure, so treat the count as the lower bound of model work and measure spend at the host.

## Repository layout and documentation

| Path | What it contains |
|---|---|
| `src/` | Parser, evaluator, type checker, records, CLI and REPL |
| `src/reference_docs/` | Pinned reference snapshot embedded in the crate |
| `tests/` | Deterministic conformance, guide and language suites |
| `examples/` | Runnable Mosaic programs and Rust host examples |
| `docs/` | PDF sources and rendered guide/specification |
| `contrib/` | Editor and integration helpers |

| Guide | What it covers |
|---|---|
| [Language guide](src/reference_docs/docs/GUIDE.md) | Tutorial from first prompt to advanced forms |
| [Form reference](src/reference_docs/docs/REFERENCE.md) · [Specification](src/reference_docs/docs/SPEC.md) · [PDF](docs/mosaic.pdf) | Every form, semantics, limits and diagnostics |
| [Standard library](src/reference_docs/docs/STD.md) · [API index](src/reference_docs/docs/STD_API.md) | Built-in orchestration and context vocabulary |
| [Host guide](src/reference_docs/docs/HOSTS.md) | ModelHost, records, runtime limits and live events |
| [Agent guide](src/reference_docs/docs/AGENT_GUIDE.md) · [Types](src/reference_docs/docs/CATEGORY.md) | Practical patterns and typed contracts |

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features --locked
```

For a language change, include a small program, expected behavior, malformed inputs and tests for call order and limits. See [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) and the [changelog](CHANGELOG.md). Reference sources live in [`src/reference_docs`](src/reference_docs), and the [PDF specification](docs/mosaic.pdf) and [guide](docs/guide.pdf) can be rebuilt with `cargo run --locked --bin mosaic-dev -- build-docs` using Pandoc and Tectonic. The same tool runs the documentation and digest checks:

```sh
cargo run --locked --bin mosaic-dev -- doc-check all
cargo run --locked --bin mosaic-dev -- digests
```

## Security

Mosaic performs no network I/O and stores no credentials. A host supplies model access, tools, records and persistence, and must enforce its own permissions, limits and timeouts. Review host integrations before running programs from untrusted sources and keep private prompts, traces and credentials out of public issues. See the [security policy](SECURITY.md).

## License

Mosaic is free software licensed under [AGPL-3.0-or-later](LICENSE). A separate [proprietary commercial license](LICENSING.md) is available from @@FMZBL STUDIO_SAS@@ for proprietary use, embedding or distribution; earlier AGPL grants remain valid. Public contributions are accepted under the AGPL; see [CONTRIBUTING.md](CONTRIBUTING.md) and the [contributor license agreement](CONTRIBUTOR_AGREEMENT.md).

## Versioning

Mosaic follows Semantic Versioning. Version `0.1.0` is the first public release; see the [changelog](CHANGELOG.md), [VERSION](VERSION) and [versioning policy](docs/VERSIONING.md).
