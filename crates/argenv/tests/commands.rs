//! A program's commands in its contract, each with the type it answers with
//! (backlog argenv-output-contract, gap commands-only-from-scoped-inputs).
#![cfg(feature = "answers")]
use argenv::schemars::JsonSchema;
use argenv::*;
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "argenv::schemars")]
struct Listing {
    items: Vec<Item>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "argenv::schemars")]
struct Item {
    id: String,
    size: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
enum Cmd {
    List,
    Clean,
}

const LIST: Command<Listing> = Command {
    name: "list",
    summary: "List the items.",
    ..Command::EMPTY
};

const CLEAN: Command = Command {
    name: "clean",
    summary: "Remove them all.",
    ..Command::EMPTY
};

const DISPATCH: Input<String> = Input {
    key: "command",
    ty: Type::Enum,
    allowed: &["list", "clean"],
    arg: Some(Arg::positional(0)),
    ..Input::EMPTY
};

const VERBOSE: Input<bool, Cmd> = Input {
    key: "verbose",
    ty: Type::Bool,
    arg: Some(Arg::long("verbose")),
    subcommands: &[Cmd::List],
    ..Input::EMPTY
};

fn commands() -> Vec<CommandRecord> {
    vec![LIST.to_record(), CLEAN.to_record()]
}

fn records() -> Vec<Record> {
    vec![DISPATCH.to_record(), VERBOSE.to_record()]
}

#[test]
fn a_command_carries_its_name_summary_and_the_schema_of_its_answer() {
    let list = LIST.to_record();
    assert_eq!(list.name, "list");
    assert_eq!(list.summary.as_deref(), Some("List the items."));
    let schema = list.answers.expect("list answers with a Listing");
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["properties"]["items"]["type"], "array");
    // Inlined, so the schema stands on its own inside the contract.
    assert_eq!(
        schema["properties"]["items"]["items"]["properties"]["size"]["type"],
        "integer"
    );
    assert!(schema.get("$schema").is_none(), "{schema}");
    assert_eq!(schema["$id"], "urn:argenv:answer:list");
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "argenv::schemars")]
struct Tree {
    kids: Vec<Tree>,
}

#[test]
fn a_recursive_answer_resolves_within_its_own_schema() {
    let tree: Command<Tree> = Command {
        name: "tree",
        ..Command::EMPTY
    };
    let also: Command<Tree> = Command {
        name: "also",
        ..Command::EMPTY
    };
    let schema = tree.to_record().answers.unwrap();
    // Its `#` would be the whole contract but for its own `$id`, one per command.
    assert!(schema.to_string().contains("\"$ref\":\"#"), "{schema}");
    assert_eq!(schema["$id"], "urn:argenv:answer:tree");
    assert_eq!(
        also.to_record().answers.unwrap()["$id"],
        "urn:argenv:answer:also"
    );
}

#[test]
fn a_command_that_answers_nothing_has_no_schema() {
    assert_eq!(CLEAN.to_record().answers, None);
    let written = serde_json::to_value(CLEAN.to_record()).unwrap();
    assert_eq!(
        written,
        json!({"name": "clean", "summary": "Remove them all."})
    );
}

#[test]
fn well_declared_commands_have_no_problems() {
    assert_eq!(check_commands(&commands()), Vec::<String>::new());
}

#[test]
fn a_command_declared_twice_is_refused() {
    let twice = vec![LIST.to_record(), CLEAN.to_record(), LIST.to_record()];
    let problems = check_commands(&twice);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("`list`") && p.contains("twice")),
        "{problems:?}"
    );
}

#[test]
fn a_command_named_as_the_door_is_refused() {
    let door: Command = Command {
        name: "argenv",
        ..Command::EMPTY
    };
    let problems = check_commands(&[door.to_record()]);
    assert!(problems.iter().any(|p| p.contains("door")), "{problems:?}");
}

#[test]
fn a_command_name_must_be_a_plain_word() {
    let bad: Command = Command {
        name: "Do It",
        ..Command::EMPTY
    };
    assert!(!check_commands(&[bad.to_record()]).is_empty());
}

#[test]
fn the_document_carries_its_commands_and_leaves_them_out_when_none() {
    let doc = document_with("app@1", &commands(), &records());
    assert_eq!(doc["commands"][0]["name"], "list");
    assert_eq!(
        doc["commands"][1],
        json!({"name": "clean", "summary": "Remove them all."})
    );
    let without = document_with("app@1", &[], &records());
    assert!(without.get("commands").is_none());
    let mut plain = document("app@1", &records());
    let mut with_none = without;
    plain.as_object_mut().unwrap().remove("generated");
    with_none.as_object_mut().unwrap().remove("generated");
    assert_eq!(plain, with_none);
}

#[cfg(feature = "contract")]
#[test]
fn the_published_schema_describes_commands_and_their_answers() {
    let schema = argenv::contract::json_schema();
    let command = &schema["properties"]["commands"]["items"];
    assert_eq!(command["required"], json!(["name"]));
    for field in ["name", "summary", "answers"] {
        assert!(
            command["properties"][field]["description"].is_string(),
            "`{field}` undocumented"
        );
    }
}

mod text {
    use super::*;

    fn write(value: Value) -> String {
        argenv::text::write(&value)
    }

    #[test]
    fn a_scalar_is_its_own_line() {
        assert_eq!(write(json!("hello")), "hello\n");
        assert_eq!(write(json!(42)), "42\n");
        assert_eq!(write(json!(true)), "true\n");
        assert_eq!(write(json!(null)), "");
    }

    #[test]
    fn a_map_is_a_line_per_key() {
        assert_eq!(
            write(json!({"name": "a", "size": 3, "tags": ["x", "y"]})),
            "name\ta\nsize\t3\ntags\t[\"x\",\"y\"]\n"
        );
    }

    #[test]
    fn a_list_of_scalars_is_a_line_per_item() {
        assert_eq!(write(json!(["a", 2, null])), "a\n2\n\n");
        assert_eq!(write(json!([])), "");
    }

    #[test]
    fn a_list_of_maps_is_a_table_with_a_header() {
        assert_eq!(
            write(json!([{"id": "a", "size": 1}, {"id": "b", "note": "x\ty"}])),
            "id\tsize\tnote\na\t1\t\nb\t\tx y\n"
        );
    }

    #[test]
    fn a_map_with_a_table_inside_keeps_one_line_per_key() {
        assert_eq!(
            write(json!({"items": [{"id": "a"}]})),
            "items\t[{\"id\":\"a\"}]\n"
        );
    }

    #[test]
    fn line_breaks_in_a_value_stay_on_its_line() {
        assert_eq!(write(json!({"note": "one\ntwo"})), "note\tone two\n");
        assert_eq!(write(json!("one\ntwo")), "one\ntwo\n");
    }
}
