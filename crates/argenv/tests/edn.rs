//! The contract written as EDN reads back as the same document its JSON is.
//!
//! What EDN is, and so what these cases expect, comes from the format's own description,
//! <https://github.com/edn-format/edn> (README: maps, vectors, lists, sets, keywords, strings with
//! the escapes `\t \r \n \\ \"`, integers, floats, booleans, nil, `;` comments, commas as
//! whitespace, `#_` discard, `#tag` elements).
use argenv::edn;
use argenv::*;
use serde_json::{json, Value};

const LEVEL: Input<LogLevel> = Input {
    key: "log_level",
    ty: Type::Enum,
    default: Some(LogLevel::Info),
    allowed: LogLevel::TOKENS,
    env: Some(Env::new("APP_LOG_LEVEL")),
    arg: Some(Arg {
        value_name: "LEVEL",
        ..Arg::pair("log-level", 'l')
    }),
    summary: "Log verbosity, \"quoted\"\nand on two lines.",
    ..Input::EMPTY
};

const HDR: Input<bool> = Input {
    key: "hdr",
    ty: Type::Bool,
    default: Some(false),
    arg: Some(Arg {
        negatable: true,
        ..Arg::long("hdr")
    }),
    ..Input::EMPTY
};

fn a_document() -> Value {
    document("app@1.2.3", &[LEVEL.to_record(), HDR.to_record()])
}

#[test]
fn a_contract_document_reads_back_equal_to_its_json() {
    let doc = a_document();
    let text = edn::write(&doc);
    assert_eq!(edn::read(&text), Ok(doc));
}

#[test]
fn keys_are_keywords_and_values_keep_their_kind() {
    let text = edn::write(&a_document());
    assert!(text.contains(":contract_version 1"), "{text}");
    assert!(
        text.contains(":precedence [\"arg\" \"env\" \"default\"]"),
        "{text}"
    );
    assert!(text.contains(":negatable true"), "{text}");
    assert!(text.contains("\\\"quoted\\\"\\nand"), "{text}");
}

#[test]
fn every_json_value_survives_the_round_trip() {
    let value = json!({
        "null": null,
        "yes": true,
        "no": false,
        "small": -7,
        "big": u64::MAX,
        "float": 1.0,
        "tiny": 2.5e-300,
        "text": "tab\there, return\r, backslash \\, bell \u{7}, snow \u{2603}",
        "empty_map": {},
        "empty_vec": [],
        "nested": [[1, [2]], {"a": {"b": [null]}}],
        "Not A Keyword": "a key that is no keyword stays a string",
        "": "the empty key"
    });
    assert_eq!(edn::read(&edn::write(&value)), Ok(value));
}

#[test]
fn a_document_written_by_hand_reads_too() {
    // Commas are whitespace; `;` comments run to the line's end; `#_` discards the next form; a
    // set and a list read as arrays, in the order written; a keyword value reads as its name.
    let text = r#"
        ; a contract, written by a person
        {:contract_version 1, :source "app@1",
         :precedence ("arg" "env" "default")
         #_ :ignored #_ "this too"
         :inputs [{:key "hdr" :type :bool :allowed #{"a" "b"} :default nil}]}
    "#;
    assert_eq!(
        edn::read(text),
        Ok(json!({
            "contract_version": 1,
            "source": "app@1",
            "precedence": ["arg", "env", "default"],
            "inputs": [{"key": "hdr", "type": "bool", "allowed": ["a", "b"], "default": null}]
        }))
    );
}

#[test]
fn what_json_cannot_hold_is_refused_with_where() {
    for bad in [
        "#inst \"2026-12-08\"",
        "{:a 1",
        "[1 2",
        "\"open",
        "{:a}",
        "{[1] 2}",
        "sym",
        "\\c",
        "1 2",
        "",
        "#{1 1}",
        "{:a 1 :a 2}",
        "1N",
        "\"\\q\"",
    ] {
        let err = edn::read(bad).expect_err(bad);
        assert!(!err.to_string().is_empty(), "{bad}");
    }
}

#[test]
fn the_edges_of_numbers_survive_the_round_trip() {
    let value = json!([-0.0, i64::MIN, i64::MAX, u64::MAX, 1e16, 5e-324, 1.5e300]);
    assert_eq!(edn::read(&edn::write(&value)), Ok(value));
}

#[test]
fn a_refusal_says_where() {
    let at = |text: &str| edn::read(text).expect_err(text).at;
    assert_eq!(at("[1 2"), 0, "the collection never closed");
    assert_eq!(at("{:a 1 :b sym}"), 9, "the symbol");
    assert_eq!(at("[\"ok\" \"\\q\"]"), 7, "the escape");
}

#[test]
fn deep_nesting_is_refused_not_a_crash() {
    // A reader that recursed without a limit aborted the process on this (the review of this
    // change measured it at 100 000 brackets); serde_json refuses past 128 for the same reason.
    let deep = "[".repeat(100_000);
    assert!(edn::read(&deep).is_err());
    let discards = "#_ ".repeat(100_000) + "1";
    assert!(edn::read(&discards).is_err());
    let fine = "[".repeat(100) + &"]".repeat(100);
    assert!(edn::read(&fine).is_ok());
}

#[test]
fn a_large_set_reads_in_linear_time() {
    let set = format!(
        "#{{{}}}",
        (0..100_000)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let started = std::time::Instant::now();
    assert!(edn::read(&set).is_ok());
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn unicode_escapes_are_four_hex_digits_or_a_surrogate_pair() {
    assert_eq!(edn::read(r#""\u2603""#), Ok(json!("\u{2603}")));
    assert_eq!(edn::read(r#""\ud83d\ude00""#), Ok(json!("\u{1F600}")));
    for bad in [
        r#""\u+123""#,
        r#""\u12""#,
        r#""\ud83d""#,
        r#""\ud83dx""#,
        r#""\ude00""#,
    ] {
        assert!(edn::read(bad).is_err(), "{bad}");
    }
}

#[test]
fn only_edn_whitespace_separates() {
    // EDN's whitespace is space, tab, newline, return and comma; a no-break space is not.
    assert!(edn::read("[1\u{a0}2]").is_err());
    assert_eq!(edn::read("[1,\t2\r\n3]"), Ok(json!([1, 2, 3])));
}
