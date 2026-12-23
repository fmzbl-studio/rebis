//! The smallest host: run a parsed program through an ModelHost that echoes its prompt.
use mosaic_lang::{orchestrate, parse, ModelHost, Record};

struct Echo;
impl ModelHost for Echo {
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
