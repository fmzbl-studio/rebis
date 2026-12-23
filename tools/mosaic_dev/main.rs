//! `mosaic-dev` — dependency-free maintenance tool for the Mosaic repository.
//!
//! The language crate enables pedantic lints for the interpreter; this small
//! development binary ports existing maintenance scripts verbatim, so its
//! lint allowances stay local to the tool.
#![allow(clippy::all, clippy::pedantic)]
//!
//! Subcommands replace the former Python helpers:
//!   doc-check [all|links|anchors|commands]  documentation gate
//!   build-docs                             render docs/mosaic.pdf and guide.pdf
//!   pdf-check                              guide render + overfull-box gate
//!   digests                                embedded reference digest audit
//!   vendor FRESCO [--check]                  sync the host bundle into Fresco
//!   fixtures-check [DIR]                   validate portable fixtures offline
//!   paper-build KIND [OUT]                 assemble a Markdown paper
//!   paper-render KIND [OUT]                render a paper/presentation PDF
//!   paper-check-listings                   parser-check paper listings

mod digests;
mod doc_check;
mod docs;
mod fixtures;
mod json;
mod paper;
mod vendor;

use std::{path::PathBuf, process::ExitCode};

/// Repository root captured at build time so the tool works from any cwd.
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn usage() -> &'static str {
    "mosaic-dev — dependency-free maintenance tool for Mosaic\n\n\
     commands:\n  \
     doc-check [all|links|anchors|commands]   documentation links/anchors/commands\n  \
     build-docs                               render docs/mosaic.pdf and docs/guide.pdf\n  \
     pdf-check                                render guide.tex and reject overfull boxes\n  \
     digests                                  audit embedded reference digests\n  \
     vendor FRESCO [--check]                    sync the Mosaic bundle into a Fresco checkout\n  \
     fixtures-check [DIR]                     validate release-review fixtures offline\n  \
     paper-build KIND [OUT]                   build examples|systems|category paper HTML\n  \
     paper-render KIND [OUT]                  render paper|examples|systems|category|presentation PDF\n  \
     paper-check-listings                     parse-check fenced Mosaic paper listings\n  \
     help                                     show this help"
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest) = args
        .split_first()
        .map(|(first, rest)| (first.as_str(), rest))
        .unwrap_or(("help", &[][..]));
    let result = match command {
        "doc-check" | "doc" => doc_check::run(rest),
        "build-docs" => docs::build_docs(),
        "pdf-check" => docs::pdf_check(),
        "digests" => digests::run(rest),
        "vendor" => vendor::run(rest),
        "fixtures-check" => fixtures::run(rest),
        "paper-build" => paper::build_paper(rest),
        "paper-render" => paper::render(rest),
        "paper-check-listings" => paper::check_listings(rest),
        "help" | "-h" | "--help" => {
            println!("{}", usage());
            Ok(0)
        }
        other => {
            eprintln!("mosaic-dev: unknown command {other:?}; try `mosaic-dev help`");
            Ok(2)
        }
    };
    match result {
        Ok(code) => ExitCode::from(code as u8),
        Err(error) => {
            eprintln!("mosaic-dev: {error}");
            ExitCode::from(1)
        }
    }
}
