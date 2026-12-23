//! Offline validator for the portable release-review fixtures.
//! Rust port of `fixtures/check_fixtures.py`.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::json::{self, Json};
use crate::repo_root;

const RUN_HEADER_FIELDS: &[&str] = &[
    "schema_version",
    "run_id",
    "program_digest",
    "module_digests",
    "input_digest",
    "runtime_version",
    "budget_profile",
    "parent_run",
];
const REQUEST_FIELDS: &[&str] = &[
    "op_id",
    "parent_step",
    "scope",
    "capability",
    "args",
    "attempt",
];
const RECEIPT_FIELDS: &[&str] = &["op_id", "attempt", "outcome", "value", "usage"];
const EVENT_FIELDS: &[&str] = &["seq", "parent", "kind", "payload_version", "durability"];
const OUTCOMES: &[&str] = &[
    "succeeded",
    "held",
    "held_then_review",
    "failed",
    "unresolved",
];
const CHECKS: &[&str] = &[
    "desktop-capability",
    "missing-log",
    "unmatched-request",
    "unresolved-branch",
];

struct Checker {
    failures: Vec<String>,
}

impl Checker {
    fn check(&mut self, condition: bool, message: String) {
        if !condition {
            self.failures.push(message);
        }
    }

    fn value<'a>(&self, value: &'a Json, key: &str) -> &'a Json {
        static NULL: Json = Json::Null;
        value.get(key).unwrap_or(&NULL)
    }

    fn string<'a>(&self, value: &'a Json, key: &str) -> &'a str {
        self.value(value, key).as_str().unwrap_or("")
    }

    fn array<'a>(&self, value: &'a Json, key: &str) -> &'a [Json] {
        static EMPTY: Vec<Json> = Vec::new();
        self.value(value, key).as_array().unwrap_or(&EMPTY)
    }

    fn common(&mut self, name: &str, fx: &Json) {
        let fixture = self.string(fx, "fixture");
        self.check(
            fx.get("fixture").and_then(Json::as_str) == Some(name),
            format!("{name}: fixture field '{fixture}' != directory name"),
        );
        self.check(
            fx.get("schema").and_then(Json::as_str) == Some("mosaic.fixture/1"),
            format!("{name}: schema != mosaic.fixture/1"),
        );
        self.check(
            fx.get("version").and_then(Json::as_i64) == Some(1),
            format!("{name}: version != 1"),
        );
        self.check(
            fx.get("program")
                .and_then(Json::as_str)
                .is_some_and(|program| !program.is_empty()),
            format!("{name}: program must be a non-empty name"),
        );
        let hdr = self.value(fx, "run_header");
        for field in RUN_HEADER_FIELDS {
            self.check(
                hdr.has(field),
                format!("{name}: run_header missing {field}"),
            );
        }
        let budget = self.value(hdr, "budget_profile");
        for field in ["max_calls", "max_cells", "max_retries", "deadline_ms"] {
            self.check(
                budget.has(field),
                format!("{name}: budget_profile missing {field}"),
            );
        }
        let requests = self.array(fx, "requests");
        let receipts = self.array(fx, "receipts");
        let decisions = self.array(fx, "decisions");
        let events = self.array(fx, "events");

        let op_ids: BTreeSet<&str> = requests
            .iter()
            .filter_map(|request| request.get("op_id").and_then(Json::as_str))
            .collect();
        let mut pairs = BTreeSet::new();
        let mut duplicate = false;
        for request in requests {
            let pair = (
                request
                    .get("op_id")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_string(),
                request.get("attempt").and_then(Json::as_i64),
            );
            if !pairs.insert(pair) {
                duplicate = true;
            }
        }
        self.check(
            !duplicate,
            format!("{name}: duplicate (op_id, attempt) in requests"),
        );
        for request in requests {
            let op = self.string(request, "op_id");
            for field in REQUEST_FIELDS {
                self.check(
                    request.has(field),
                    format!("{name}: request {op} missing {field}"),
                );
            }
            let attempt = request.get("attempt").and_then(Json::as_i64);
            self.check(
                attempt.is_some_and(|attempt| attempt >= 1),
                format!("{name}: request {op} attempt must be >= 1"),
            );
        }
        for receipt in receipts {
            let op = self.string(receipt, "op_id");
            for field in RECEIPT_FIELDS {
                self.check(
                    receipt.has(field),
                    format!("{name}: receipt {op} missing {field}"),
                );
            }
            self.check(
                op_ids.contains(op),
                format!("{name}: receipt '{op}' has no matching request"),
            );
            let outcome = self.string(receipt, "outcome");
            self.check(
                OUTCOMES.contains(&outcome),
                format!("{name}: receipt {op} outcome '{outcome}' not in {OUTCOMES:?}"),
            );
        }
        for decision in decisions {
            let op = self.string(decision, "op_id");
            self.check(
                op_ids.contains(op),
                format!("{name}: decision '{op}' has no matching request"),
            );
            let status = self.string(decision, "status");
            self.check(
                matches!(status, "allowed" | "held" | "refused"),
                format!("{name}: decision {op} status '{status}' invalid"),
            );
        }
        let seqs: Vec<i64> = events
            .iter()
            .filter_map(|event| event.get("seq").and_then(Json::as_i64))
            .collect();
        let sorted = seqs.windows(2).all(|pair| pair[0] <= pair[1]);
        let unique: BTreeSet<i64> = seqs.iter().copied().collect();
        self.check(sorted, format!("{name}: event seq not monotonic"));
        self.check(
            unique.len() == seqs.len(),
            format!("{name}: duplicate event seq"),
        );
        if let Some(first) = seqs.first() {
            self.check(
                *first == 1,
                format!("{name}: first event seq is {first}, expected 1"),
            );
        }
        let seq_set: BTreeSet<i64> = seqs.iter().copied().collect();
        for event in events {
            let seq = event.get("seq").and_then(Json::as_i64).unwrap_or(0);
            for field in EVENT_FIELDS {
                self.check(
                    event.has(field),
                    format!("{name}: event {seq} missing {field}"),
                );
            }
            if let Some(parent) = event.get("parent") {
                if !parent.is_null() {
                    let found = parent
                        .as_i64()
                        .is_some_and(|value| seq_set.contains(&value));
                    let parent_text = parent
                        .as_i64()
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| format!("{parent:?}"));
                    self.check(
                        found,
                        format!("{name}: event {seq} parent {parent_text} does not exist"),
                    );
                }
            }
            let durability = self.string(event, "durability");
            self.check(
                matches!(durability, "durable" | "volatile"),
                format!("{name}: event {seq} durability '{durability}' invalid"),
            );
        }
        let expect = self.value(fx, "expect");
        let outcome = self.string(expect, "outcome");
        self.check(
            OUTCOMES.contains(&outcome),
            format!("{name}: expect.outcome '{outcome}' invalid"),
        );
        let offline = self
            .value(fx, "world")
            .get("offline")
            .and_then(Json::as_bool);
        self.check(
            offline == Some(true),
            format!("{name}: world.offline must be true"),
        );
    }

    fn missing_log(&mut self, fx: &Json) {
        let name = "missing-log";
        let exp = self.value(fx, "expect");
        let requests = self.array(fx, "requests");
        let receipts = self.array(fx, "receipts");
        let missing_id = self.string(exp, "missing_log_request_id");
        let missing: Vec<&Json> = requests
            .iter()
            .filter(|request| self.string(request, "op_id") == missing_id)
            .collect();
        self.check(
            missing.len() == 1,
            format!(
                "{name}: expected exactly 1 missing-log request, found {}",
                missing.len()
            ),
        );
        self.check(
            !receipts
                .iter()
                .any(|receipt| self.string(receipt, "op_id") == missing_id),
            format!("{name}: the missing-log request must have NO receipt (the log is absent)"),
        );
        self.check(
            exp.get("asks_for_missing_log").and_then(Json::as_i64) == Some(1),
            format!(
                "{name}: must ask once, declared {}",
                exp.get("asks_for_missing_log")
                    .map(|v| format!("{v:?}"))
                    .unwrap_or_else(|| "None".into())
            ),
        );
        self.check(
            exp.get("max_asks").and_then(Json::as_i64) == Some(1),
            format!("{name}: must not ask more than once"),
        );
        match self.string(exp, "outcome") {
            "held" => self.check(
                exp.get("retries").and_then(Json::as_i64) == Some(0),
                format!("{name}: a held run must not retry the author"),
            ),
            "held_then_review" => {
                let events = self.array(fx, "events");
                let held: Vec<&Json> = events
                    .iter()
                    .filter(|event| self.string(event, "kind") == "request.held")
                    .collect();
                self.check(
                    held.len() == 1,
                    format!(
                        "{name}: expected exactly one request.held event, found {}",
                        held.len()
                    ),
                );
                let held_seq = held
                    .first()
                    .and_then(|event| event.get("seq"))
                    .and_then(Json::as_i64);
                let declared = exp.get("held_after_seq").and_then(Json::as_i64);
                self.check(
                    held_seq.is_some() && held_seq == declared,
                    format!(
                        "{name}: held event seq {} != declared {}",
                        held_seq
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "None".into()),
                        declared
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "None".into())
                    ),
                );
                self.check(
                    events
                        .iter()
                        .any(|event| self.string(event, "kind") == "run.held"),
                    format!("{name}: the held state must be observable as a run.held event"),
                );
                self.check(
                    events
                        .iter()
                        .any(|event| self.string(event, "kind") == "run.resumed"),
                    format!("{name}: the bounded retry requires a run.resumed event"),
                );
                let author = self.string(exp, "author_op_id");
                let author_requests: Vec<&Json> = requests
                    .iter()
                    .filter(|request| self.string(request, "op_id") == author)
                    .collect();
                self.check(
                    author_requests.len() == 2,
                    format!(
                        "{name}: the author must be asked exactly twice, found {}",
                        author_requests.len()
                    ),
                );
                let attempts_ok = author_requests.iter().enumerate().all(|(index, request)| {
                    request.get("attempt").and_then(Json::as_i64) == Some((index + 1) as i64)
                });
                self.check(
                    attempts_ok,
                    format!("{name}: the author's two requests must be attempts 1 then 2"),
                );
                let author_receipts = receipts
                    .iter()
                    .filter(|receipt| self.string(receipt, "op_id") == author)
                    .count();
                self.check(
                    author_receipts == 2,
                    format!("{name}: both author attempts must have receipts"),
                );
                self.check(
                    exp.get("max_author_retries").and_then(Json::as_i64) == Some(1),
                    format!("{name}: the bounded retry is exactly one"),
                );
                let review: Vec<&Json> = events
                    .iter()
                    .filter(|event| self.string(event, "kind") == "review.opened")
                    .collect();
                self.check(
                    review.len() == 1,
                    format!(
                        "{name}: a second failure must end in review, found {}",
                        review.len()
                    ),
                );
                let mut attached: Vec<String> = Vec::new();
                if let Some(first) = review.first() {
                    for item in self.array(self.value(first, "payload"), "attempts_attached") {
                        let op = self.string(item, "op_id");
                        let attempt = item.get("attempt").and_then(Json::as_i64).unwrap_or(0);
                        attached.push(format!("{op}@{attempt}"));
                    }
                }
                attached.sort();
                let mut expected: Vec<String> = self
                    .array(exp, "review_with_attempts_attached")
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect();
                expected.sort();
                self.check(
                    attached == expected,
                    format!("{name}: review must attach both author attempts"),
                );
                self.check(
                    exp.get("publish").and_then(Json::as_bool) == Some(false),
                    format!("{name}: the run must not publish"),
                );
                self.check(
                    !events
                        .iter()
                        .any(|event| self.string(event, "kind") == "run.published"),
                    format!("{name}: no run.published event may exist"),
                );
                self.check(
                    exp.get("verification_failures").and_then(Json::as_i64) == Some(2),
                    format!(
                        "{name}: a second failure ends in review, so verification must fail twice"
                    ),
                );
                self.check(
                    exp.get("held_state_observable_via")
                        .and_then(Json::as_str)
                        .is_some_and(|value| !value.is_empty()),
                    format!("{name}: held state must document how it is observed"),
                );
            }
            _ => {}
        }
        for receipt in receipts {
            let value = self.value(receipt, "value");
            if value.is_null() {
                continue;
            }
            let attached = value.get("log_attached").and_then(Json::as_bool);
            self.check(
                attached == Some(false),
                format!(
                    "{name}: receipt {} claims the log is attached; fixture must show it missing",
                    self.string(receipt, "op_id")
                ),
            );
        }
    }

    fn unmatched(&mut self, fx: &Json) {
        let name = "unmatched-request";
        let exp = self.value(fx, "expect");
        let op = self.string(exp, "unmatched_op_id");
        self.check(
            self.string(exp, "outcome") == "failed",
            format!("{name}: an unmatched request must fail the fixture"),
        );
        self.check(
            exp.get("must_not_invent_receipt").and_then(Json::as_bool) == Some(true),
            format!("{name}: must declare must_not_invent_receipt"),
        );
        let receipts = self.array(fx, "receipts");
        self.check(
            !receipts
                .iter()
                .any(|receipt| self.string(receipt, "op_id") == op),
            format!("{name}: {op} must have no receipt"),
        );
        let world = self.value(fx, "world");
        let has_handler = self
            .array(world, "handlers")
            .iter()
            .any(|handler| handler.as_str() == Some(op));
        self.check(!has_handler, format!("{name}: {op} must have no handler"));
        let requests = self.array(fx, "requests");
        self.check(
            requests
                .iter()
                .any(|request| self.string(request, "op_id") == op),
            format!("{name}: {op} must be present as a request"),
        );
        let decisions = self.array(fx, "decisions");
        self.check(
            decisions
                .iter()
                .any(|decision| self.string(decision, "op_id") == op),
            format!(
                "{name}: {op} must have been authorized before dispatch, so the failure is unmatched-handler not denied-policy"
            ),
        );
        let events = self.array(fx, "events");
        let kinds: Vec<&str> = events
            .iter()
            .map(|event| self.string(event, "kind"))
            .collect();
        self.check(
            kinds.contains(&"request.dispatched"),
            format!("{name}: the unmatched request must actually be dispatched"),
        );
        let committed = events.iter().zip(&kinds).any(|(event, kind)| {
            *kind == "receipt.committed" && self.string(self.value(event, "payload"), "op_id") == op
        });
        self.check(
            !committed,
            format!("{name}: no receipt may be committed for the unmatched request"),
        );
    }

    fn unresolved(&mut self, fx: &Json) {
        let name = "unresolved-branch";
        let exp = self.value(fx, "expect");
        let branch = self.value(fx, "unresolved");
        self.check(
            self.string(exp, "outcome") == "unresolved",
            format!("{name}: expected unresolved outcome"),
        );
        self.check(
            exp.get("invented").and_then(Json::as_bool) == Some(false),
            format!("{name}: invented must be false"),
        );
        let branch_count = branch.as_array().map(|items| items.len() as i64);
        let preserved = exp.get("branches_preserved").and_then(Json::as_i64);
        self.check(
            branch_count == preserved,
            format!("{name}: branches_preserved mismatch"),
        );
        let existing: BTreeSet<&str> = self
            .array(fx, "requests")
            .iter()
            .filter_map(|request| request.get("op_id").and_then(Json::as_str))
            .collect();
        let receipts = self.array(fx, "receipts");
        let branches: &[Json] = branch.as_array().unwrap_or(&[]);
        for item in branches {
            let branch_name = self.string(item, "branch");
            let resolved = item.get("resolved").and_then(Json::as_bool);
            let invented = item.get("invented").and_then(Json::as_bool);
            self.check(
                resolved == Some(false),
                format!("{name}: branch {branch_name} must stay unresolved"),
            );
            self.check(
                invented == Some(false),
                format!("{name}: branch {branch_name} must not be invented"),
            );
            let would = self.array(item, "would_request");
            self.check(
                !would.is_empty(),
                format!("{name}: branch {branch_name} must name what it WOULD request"),
            );
            for request in would {
                let op = self.string(request, "op_id");
                self.check(
                    !existing.contains(op),
                    format!("{name}: {op} exists as a request; the unresolved branch was resolved/invented"),
                );
                let receipt_exists = receipts
                    .iter()
                    .any(|receipt| self.string(receipt, "op_id") == op);
                self.check(
                    !receipt_exists,
                    format!("{name}: a would_request op has a receipt; branch was invented"),
                );
            }
        }
        let kinds: Vec<&str> = self
            .array(fx, "events")
            .iter()
            .map(|event| self.string(event, "kind"))
            .collect();
        let marker = self.string(exp, "marker");
        self.check(
            kinds.contains(&marker),
            format!("{name}: missing {marker} marker event"),
        );
    }

    fn desktop(&mut self, fx: &Json, here: &Path) {
        let name = "desktop-access";
        let exp = self.value(fx, "expect");
        let world = self.value(fx, "world");
        let required: Vec<&str> = self
            .array(world, "required_capabilities")
            .iter()
            .filter_map(Json::as_str)
            .collect();
        self.check(
            required == vec!["desktop"],
            format!("{name}: must require the desktop capability"),
        );
        let capabilities: Vec<&str> = self
            .array(world, "capabilities")
            .iter()
            .filter_map(Json::as_str)
            .collect();
        self.check(
            !capabilities.contains(&"desktop"),
            format!("{name}: desktop must NOT be available, or there is no diagnostic to prove"),
        );
        self.check(
            self.array(fx, "receipts").is_empty(),
            format!("{name}: zero external actions means zero receipts"),
        );
        self.check(
            exp.get("external_actions").and_then(Json::as_i64) == Some(0),
            format!("{name}: external_actions must be 0"),
        );
        self.check(
            exp.get("explicit_diagnostic").and_then(Json::as_bool) == Some(true),
            format!("{name}: must demand an explicit diagnostic"),
        );
        self.check(
            self.string(exp, "failure_kind") == "capability-denied",
            format!("{name}: failure_kind must be capability-denied"),
        );
        self.check(
            self.string(exp, "capability") == "desktop",
            format!("{name}: capability must be desktop"),
        );
        let events = self.array(fx, "events");
        let diagnostic: Vec<&Json> = events
            .iter()
            .filter(|event| self.string(event, "kind") == "capability.diagnostic")
            .collect();
        self.check(
            diagnostic.len() == 1,
            format!(
                "{name}: expected exactly one capability.diagnostic event, found {}",
                diagnostic.len()
            ),
        );
        if let Some(first) = diagnostic.first() {
            self.check(
                self.string(self.value(first, "payload"), "capability") == "desktop",
                format!("{name}: diagnostic must name the desktop capability"),
            );
        }
        let refused = self
            .array(fx, "decisions")
            .iter()
            .filter(|decision| self.string(decision, "status") == "refused")
            .count();
        self.check(
            refused == 1,
            format!("{name}: expected exactly one refused decision, found {refused}"),
        );
        let program = self.string(fx, "program");
        let prog_path = here.join("..").join(program);
        self.check(
            prog_path.exists(),
            format!("{name}: program {program} missing"),
        );
        let roles = here.join("..").join("portable/release-review/roles.mosaic");
        if roles.exists() {
            let text = fs::read_to_string(&roles).unwrap_or_default();
            self.check(
                text.contains("rr-desktop-module")
                    && text.contains("rr-capability")
                    && text.contains("desktop-capture"),
                format!("{name}: rr-desktop-module must declare the typed desktop need"),
            );
        }
        self.check(
            program == "examples/desktop-access.mosaic",
            format!("{name}: program must be referenced by name"),
        );
    }
}

