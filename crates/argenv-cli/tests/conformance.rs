//! The published contract schema, judged by a JSON Schema engine that did not make it.
//!
//! `argenv`'s own tests assert what the schema *claims*: that fields are documented, that the closed
//! sets match the Rust enums. These assert what boon, a foreign engine, *does* with it: the schema
//! is a schema, the documents argenv publishes and emits pass it, each corruption of a document is
//! refused, and a field from a later version does not invalidate one. They carry every assertion of
//! the Python check they replace (decision 2026-12-09-checks-declared-once), run over each document.
//!
//! The schema is `schema/argenv-contract.v1.schema.json`. The documents are the published example
//! `api/v1/example.json`, what the `consumer` example of `argenv-resolve` emits (the whole model:
//! every type, deprecation, aliases, separators), and what the fixture program answers at its
//! `argenv contract` door.
mod common;

use common::{compile, conforms};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The draft the schema declares in its own `$schema` (`argenv::contract::json_schema`), which the
/// check has always held it to.
const DRAFT_2020_12: &str = "https://json-schema.org/draft/2020-12/schema";

/// How long the `consumer` example may take to build and run before the test gives up on it.
const EMISSION_BUDGET: Duration = Duration::from_secs(600);

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> Value {
    let file = repo().join(path);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

fn schema() -> Value {
    read("schema/argenv-contract.v1.schema.json")
}

/// What the `consumer` example prints: `cargo run -p argenv-resolve --example consumer`, as the
/// Makefile once ran it, stopped if it outlives `EMISSION_BUDGET`.
fn consumer_emission() -> Value {
    let mut child = Command::new(env!("CARGO"))
        .args(["run", "-q", "-p", "argenv-resolve", "--example", "consumer"])
        .current_dir(repo())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cargo runs");
    let drain = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            pipe.read_to_string(&mut text).expect("UTF-8");
            text
        })
    };
    let stdout = drain(Box::new(child.stdout.take().expect("piped")));
    let stderr = drain(Box::new(child.stderr.take().expect("piped")));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("cargo is waited for") {
            break status;
        }
        if started.elapsed() > EMISSION_BUDGET {
            let _ = child.kill();
            panic!("the consumer example took longer than {EMISSION_BUDGET:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let (stdout, stderr) = (stdout.join().unwrap(), stderr.join().unwrap());
    assert!(status.success(), "{stderr}");
    serde_json::from_str(&stdout).expect("the consumer example prints JSON")
}

/// What the fixture program, declared with argenv, answers for its contract.
fn fixture_emission() -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_argenv-door-fixture"))
        .args(["argenv", "contract"])
        .env_clear()
        .output()
        .expect("the fixture runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("the fixture answers JSON")
}

/// Every document the schema is held to, each named by where it comes from. Built once.
fn documents() -> &'static [(&'static str, Value)] {
    static DOCUMENTS: OnceLock<Vec<(&'static str, Value)>> = OnceLock::new();
    DOCUMENTS.get_or_init(|| {
        vec![
            ("the published example", read("api/v1/example.json")),
            ("the consumer example's emission", consumer_emission()),
            ("the door fixture's answer", fixture_emission()),
        ]
    })
}

/// Where in `doc["inputs"]` the first input declaring `binding` (`env`, `arg`) stands.
fn first_input_declaring(doc: &Value, binding: &str) -> usize {
    doc["inputs"]
        .as_array()
        .expect("inputs are listed")
        .iter()
        .position(|input| input.get(binding).is_some())
        .unwrap_or_else(|| panic!("no input declares `{binding}`"))
}

/// A named way of corrupting a document, so each case reads as a sentence.
type Corruption = (&'static str, fn(&mut Value));

const CORRUPTIONS: &[Corruption] = &[
    ("an unknown type", |d| {
        d["inputs"][0]["type"] = json!("nonsense")
    }),
    ("an unknown stability", |d| {
        d["inputs"][0]["stability"] = json!("sorta")
    }),
    ("a malformed version", |d| {
        d["inputs"][0]["since"] = json!("1.x")
    }),
    ("a malformed date", |d| {
        d["inputs"][0]["reviewed"] = json!("2026-13-45")
    }),
    ("a key that is not snake case", |d| {
        d["inputs"][0]["key"] = json!("Not A Key")
    }),
    ("a variable name that cannot be set", |d| {
        let n = first_input_declaring(d, "env");
        d["inputs"][n]["env"] = json!({"name": "BAD NAME"});
    }),
    ("a long flag carrying dashes", |d| {
        let n = first_input_declaring(d, "arg");
        d["inputs"][n]["arg"]["long"] = json!("--dashed");
    }),
];

#[test]
fn the_published_schema_is_a_valid_draft_2020_12_schema() {
    let schema = schema();
    assert_eq!(schema["$schema"], DRAFT_2020_12);
    assert_eq!(compile(&schema).map(|_| ()), Ok(()));
    // The engine does check a schema against its metaschema: one that is not a schema is refused.
    let not_a_schema = json!({"$schema": DRAFT_2020_12, "type": 12});
    assert!(compile(&not_a_schema).is_err());
}

#[test]
fn every_published_and_emitted_document_validates_against_the_published_schema() {
    let schema = schema();
    for (source, doc) in documents() {
        assert_eq!(conforms(&schema, doc), Ok(()), "{source}");
    }
}

#[test]
fn every_corruption_of_every_document_is_refused() {
    let schema = schema();
    let mut accepted = Vec::new();
    for (source, doc) in documents() {
        for (label, corrupt) in CORRUPTIONS {
            let mut bad = doc.clone();
            corrupt(&mut bad);
            assert!(bad != *doc, "{label} left {source} as it was");
            if conforms(&schema, &bad).is_ok() {
                accepted.push(format!("{label} in {source}"));
            }
        }
    }
    assert_eq!(accepted, Vec::<String>::new(), "the schema accepted these");
}

#[test]
fn a_field_from_a_later_version_does_not_invalidate_any_document() {
    // The format grows by adding optional fields.
    let schema = schema();
    for (source, doc) in documents() {
        let mut later = doc.clone();
        later["inputs"][0]["field_from_a_later_version"] = json!("x");
        assert_eq!(conforms(&schema, &later), Ok(()), "{source}");
    }
}
