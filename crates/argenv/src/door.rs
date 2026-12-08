//! The program's own door: the word `argenv` in its argv, before which it answers for its surface.
//!
//! `prog argenv contract`, `prog argenv usage`, `prog argenv man`, `prog argenv completions SHELL`:
//! a program declared with argenv renders these itself, from its own declaration, so its surface
//! is read off the program alone. The door is a command like any other, declared in the contract
//! (decision 2026-12-08-argenv-carries-nini-findings): it shows in usage and completions, and a
//! program that declares a command of that name is refused by [`crate::check_unique`].
//!
//! The door is the program's first argument, a command: it exists only where the first argument
//! names a command. A program whose first positional takes any word (a search pattern, a path)
//! has no door, because `prog argenv` already means something there ([`door_opens`]).
//!
//! This crate declares the door; `argenv-resolve` opens it (`argenv_resolve::door`).
use crate::{ArgBinding, Record};

/// The word that opens the door.
pub const DOOR: &str = "argenv";

/// What the door renders, each the word after [`DOOR`].
pub const DOOR_RENDERINGS: &[&str] = &["contract", "usage", "man", "completions"];

/// The door's one line, in usage and in completions.
pub const DOOR_SUMMARY: &str = "This program's own surface, rendered by itself.";

/// Whether a program of `records` has a door: no input of its own is keyed [`DOOR`], and its
/// first argument, when it has one, names a command rather than taking any word.
pub fn door_opens(records: &[Record]) -> bool {
    let door = door_record();
    !records.iter().any(|r| {
        let own_key = r.key == DOOR && *r != door;
        let free_first_word = r.subcommands.is_empty()
            && r.arg.as_ref().and_then(|a| a.position) == Some(0)
            && r.ty != "enum";
        own_key || free_first_word
    })
}

/// `records` with the door declared last, when the program has one ([`door_opens`]) and does not
/// declare it already.
pub fn with_door(mut records: Vec<Record>) -> Vec<Record> {
    let door = door_record();
    if door_opens(&records) && !records.contains(&door) {
        records.push(door);
    }
    records
}

/// The door, as the record every contract declared with `contract!` carries when the program has
/// a door ([`with_door`]).
pub fn door_record() -> Record {
    Record {
        key: DOOR.to_string(),
        ty: "enum".to_string(),
        default: None,
        allowed: DOOR_RENDERINGS.iter().map(|s| s.to_string()).collect(),
        separators: Vec::new(),
        required: false,
        stability: "stable".to_string(),
        since: None,
        deprecation: None,
        group: None,
        maps_to: None,
        example: Some(format!("{DOOR} completions bash")),
        observe: None,
        reviewed: None,
        summary: Some(DOOR_SUMMARY.to_string()),
        modified: None,
        source: None,
        env: None,
        arg: Some(ArgBinding {
            long: None,
            short: None,
            arity: 1,
            value_name: Some("RENDERING".to_string()),
            negatable: false,
            repeatable: false,
            position: Some(0),
        }),
        subcommands: vec![DOOR.to_string()],
    }
}

/// Every declaration of a command named [`DOOR`] other than the door itself: a dispatch
/// positional that lists it, or an input scoped to it.
pub(crate) fn claims_of_the_door(records: &[Record]) -> Vec<String> {
    let door = door_record();
    let mut problems = Vec::new();
    for r in records.iter().filter(|r| **r != door) {
        let dispatches_it = r.subcommands.is_empty()
            && r.arg.as_ref().and_then(|a| a.position) == Some(0)
            && r.allowed.iter().any(|a| a == DOOR);
        let scoped_to_it = r.subcommands.iter().any(|s| s == DOOR);
        if dispatches_it || scoped_to_it {
            problems.push(format!(
                "command `{DOOR}` is declared by `{}`, but `{DOOR}` is the door every program \
                 declared with argenv opens for its own surface; name the command otherwise",
                r.key
            ));
        }
    }
    problems
}
