//! The smallest host: run a parsed program through an Oracle that echoes its prompt.
use rebis_lang::{orchestrate, parse, Oracle, Record};

struct Echo;
impl Oracle for Echo {
    fn fire(&self, prompt: &str) -> Option<String> {
        Some(prompt.to_owned())
    }
}

fn main() {
    let expr = parse(r#"($ "job " "17")"#).unwrap();
    let mut record = Record::from_texts::<&str>(&[]);
    let run = orchestrate(&expr, &mut record, &Echo);
    assert!(run.diagnostics.is_empty());
    assert_eq!(run.output.as_deref(), Some("job 17"));
}
