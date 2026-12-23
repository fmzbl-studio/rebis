//! The `mosaic` command: evaluate, visualize, check, and format programs.
//!
//! The record is read from stdin when piped: `cat notes.txt | mosaic "<program>"`.
//! Without a record, expressions still parse and evaluate against emptiness
//! (scores degrade honestly; nothing crashes).

mod run;

use std::io::{IsTerminal, Read};
use std::process::ExitCode;

use mosaic_lang::{
    format, parse, resolve_modules, tree, tree_scored, ModuleName, ModuleResolver, Record,
    MOSAIC_NAME,
};

/// Resolves `(# module)` against `MOSAIC_COLLECTION_PATH`, exactly the way
/// fresco's own collection resolver does (`<root>/<module/path>.mosaic`), so
/// `mosaic check`/`mosaic typecheck` run standalone see the same multi-file
/// program a real `fresco mosaic run` would — a signature declared in an
/// imported module is not a promise this binary can see at all otherwise.
///
/// Read-only and best-effort: an unset `MOSAIC_COLLECTION_PATH`, or a module
/// this root does not contain, answers `None` — the same "nothing here"
/// [`ModuleResolver::resolve`] already means for a host with no modules —
/// rather than treating either as an error.
struct CollectionResolver {
    root: Option<std::path::PathBuf>,
}

impl CollectionResolver {
    fn from_env() -> Self {
        Self {
            root: std::env::var_os("MOSAIC_COLLECTION_PATH").map(std::path::PathBuf::from),
        }
    }
}

