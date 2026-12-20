//! What `contract::check_document` says of a contract document, as `argenv check` reports it.
#![cfg(feature = "contract")]
use argenv::contract::check_document;
use serde_json::{json, Value};

fn document() -> Value {
    json!({
        "contract_version": 1,
        "inputs": [
            { "key": "hdr", "type": "bool", "env": { "name": "APP_HDR" } },
            { "key": "level", "type": "enum", "allowed": ["info"],
              "arg": { "long": "level", "arity": 1 } }
        ]
    })
}

#[test]
fn a_wellformed_document_has_no_problems() {
    assert_eq!(check_document(&document()), Vec::<String>::new());
}

#[test]
fn each_kind_of_problem_is_said_with_the_input_it_is_in() {
    let mut doc = document();
    doc["contract_version"] = json!(99);
    doc["inputs"][0]["type"] = json!("nonsense");
    doc["inputs"][0]["sumary"] = json!("a typo");
    doc["inputs"][1]["allowed"] = json!([]);
    doc["inputs"][1]["env"] = json!({ "name": "APP_HDR" });
    assert_eq!(
        check_document(&doc),
        [
            "contract_version 99 is not supported (this tool speaks 1)",
            "hdr: unrecognised field `sumary` (a typo, or a field from a later contract version)",
            "hdr: unknown type `nonsense`",
            "level: type is `enum` but allowed is empty",
            "level: environment name `APP_HDR` is claimed twice",
        ]
    );
}

#[test]
fn a_document_without_inputs_is_said_so_and_checked_no_further() {
    assert_eq!(
        check_document(&json!({ "contract_version": 1 })),
        ["missing inputs array"]
    );
    assert_eq!(
        check_document(&json!({ "inputs": [] })),
        ["missing contract_version"]
    );
}

#[test]
fn commands_are_checked_too() {
    let mut doc = document();
    doc["commands"] = json!([{ "name": "Bad Name" }, { "name": "ok" }, { "name": "ok" }]);
    let problems = check_document(&doc);
    assert!(
        problems.iter().any(|p| p.contains("not a plain word")),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|p| p.contains("declared twice")),
        "{problems:?}"
    );
}
