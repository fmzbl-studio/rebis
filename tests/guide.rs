//! Regression test for the practical guide (`docs/guide.tex`).
//!
//! Every form printed in a `program` environment must parse, every printed
//! shell command that runs locally must succeed against the built binary,
//! and the examples the guide walks through (Echo, the typed incident
//! pipeline, and both triage paths) must behave exactly as the guide
//! promises.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use mosaic_lang::{orchestrate, parse, ModelHost, Record};

/// The guide, read at compile time so an edit cannot silently desync it
/// from the behavior it documents.
const GUIDE: &str = include_str!("../docs/guide.tex");

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

fn mosaic() -> Command {
    Command::new(env!("CARGO_BIN_EXE_mosaic"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Bodies of every `\begin{open} … \end{close}` environment, in order.
fn environments(source: &str, open: &str, close: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find(open) {
        let body = &rest[start + open.len()..];
        match body.find(close) {
            Some(end) => {
                found.push(body[..end].to_string());
                rest = &body[end + close.len()..];
            }
            None => panic!("unterminated {open} environment"),
        }
    }
    found
}

fn program_blocks() -> Vec<String> {
    environments(GUIDE, "\\begin{program}", "\\end{program}")
}

fn shell_blocks() -> Vec<String> {
    environments(GUIDE, "\\begin{shell}", "\\end{shell}")
}

/// The first word of a line after any `NAME=VALUE` assignments, honoring
/// the POSIX single quotes the guide prints.
fn first_word(line: &str) -> String {
    for word in arguments(line) {
        if word.contains('=')
            && !word.starts_with('-')
            && word.split('=').next().is_some_and(|name| {
                !name.is_empty() && name.chars().all(|c| c.is_ascii_uppercase() || c == '_')
            })
        {
            continue;
        }
        return word;
    }
    String::new()
}

/// Arguments of one printed shell line, honoring the POSIX single-quoted
/// words the guide prints (e.g. `mosaic tree '(-> "Inspect" "Explain")'`).
fn arguments(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut any_quoted = false;
    for character in line.chars() {
        match character {
            '\'' => {
                in_quotes = !in_quotes;
                any_quoted = true;
            }
            ' ' | '\t' if !in_quotes => {
                if !field.is_empty() || any_quoted {
                    fields.push(std::mem::take(&mut field));
                    any_quoted = false;
                }
            }
            other => field.push(other),
        }
    }
    if !field.is_empty() || any_quoted {
        fields.push(field);
    }
    fields
}

#[test]
fn every_printed_form_parses() {
    let blocks = program_blocks();
    assert!(blocks.len() >= 8, "guide lost its program examples");
    for block in &blocks {
        parse(block).unwrap_or_else(|error| panic!("guide form does not parse: {error}\n{block}"));
    }
}

#[test]
fn every_printed_shell_command_runs_locally() {
    let blocks = shell_blocks();
    assert!(!blocks.is_empty(), "guide lost its shell examples");
    let work = std::env::temp_dir().join(format!("mosaic-guide-{}", std::process::id()));
    fs::create_dir_all(&work).unwrap();
    let root = repo_root();
    // The guide seeds `total.mosaic` with a `printf` redirect before it runs
    // the checker; reproduce that exactly, taking the payload from the
    // printed line itself so an edit to the guide cannot desync the seed.
    let seed = shell_blocks()
        .iter()
        .flat_map(|block| block.lines())
        .find_map(|line| line.split_once("> total.mosaic").map(|(before, _)| before))
        // The payload is the second single-quoted argument: the first is
        // the printf format string `%s\n`.
        .and_then(|before| before.split('\'').nth(3))
        .map(|quoted| quoted.replace("\\n", "\n"))
        .expect("the guide seeds total.mosaic");
    fs::write(work.join("total.mosaic"), seed).unwrap();
    for block in &blocks {
        let lines: Vec<String> = block
            .lines()
            .map(|l| l.trim_start().to_string())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        // The guide also prints host transcripts (what a prompt or a run
        // looks like) inside `shell` environments. Such a block has no line
        // whose first word names one of the commands the reader types, and
        // is not executed.
        let is_transcript = !lines.iter().any(|line| {
            matches!(
                first_word(line).as_str(),
                "mosaic" | "cargo" | "fresco" | "printf"
            )
        });
        if is_transcript {
            continue;
        }
        for line in &lines {
            // Lines whose first word is none of the commands the reader
            // types are transcripts, not commands: an empty line, the
            // `printf … > total.mosaic` setup line (reproduced byte for byte
            // after the loop), `cargo` (installing the crate must not
            // replace the developer's copy from inside `cargo test`) and
            // `fresco` (needs provider configuration the guide marks
            // optional). Everything else in an executable block is output
            // or a continuation of a previous command.
            if !matches!(first_word(line).as_str(), "mosaic") {
                continue;
            }
            // The guide prints POSIX quoting for the shell; the tokenizer
            // above already removed the quotes. Commands that name
            // repository files run from the repo root (as the guide's
            // reader would), program-only commands run in the seeded
            // scratch directory.
            let words = arguments(line);
            let program: Vec<String> = words[1..].to_vec();
            let directory: &Path = if program.iter().any(|word| word.contains('/')) {
                &root
            } else {
                &work
            };
            let output = mosaic()
                .args(&program)
                .current_dir(directory)
                .stdin(Stdio::null())
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            assert!(
                output.status.success(),
                "printed command failed: {line}\n{stdout}{stderr}"
            );
        }
    }
}

#[test]
fn check_and_run_report_ok_and_42_as_printed() {
    let source = temp_source("|(+ 19 23)|\n");
    let check = mosaic().arg("check").arg(&source).output().unwrap();
    assert!(check.status.success());
    assert!(String::from_utf8_lossy(&check.stdout).contains("ok"));
    let run = mosaic().arg("run").arg(&source).output().unwrap();
    assert!(run.status.success());
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "42");
    fs::remove_file(&source).unwrap();
}

#[test]
fn echo_example_returns_the_prompt() {
    struct Echo;

    impl ModelHost for Echo {
        fn fire(&self, prompt: &str) -> Option<String> {
            Some(prompt.to_owned())
        }
    }

    let expr = parse(r#"($ "job " "17")"#).unwrap();
    let mut record = Record::from_texts::<&str>(&[]);
    let run = orchestrate(&expr, &mut record, &Echo);
    assert!(run.diagnostics.is_empty());
    assert_eq!(run.output.as_deref(), Some("job 17"));
}

/// The guide's scripted desk: answers the triage prompts deterministically
/// and records what was asked, mirroring `examples/triage.rs`.
struct Desk {
    duplicate: bool,
    requests: RefCell<Vec<String>>,
}

impl ModelHost for Desk {
    fn fire(&self, prompt: &str) -> Option<String> {
        self.requests.borrow_mut().push(prompt.to_owned());
        let answer = match prompt.lines().next()? {
            "Inspect the retry counter on job 17." => "Three retries.",
            "Check whether job 17 produced a duplicate." if self.duplicate => "Two receipts.",
            "Check whether job 17 produced a duplicate." => "No receipt log.",
            line if line.starts_with("Decide whether") => {
                if !prompt.contains("Three retries.") {
                    return None;
                }
                if prompt.contains("Two receipts.") {
                    "1"
                } else {
                    "0"
                }
            }
            "Draft a retry incident note." => "Review job 17 for duplicate delivery.",
            "List the missing evidence." => "Collect the receipt log for job 17.",
            _ => return None,
        };
        Some(answer.to_owned())
    }
}

/// The named regression: both evidence paths make exactly four host calls
/// and select the continuation the evidence supports.
#[test]
fn triage_example_passes_on_both_paths() {
    for duplicate in [true, false] {
        let source = parse(include_str!("../examples/triage.mosaic")).expect("valid example");
        let host = Desk {
            duplicate,
            requests: RefCell::default(),
        };
        let mut record = Record::from_texts::<&str>(&[]);
        let run = orchestrate(&source, &mut record, &host);
        assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
        let answer = run.output.expect("a selected branch");
        let calls = host.requests.into_inner();
        assert_eq!(calls.len(), 4, "four calls on the {duplicate} path");
        assert!(calls[2].contains("RESULT 1"));
        assert!(calls[2].contains("RESULT 2"));
        assert_eq!(answer.starts_with("Review"), duplicate);
        assert_eq!(answer.starts_with("Collect"), !duplicate);
    }
}

#[test]
fn typed_example_typechecks_and_declares_three_interfaces() {
    let source = include_str!("../examples/typed-incident.mosaic");
    parse(source).expect("the typed example parses");
    let output = mosaic()
        .arg("typecheck")
        .arg(repo_root().join("examples/typed-incident.mosaic"))
        .current_dir(repo_root())
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "typed example fails typecheck:\n{stdout}{stderr}"
    );
    assert!(stdout.contains("3 declared"), "{stdout}");
}

#[test]
fn guide_example_files_exist_and_parse() {
    for name in [
        "examples/incident.mosaic",
        "examples/triage.mosaic",
        "examples/typed-incident.mosaic",
    ] {
        let source = fs::read_to_string(repo_root().join(name))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        parse(&source).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
}

fn temp_source(contents: &str) -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("mosaic-guide-{}-{id}.mosaic", std::process::id()));
    fs::write(&path, contents).unwrap();
    path
}