impl ModuleResolver for CollectionResolver {
    fn resolve(&self, module: &ModuleName) -> Result<Option<String>, String> {
        let Some(root) = &self.root else {
            return Ok(None);
        };
        let mut path = root.join(module.to_string());
        path.set_extension("mosaic");
        match std::fs::read_to_string(&path) {
            Ok(source) => Ok(Some(source)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }

    /// A module's modification time, so an image recompiles a file that was
    /// edited while it was running (`mosaic repl`).
    fn fingerprint(&self, module: &ModuleName) -> u64 {
        let Some(root) = &self.root else {
            return 0;
        };
        let mut path = root.join(module.to_string());
        path.set_extension("mosaic");
        std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |at| (at.as_secs() << 30) ^ u64::from(at.subsec_nanos()))
    }
}

const USAGE: &str = "\
Mosaic program tools

usage:
  mosaic \"<program>\"          evaluate against the record on stdin
  mosaic tree \"<program>\"     draw the Mosaic tree (scored when stdin is piped)
  mosaic check <file>         parse a .mosaic file, report ok or the error
  mosaic typecheck <file>     solve every type and cost; report them, or every mismatch
  mosaic repl                 a live image: define, redefine and run forms as you type
  mosaic run <file>           execute local forms without a model provider
  mosaic canvas <file>       draw the circuit with each promise and its price on it
  mosaic fmt <file>           print the canonical form of a .mosaic file

Selected forms
  module import := '(' '#' module ')'
  (-> a b)    evaluate a, then pass its answer to b
  (<- b a)    the same pipeline written in reverse
  expr expr  top-level forms share one program scope; no outer group required
  (/ model e) route every model call in e through a host-defined selector
  (: level e) think at low/medium/high/max over e; `<->` keeps the reasoning, `>-<` closes it
  ([m] a b)  run branches a and b, then execute mediator m
  (~ f (x) body)  define function f with lexical parameter x (its variables)
  (# module) import a host-resolved definition-only module
  ($ a b)    compose one string from the inert text of a and b, then fire it
  (& p body) receive external input as p, then run body; a host may block until it arrives
  ?< q <r>> select charged context trees; nested r refines q without model calls
  (?~ q)     render legacy context-search excerpts without model calls
  (</> a)    close: answer a and end the enclosing {} space, or the run; nothing after it runs
  (%? a b)   rescue: a, or b given a's failure as INPUT when a answered nothing
  (?# t)     items: the numbered/bulleted lines of t as a list of held text; fires nothing
  `(f ,n)    quasiquote: syntax whose ,n holes are filled where it runs; '\"text\" is held text
  (^ expr)   invert syntax orientation: recursively exchange -> and <-
  (-> a b)   flow a into b: the part of b that a explains
  (<- a b)   refine a by b: the part of a that b explains
  (a b)      compose

example:
  printf 'late commits\\nshort sleep on friday\\n' | mosaic \"([\\\"Summarize the evidence\\\"] \\\"commits\\\" \\\"sleep\\\")\"";

fn stdin_record() -> Option<Record> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    let mut text = String::new();
    stdin.lock().read_to_string(&mut text).ok()?;
    Some(Record::from_texts(&[text]))
}

fn eval_cmd(src: &str) -> ExitCode {
    let expr = match parse(src) {
        Ok(expr) => expr,
        Err(error) => {
            eprintln!("mosaic: {error}");
            return ExitCode::FAILURE;
        }
    };
    let record = stdin_record().unwrap_or_else(|| Record::from_texts::<&str>(&[]));
    let concept = mosaic_lang::eval(&expr, &record);
    println!("score    {:.3}", concept.score);
    println!(
        "terms    {}",
        concept.terms.iter().cloned().collect::<Vec<_>>().join(" ")
    );
    println!("evidence {} line(s)", concept.evidence.len());
    ExitCode::SUCCESS
}

fn tree_cmd(src: &str) -> ExitCode {
    let expr = match parse(src) {
        Ok(expr) => expr,
        Err(error) => {
            eprintln!("mosaic: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("{MOSAIC_NAME}");
    match stdin_record() {
        Some(record) => print!("{}", tree_scored(&expr, &record)),
        None => print!("{}", tree(&expr)),
    }
    ExitCode::SUCCESS
}

fn read_file(path: &str) -> Result<String, ExitCode> {
    std::fs::read_to_string(path).map_err(|error| {
        eprintln!("mosaic: could not read {path}: {error}");
        ExitCode::FAILURE
    })
}

fn check_cmd(path: &str) -> ExitCode {
    let source = match read_file(path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    match parse(&source) {
        Ok(_) => {
            println!("ok");
            ExitCode::SUCCESS
        }
        Err(error) => {
            match error.offset {
                Some(offset) => eprintln!("mosaic: {error} (byte {offset})"),
                None => eprintln!("mosaic: {error}"),
            }
            ExitCode::FAILURE
        }
    }
}

fn typecheck_cmd(path: &str) -> ExitCode {
    let source = match read_file(path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    let expr = match parse(&source) {
        Ok(expr) => expr,
        Err(error) => {
            eprintln!("mosaic: {error}");
            return ExitCode::FAILURE;
        }
    };
    let resolver = CollectionResolver::from_env();
    let merged = resolve_modules(&expr, &resolver);
    let solved = mosaic_lang::solve(&merged);
    if !solved.diagnostics.is_empty() {
        for diagnostic in &solved.diagnostics {
            eprintln!("mosaic: {}", diagnostic.message);
        }
        return ExitCode::FAILURE;
    }
    // Print what was actually worked out, not merely that nothing was
    // wrong: an inference engine's most useful output is the signature it
    // solved on its own, and a cost floor is worth seeing before spending
    // it. `?` marks a type inferred rather than declared.
    // The cost floor is worth printing whether or not anything was declared:
    // a program with no signatures at all still has a price, and that price
    // is the one thing about it that can be known before it is paid.
    let floor = solved.program_cost.fires;
    let weight = solved.program_cost.weight;
    let plural = if floor == 1 { "" } else { "s" };
    let spend = if floor == 0 {
        "nothing fires at the top level".to_string()
    } else if weight == floor {
        format!("fires at least {floor} model call{plural}")
    } else {
        format!("fires at least {floor} model call{plural}, weight {weight}")
    };
    if solved.types.is_empty() {
        println!(
            "ok ({spend}; declare a signature with `(_ f A B)` to check one — \
             see docs/CATEGORY.md)"
        );
        return ExitCode::SUCCESS;
    }
    let declared = solved.declared.len();
    let inferred = solved.types.len() - declared;
    for name in solved.types.keys() {
        if let Some(label) = solved.label(name) {
            println!("  {label}");
        }
    }
    println!("ok ({declared} declared, {inferred} inferred; {spend})");
    ExitCode::SUCCESS
}

/// Draw the program as the Mosaic circuit, annotated with what the type
/// checker solved: each macro's type and the model calls it provably
/// spends, and the whole program's own floor.
fn canvas_cmd(path: &str) -> ExitCode {
    let source = match read_file(path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    let expr = match parse(&source) {
        Ok(expr) => expr,
        Err(error) => {
            eprintln!("mosaic: {error}");
            return ExitCode::FAILURE;
        }
    };
    let resolver = CollectionResolver::from_env();
    let merged = resolve_modules(&expr, &resolver);
    let solved = mosaic_lang::solve(&merged);
    print!("{}", mosaic_lang::canvas_typed(&expr, &solved));
    for diagnostic in &solved.diagnostics {
        eprintln!("mosaic: {}", diagnostic.message);
    }
    if solved.diagnostics.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn fmt_cmd(path: &str) -> ExitCode {
    let source = match read_file(path) {
        Ok(source) => source,
        Err(code) => return code,
    };
    match parse(&source) {
        Ok(expr) => {
            println!("{}", format(&expr));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("mosaic: {error}");
            ExitCode::FAILURE
        }
    }
}

mod repl;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
        [one] if one == "-h" || one == "--help" || one == "help" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        [cmd, rest @ ..] if cmd == "tree" && !rest.is_empty() => tree_cmd(&rest.join(" ")),
        [cmd, path] if cmd == "check" => check_cmd(path),
        [cmd, path] if cmd == "typecheck" => typecheck_cmd(path),
        [cmd, path] if cmd == "canvas" => canvas_cmd(path),
        [cmd, path] if cmd == "fmt" => fmt_cmd(path),
        [cmd] if cmd == "repl" => repl::run(),
        [cmd, path] if cmd == "run" => run::run_cmd(path),
        rest => eval_cmd(&rest.join(" ")),
    }
}
