//! A program declared with argenv answers for its own surface through its `argenv` door
//! (decision 2026-12-08-argenv-carries-nini-findings): `prog argenv contract|usage|man|completions`.
//!
//! What it answers is compared with two things that already stand: `argenv::document()` over the
//! program's own records (read here from the same declaration the program is built from,
//! `fixtures/door_contract.rs`), and what the `argenv` command renders from that document.
#[path = "fixtures/door_contract.rs"]
#[allow(dead_code)]
mod door_contract;

use door_contract::Contract;
use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Output};

/// The program's name and version as Cargo gives them to the fixture binary, which is in this
/// package: `[[bin]] name` in Cargo.toml, and the package's version and description.
const PROGRAM: &str = "argenv-door-fixture";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const ABOUT: &str = env!("CARGO_PKG_DESCRIPTION");

fn ask(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_argenv-door-fixture"))
        .args(args)
        .env_clear()
        .output()
        .expect("the fixture runs")
}

fn argenv(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_argenv"))
        .args(args)
        .env_clear()
        .output()
        .expect("argenv runs")
}

fn stdout(out: &Output) -> String {
    assert!(
        out.status.success(),
        "status {:?}, stderr: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).expect("UTF-8")
}

/// The document without its emission time, the one field two emissions may not share.
fn timeless(mut doc: Value) -> Value {
    doc.as_object_mut()
        .expect("a document is a map")
        .remove("generated")
        .expect("a document is stamped");
    doc
}

/// The program's contract as JSON, written where the `argenv` command can read it.
/// Removed when the test ends.
fn contract_file(name: &str) -> ContractFile {
    let path = std::env::temp_dir().join(format!("argenv-door-{name}-{}.json", std::process::id()));
    std::fs::write(&path, stdout(&ask(&["argenv", "contract"]))).expect("written");
    ContractFile(path)
}

struct ContractFile(PathBuf);

impl ContractFile {
    fn to_str(&self) -> Option<&str> {
        self.0.to_str()
    }
}

impl Drop for ContractFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
#[cfg(target_os = "linux")]
fn an_answer_that_cannot_be_written_is_a_failure() {
    // /dev/full refuses every write with ENOSPC: a contract cut short must not exit 0.
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("/dev/full");
    let out = Command::new(env!("CARGO_BIN_EXE_argenv-door-fixture"))
        .args(["argenv", "contract"])
        .stdout(full)
        .output()
        .expect("runs");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot write"));
}

#[test]
fn the_json_contract_is_the_programs_document() {
    let answered: Value =
        serde_json::from_str(&stdout(&ask(&["argenv", "contract", "--format", "json"])))
            .expect("JSON");
    let expected = argenv::document(&format!("{PROGRAM}@{VERSION}"), &Contract::records());
    assert_eq!(timeless(answered), timeless(expected));
}

#[test]
fn json_is_the_default_format() {
    let default: Value = serde_json::from_str(&stdout(&ask(&["argenv", "contract"]))).unwrap();
    let json: Value =
        serde_json::from_str(&stdout(&ask(&["argenv", "contract", "--format", "json"]))).unwrap();
    assert_eq!(timeless(default), timeless(json));
}

#[test]
fn the_edn_contract_reads_back_equal_to_the_json_contract() {
    let edn = stdout(&ask(&["argenv", "contract", "--format", "edn"]));
    let json = stdout(&ask(&["argenv", "contract", "--format=json"]));
    assert!(
        edn.starts_with('{') && edn.contains(":contract_version 1"),
        "{edn}"
    );
    let from_edn = argenv::edn::read(&edn).expect("the EDN reads");
    let from_json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(timeless(from_edn), timeless(from_json));
}

#[test]
fn the_contract_declares_the_door_itself() {
    let doc: Value = serde_json::from_str(&stdout(&ask(&["argenv", "contract"]))).unwrap();
    let door = doc["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "argenv")
        .expect("the door is declared");
    assert_eq!(door["subcommands"], serde_json::json!(["argenv"]));
    assert_eq!(
        door["allowed"],
        serde_json::json!(["contract", "usage", "man", "completions"])
    );
}

#[test]
fn completions_equal_what_the_argenv_command_renders_from_the_contract() {
    let path = contract_file("completions");
    for shell in ["bash", "zsh", "fish", "nushell"] {
        let door = stdout(&ask(&["argenv", "completions", shell]));
        let rendered = stdout(&argenv(&["completions", shell, path.to_str().unwrap()]));
        assert_eq!(door, rendered, "{shell}");
        assert!(door.contains("argenv"), "{shell}: the door is offered");
    }
}

#[test]
fn the_man_page_equals_what_the_argenv_command_renders() {
    let path = contract_file("man");
    let door = stdout(&ask(&["argenv", "man"]));
    let rendered = stdout(&argenv(&["man", path.to_str().unwrap(), "--about", ABOUT]));
    assert_eq!(door, rendered);
}

#[test]
fn usage_equals_what_the_argenv_command_renders() {
    let path = contract_file("usage");
    let door = stdout(&ask(&["argenv", "usage"]));
    let rendered = stdout(&argenv(&["usage", path.to_str().unwrap()]));
    assert_eq!(door, rendered);
    assert!(door.contains("--log-level"), "{door}");
}

#[test]
fn a_wrong_question_at_the_door_is_refused_with_status_2() {
    for args in [
        &["argenv"][..],
        &["argenv", "nothing"],
        &["argenv", "completions"],
        &["argenv", "completions", "tcsh"],
        &["argenv", "contract", "--format", "yaml"],
        &["argenv", "contract", "--format"],
        &["argenv", "usage", "extra"],
    ] {
        let out = ask(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("argenv"),
            "{args:?}"
        );
    }
}

#[test]
fn the_program_still_runs_as_itself() {
    assert_eq!(stdout(&ask(&["build", "here"])), "build Some(\"here\")\n");
    assert_eq!(stdout(&ask(&["--format", "x", "clean"])), "clean\n");
}

#[test]
fn the_declaration_has_no_problems() {
    assert_eq!(Contract::problems(), Vec::<String>::new());
}
