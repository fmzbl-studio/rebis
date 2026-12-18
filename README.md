<p align="center"><img src="assets/brand/rebis-readme.svg" alt="Rebis" width="128" height="128"></p>

<h1 align="center">Rebis</h1>

<p align="center"><strong>Write a model workflow once, inspect its structure and run it with the provider you choose.</strong></p>

<p align="center">Rebis is a small language for combining model calls, decisions and local computation. It ships as a command-line tool and a dependency-free Rust library.</p>

<p align="center"><a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-blue.svg" alt="License: AGPL-3.0-or-later"></a> <img src="https://img.shields.io/badge/rust-1.89%2B-orange.svg" alt="Rust 1.89 or newer"></p>

[Install](#install) · [Language guide](src/reference_docs/docs/GUIDE.md) · [Examples](examples) · [Embed in Rust](#embed-in-rust) · [Specification](docs/rebis.pdf) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## Install

Install Git and Rust 1.89 or newer, then clone Rebis and install the CLI:

```sh
git clone https://github.com/fmzbl-studio/rebis.git
cd rebis
cargo install --path . --locked
rebis --help
```

### First task: build a release gate

Create `gate.rebis` with a macro and an exact local decision:

```sh
cat > gate.rebis <<'EOF'
(~ below (value limit) |([less] value limit)|)
(% (below 3 5) |($ 5 (^ 3))| |0|)
EOF
rebis check gate.rebis
rebis typecheck gate.rebis
rebis run gate.rebis
```

Here `|...|` selects the exact numeric plane, `[less]` compares two numbers and answers `0` or `1`, `^` negates in that plane, and `%` runs only the selected branch. `check` prints `ok`, `typecheck` prints the inferred signature for `below` and `ok (0 declared, 1 inferred; nothing fires at the top level)`, and `run` prints `2`. Change `(below 3 5)` to `(below 5 5)` and run again: it prints `0`. No model call is made.

Now add a model workflow in `review.rebis`:

```sh
cat > review.rebis <<'EOF'
(["Should we ship?"]
  "Review the code"
  "Check the tests")
EOF
rebis check review.rebis
rebis typecheck review.rebis
rebis tree '(["Should we ship?"] "Review the code" "Check the tests")'
rebis fmt review.rebis
```

The prompt in brackets is the mediator: the branches run first and feed it. `typecheck` reports at least three model calls, `tree` shows the mediator and branches, and `fmt` prints canonical source. None of these commands contacts a provider.

Execute the workflow in the interactive REPL (`rebis repl`), which keeps definitions in memory. Echo mode answers each prompt with its own text for a deterministic dry run with no model call:

```sh
printf ':echo on\n:load review.rebis\n:quit\n' | rebis repl
```

Each branch prompt is displayed, then the mediator receives both answers (output trimmed of blank lines and the repeated `INPUT:` block; `rebis>` is the prompt):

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
```

Run `rebis repl` interactively to answer each prompt yourself, then use `:stats` and `:defs` to inspect the image. To use a real model, run the same file through [Kaos](https://github.com/fmzbl-studio/kaos) with a provider configured:

```sh
kaos rebis check review.rebis
kaos rebis run --dry review.rebis
kaos rebis run review.rebis
```

## Why use Rebis?

- **Make a process repeatable.** Save an investigation, review or decision procedure in a text file. A teammate can see exactly which answers feed the next step and review changes in Git.
- **Control where inference happens.** Use local arithmetic for a threshold, evaluate only the selected branch of a decision and reserve model calls for work that needs judgment.
- **See the plan before running it.** Check syntax, inspect the tree and ask the type checker what it can establish about model calls before connecting a provider.
- **Test without paying for inference.** Supply a predictable Rust implementation of the model interface. Exercise routing, failure handling and limits locally.
- **Keep the same program across hosts.** Embed the evaluator in an application or use [Kaos](https://github.com/fmzbl-studio/kaos) for provider configuration, agent tools and visual replay.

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

Start with [prompt composition](examples/compose.rebis), then explore [numeric decisions](examples/linear.rebis) and [held programs](examples/held.rebis). Use `rebis repl` to experiment interactively. The [reference](src/reference_docs/docs/REFERENCE.md) and [standard library](src/reference_docs/docs/STD.md) cover the full language.

## Command line and REPL

| Command | What it does |
|---|---|
| `rebis "<program>"` | Evaluate a program against the record on stdin |
| `rebis check FILE` | Parse a file and report `ok` or the error |
| `rebis typecheck FILE` | Solve types and report the model-call floor |
| `rebis tree 'PROGRAM'` | Draw the execution tree |
| `rebis fmt FILE` | Print canonical source |
| `rebis run FILE` | Execute local forms without a model provider |
| `rebis repl` | Interactive image: answer prompts yourself or use `:echo`, `:load`, `:defs`, `:stats` |
| `rebis mandala FILE` | Draw the circuit with its promises and cost |

## Embed in Rust

Rebis is not currently published on crates.io (version 0.0.1, active development). The Cargo package is `rebis-lang` and the Rust import is `rebis_lang`. In an application beside a Rebis checkout, add the path dependency to your manifest:

```toml
[dependencies]
rebis-lang = { path = "../rebis" }
```

This complete host uses a deterministic test double. The program asks one question and the test checks the returned value.

```rust
use rebis_lang::{orchestrate, parse, Oracle, Record};

struct TestModel;

impl Oracle for TestModel {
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

The **record** contains evidence available to the run. The **oracle** handles model requests. Rebis performs no network I/O itself. The host decides which data enters the record, how a model selector resolves, which modules are available and where results persist.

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

The oracle has three outcomes; keep declines separate from failures so programs can handle them explicitly:

```text
  Ok(Some(text))  answered  ── the value continues through the program
  Ok(None)        declined  ── absent, not an error; the run reports it and continues or stops
  Err(message)    failed    ── a real fault, surfaced in diagnostics
```

Inspect `run.diagnostics` before accepting `run.output`, and use `try_fire` rather than `fire` when a declined request must be distinguishable from a failure. The [host guide](src/reference_docs/docs/HOSTS.md) covers routing, scopes and limits.

### Cost

The minimum number of model firings is visible from the source: **one written prompt is one firing**. It is a floor, not a bill. A number literal costs nothing, so `|(+ 19 23)|` returns `42` with zero requests.

```text
  "review this"                1 firing
  (-> A B)                     A + B            two-stage handoff
  ([M] A B)                    A + B + M        branches, then mediator
  (% C A B)                    C + one branch   the other branch never fires
  (~ name (x) body)            0 by itself      costs what its body costs per use
  (? topic)                    0                local record lookup
```

`rebis typecheck` reports a floor, not a bill. Token length, provider price, retries after a decline and generated-output length all move the final figure, so treat the count as the lower bound of model work and measure spend at the host.

## Repository layout and documentation

| Path | What it contains |
|---|---|
| `src/` | Parser, evaluator, type checker, records, CLI and REPL |
| `src/reference_docs/` | Pinned reference snapshot embedded in the crate |
| `tests/` | Deterministic conformance, guide and language suites |
| `examples/` | Runnable Rebis programs and Rust host examples |
| `docs/` | PDF sources and rendered guide/specification |
| `contrib/` | Editor and integration helpers |

| Guide | What it covers |
|---|---|
| [Language guide](src/reference_docs/docs/GUIDE.md) | Tutorial from first prompt to advanced forms |
| [Form reference](src/reference_docs/docs/REFERENCE.md) · [Specification](src/reference_docs/docs/SPEC.md) · [PDF](docs/rebis.pdf) | Every form, semantics, limits and diagnostics |
| [Standard library](src/reference_docs/docs/STD.md) · [API index](src/reference_docs/docs/STD_API.md) | Built-in orchestration and context vocabulary |
| [Host guide](src/reference_docs/docs/HOSTS.md) | Oracle, records, runtime limits and live events |
| [Agent guide](src/reference_docs/docs/AGENT_GUIDE.md) · [Types](src/reference_docs/docs/CATEGORY.md) | Practical patterns and typed contracts |

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features --locked
```

For a language change, include a small program, expected behavior, malformed inputs and tests for call order and limits. See [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) and the [changelog](CHANGELOG.md). Reference sources live in [`src/reference_docs`](src/reference_docs), and the [PDF specification](docs/rebis.pdf) and [guide](docs/guide.pdf) can be rebuilt with `python3 docs/build.py` using Pandoc and Tectonic.

## Security

Rebis performs no network I/O and stores no credentials. A host supplies model access, tools, records and persistence, and must enforce its own permissions, limits and timeouts. Review host integrations before running programs from untrusted sources and keep private prompts, traces and credentials out of public issues. See the [security policy](SECURITY.md).

## License

Rebis is free software licensed under [AGPL-3.0-or-later](LICENSE).
