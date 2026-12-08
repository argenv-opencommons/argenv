//! `--answer-as edn|json|text`: the one program-wide flag argenv declares in every contract, the
//! form a command's answer is written in (decision 2026-12-08-answer-as).
//!
//! It says what it is for - the answer, written as - and collides with no program's own flag:
//! `--format` already means something in tad, osfact, layer and attended, and keeps meaning it.
//! It is declared like any input, so usage, the man page and completions show it and the parser
//! reads it; a program that declares `answer-as` itself is refused by [`crate::check_unique`].
//! Without it, an answer is written as text.
use crate::{ArgBinding, Record};

/// The flag's long form, without its dashes.
pub const ANSWER_AS: &str = "answer-as";

/// The record's key.
pub const ANSWER_AS_KEY: &str = "answer_as";

/// The forms an answer is written as: EDN, JSON, and text, the default.
pub const ANSWER_FORMS: &[&str] = &["edn", "json", "text"];

/// The flag's one line, in usage, the man page and completions.
pub const ANSWER_AS_SUMMARY: &str = "Write the command's answer as EDN, JSON or text.";

/// `--answer-as`, as the record every contract declared with `contract!` carries
/// ([`with_answer_as`]).
pub fn answer_as_record() -> Record {
    Record {
        key: ANSWER_AS_KEY.to_string(),
        ty: "enum".to_string(),
        default: Some(serde_json::Value::String("text".to_string())),
        allowed: ANSWER_FORMS.iter().map(|s| s.to_string()).collect(),
        separators: Vec::new(),
        required: false,
        stability: "stable".to_string(),
        since: None,
        deprecation: None,
        group: None,
        maps_to: None,
        example: Some(format!("--{ANSWER_AS} edn")),
        observe: None,
        reviewed: None,
        summary: Some(ANSWER_AS_SUMMARY.to_string()),
        modified: None,
        source: None,
        env: None,
        arg: Some(ArgBinding {
            long: Some(ANSWER_AS.to_string()),
            short: None,
            arity: 1,
            value_name: Some("FORM".to_string()),
            negatable: false,
            repeatable: false,
            position: None,
        }),
        subcommands: Vec::new(),
    }
}

/// `records` with `--answer-as` declared, unless they declare it already.
pub fn with_answer_as(mut records: Vec<Record>) -> Vec<Record> {
    let answer_as = answer_as_record();
    if !records.contains(&answer_as) {
        records.push(answer_as);
    }
    records
}
