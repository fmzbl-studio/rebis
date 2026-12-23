//! Execute local Mosaic forms without network access or provider credentials.
use std::process::ExitCode;

use mosaic_lang::{orchestrate, parse, ModelHost, ModelCall, Record};

struct LocalHost;

impl ModelHost for LocalHost {
    fn fire(&self, _prompt: &str) -> Option<String> {
        None
    }

    fn try_fire_call(&self, _request: ModelCall<'_>) -> Result<Option<String>, String> {
        Err("mosaic run evaluates local forms only. Use a model host such as fresco mosaic run for prompts.".into())
    }
}

pub fn run_cmd(path: &str) -> ExitCode {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("mosaic: could not read {path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let expr = match parse(&source) {
        Ok(expr) => expr,
        Err(error) => {
            eprintln!("mosaic: {error}");
            return ExitCode::FAILURE;
        }
    };
    let host = LocalHost;
    let run = orchestrate(&expr, &mut Record::from_texts::<&str>(&[]), &host);
    for diagnostic in &run.diagnostics {
        eprintln!("mosaic: {diagnostic:?}");
    }
    match &run.output {
        Some(output) => {
            println!("{output}");
            if run.diagnostics.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        None => ExitCode::FAILURE,
    }
}
