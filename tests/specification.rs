//! Executable cases from the typeset specification.
use rebis_lang::{orchestrate, parse, Oracle, Record};
use std::sync::Mutex;

#[derive(Default)]
struct Echo(Mutex<Vec<String>>);

impl Oracle for Echo {
    fn fire(&self, prompt: &str) -> Option<String> {
        self.0.lock().unwrap().push(prompt.to_owned());
        Some(prompt.to_owned())
    }
}

#[test]
fn published_examples_match_their_call_counts() {
    let cases = include_str!("../docs/rebis.tex")
        .split_once(r"\subsection{Conformance examples}")
        .unwrap()
        .1
        .split_once(r"\begin{verbatim}")
        .unwrap()
        .1
        .split_once(r"\end{verbatim}")
        .unwrap()
        .0
        .trim()
        .lines()
        .collect::<Vec<_>>();
    assert_eq!(cases.len(), 4);
    for (i, (source, expected)) in cases.into_iter().zip([0, 1, 2, 1]).enumerate() {
        let oracle = Echo::default();
        let mut record = Record::from_texts::<&str>(&[]);
        let run = orchestrate(&parse(source).unwrap(), &mut record, &oracle);
        assert!(
            run.diagnostics.is_empty(),
            "{source}: {:?}",
            run.diagnostics
        );
        let calls = oracle.0.into_inner().unwrap();
        assert_eq!(calls.len(), expected, "{source}");
        match i {
            0 => assert_eq!(run.output.as_deref(), Some("42")),
            1 => assert_eq!(calls, ["ab"]),
            2 => {
                assert_eq!(calls[0], "First");
                assert!(calls[1].starts_with("Second"));
            }
            _ => assert_eq!(calls, ["Ping"]),
        }
    }
    assert!(parse("(").is_err());
}
