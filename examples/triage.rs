//! A deterministic host for the practical guide. No network or credentials.
use mosaic_lang::{orchestrate, parse, ModelHost, Record};
use std::cell::RefCell;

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

fn triage(duplicate: bool) -> (String, Vec<String>) {
    let host = Desk {
        duplicate,
        requests: RefCell::default(),
    };
    let source = parse(include_str!("triage.mosaic")).expect("valid example");
    let mut record = Record::from_texts::<&str>(&[]);
    let run = orchestrate(&source, &mut record, &host);
    assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
    (
        run.output.expect("a selected branch"),
        host.requests.into_inner(),
    )
}

fn main() {
    for duplicate in [true, false] {
        let (answer, calls) = triage(duplicate);
        println!("{} calls | {answer}", calls.len());
    }
}

#[test]
fn evidence_selects_one_continuation() {
    for duplicate in [true, false] {
        let (answer, calls) = triage(duplicate);
        assert_eq!(calls.len(), 4);
        assert!(calls[2].contains("RESULT 1"));
        assert!(calls[2].contains("RESULT 2"));
        assert_eq!(answer.starts_with("Review"), duplicate);
        assert_eq!(answer.starts_with("Collect"), !duplicate);
    }
}
