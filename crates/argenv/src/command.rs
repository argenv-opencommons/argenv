//! [`Command`] — a command of the program, declared on its own, with the type it answers with.
//!
//! An [`Input`](crate::Input) says what a program takes; a command says what it does and what it
//! answers with, as an OpenAPI operation says its response: `Command<Listing>` answers with a
//! `Listing`, and the contract publishes the JSON Schema of a `Listing` under the command
//! ([`CommandRecord::answers`]). The program writes the value; `argenv-resolve` renders it as
//! EDN, JSON or text, so no `--json` is written by hand.
//!
//! A command is declared once, here, whether or not any input is scoped to it, so it is named
//! in the man page and offered by completions even when it takes nothing.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::marker::PhantomData;

/// A command of the program: the word that runs it, one line on what it does, and `A`, the type
/// of its answer ([`Answer`]); [`Nothing`] when it answers with nothing.
///
/// ```
/// use argenv::*;
/// const CLEAN: Command = Command { name: "clean", summary: "Remove the build.", ..Command::EMPTY };
/// assert_eq!(CLEAN.to_record().answers, None);
/// ```
#[derive(Debug)]
pub struct Command<A: 'static = Nothing> {
    /// The word typed to run it (`list`), as the dispatch input allows it.
    pub name: &'static str,
    /// One line saying what it does.
    pub summary: &'static str,
    /// The type it answers with; set by `..Command::EMPTY`.
    pub answers: PhantomData<fn() -> A>,
}

impl<A: 'static> Command<A> {
    /// The empty baseline: `Command { name: "...", summary: "...", ..Command::EMPTY }`.
    pub const EMPTY: Command<A> = Command {
        name: "",
        summary: "",
        answers: PhantomData,
    };
}

impl<A: Answer> Command<A> {
    /// The command as the contract carries it, with the schema of its answer.
    pub fn to_record(&self) -> CommandRecord {
        CommandRecord {
            name: self.name.to_string(),
            summary: (!self.summary.is_empty()).then(|| self.summary.to_string()),
            answers: A::schema().map(|schema| self.own_resource(schema)),
        }
    }

    /// `schema` as a resource of its own, under an `$id` named for this command: its `#`
    /// references (a recursive type's) then resolve within it, not against the whole contract
    /// it is embedded in, and two commands answering one type keep distinct ids.
    fn own_resource(&self, mut schema: Value) -> Value {
        if let Some(object) = schema.as_object_mut() {
            let id = format!("urn:argenv:answer:{}", self.name);
            object.insert("$id".into(), Value::String(id));
        }
        schema
    }
}

/// The type a command answers with: a value the program writes, whose JSON Schema the contract
/// publishes.
///
/// With the `answers` feature, every type that is `Serialize` and derives
/// [`schemars::JsonSchema`](crate::schemars) is one; [`Nothing`] is the answer of a command that
/// answers with nothing.
pub trait Answer {
    /// The JSON Schema every answer of this type conforms to; `None` for no answer.
    fn schema() -> Option<Value>;
}

/// The answer of a command that answers with nothing: no value can be made of it.
#[derive(Clone, Copy, Debug, Serialize)]
pub enum Nothing {}

impl Answer for Nothing {
    fn schema() -> Option<Value> {
        None
    }
}

#[cfg(feature = "answers")]
impl<T: Serialize + schemars1::JsonSchema> Answer for T {
    fn schema() -> Option<Value> {
        // Inlined, so the schema stands on its own wherever the contract puts it; a recursive
        // type keeps its `$defs` or `#`, resolved under the `$id` its command gives it.
        let mut settings = schemars1::generate::SchemaSettings::draft2020_12();
        settings.inline_subschemas = true;
        let schema = settings.into_generator().into_root_schema_for::<T>();
        let mut schema = serde_json::to_value(schema).expect("a schema serialises");
        if let Some(object) = schema.as_object_mut() {
            object.remove("$schema");
        }
        Some(schema)
    }
}

/// A command, as the contract document carries it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "contract", derive(schemars::JsonSchema))]
pub struct CommandRecord {
    /// The word typed to run it.
    pub name: String,
    /// One line saying what it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    /// The JSON Schema its answer conforms to; absent when it answers with nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Value>,
}

/// A command name: a lowercase word, as typed. The published schema's pattern.
#[cfg_attr(not(feature = "contract"), allow(dead_code))]
pub(crate) const COMMAND_PATTERN: &str = r"^[a-z][a-z0-9_-]*$";

fn is_command_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// What is wrong with a program's `commands`: a name that is not a plain word, a name given
/// twice, or the door's name ([`crate::DOOR`]).
///
/// Nothing else can drift: `contract!` derives the dispatch positional, its enum and its parsing
/// from the commands themselves.
pub fn check_commands(commands: &[CommandRecord]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for c in commands {
        let name = c.name.as_str();
        if !is_command_name(name) {
            problems.push(format!(
                "command `{name}` is not a plain word (a lowercase letter, then letters, digits, \
                 `_` or `-`)"
            ));
        }
        if name == crate::DOOR {
            problems.push(format!(
                "command `{name}` is the door every program declared with argenv opens for its \
                 own surface; name the command otherwise"
            ));
        }
        if seen.contains(&name) {
            problems.push(format!("command `{name}` is declared twice"));
        }
        seen.push(name);
    }
    problems
}