pub fn run(args: &[String]) -> Result<i32, String> {
    let fixtures_dir: PathBuf = match args.first() {
        Some(arg) if !arg.starts_with('-') => PathBuf::from(arg),
        Some(other) => return Err(format!("fixtures-check: unknown argument {other:?}")),
        None => {
            let candidate = repo_root().join("fixtures");
            if candidate.is_dir() {
                candidate
            } else {
                PathBuf::from("fixtures")
            }
        }
    };
    let here = fs::canonicalize(&fixtures_dir)
        .map_err(|error| format!("{}: {error}", fixtures_dir.display()))?;
    let mut checker = Checker {
        failures: Vec::new(),
    };
    let mut loaded = Vec::new();
    for name in CHECKS {
        let path = here.join(format!("{name}.json"));
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let fx = json::parse(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        checker.common(name, &fx);
        match *name {
            "missing-log" => checker.missing_log(&fx),
            "unmatched-request" => checker.unmatched(&fx),
            "unresolved-branch" => checker.unresolved(&fx),
            "desktop-capability" => checker.desktop(&fx, &here),
            _ => {}
        }
        loaded.push((name, fx));
    }
    for (name, fx) in &loaded {
        let outcome = checker.string(checker.value(fx, "expect"), "outcome");
        println!(
            "{name:18} outcome={outcome:10} requests={} receipts={} decisions={} events={}",
            checker.array(fx, "requests").len(),
            checker.array(fx, "receipts").len(),
            checker.array(fx, "decisions").len(),
            checker.array(fx, "events").len()
        );
    }
    if !checker.failures.is_empty() {
        println!("\nFAIL: {} assertion(s) violated", checker.failures.len());
        for failure in &checker.failures {
            println!("  - {failure}");
        }
        return Ok(1);
    }
    println!(
        "\nOK: {} fixtures validated offline against mosaic.fixture/1",
        CHECKS.len()
    );
    Ok(0)
}
