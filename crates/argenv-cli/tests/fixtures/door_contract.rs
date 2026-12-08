//! The surface of the door fixture, shared by the program (`door.rs`) and its test
//! (`tests/door.rs`), so the test knows what the program declares without reading its output.
use argenv_resolve::schemars::JsonSchema;
use argenv_resolve::*;
use serde::Serialize;

/// What `build` answers with.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(crate = "argenv_resolve::schemars")]
pub struct Built {
    /// What was built.
    pub target: String,
    /// The files it made.
    pub files: Vec<Made>,
}

/// One file `build` made.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(crate = "argenv_resolve::schemars")]
pub struct Made {
    pub path: String,
    pub bytes: u64,
}

/// What `clean` answers with.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(crate = "argenv_resolve::schemars")]
pub struct Cleaned {
    pub removed: u32,
}

impl Built {
    /// The answer the fixture gives for `build TARGET`.
    pub fn of(target: &str) -> Built {
        Built {
            target: target.to_string(),
            files: vec![
                Made {
                    path: format!("{target}/out.bin"),
                    bytes: 1024,
                },
                Made {
                    path: format!("{target}/out.map"),
                    bytes: 12,
                },
            ],
        }
    }
}

contract! {
    // The contract's only declaration of commands: the enum `Command`, the dispatch positional
    // and its parsing are derived from it.
    commands Command {
        Build => BUILD: Built = "build", "Build the target.";
        // A command no input is scoped to: in the contract, it is in the man page and completions.
        Clean => CLEAN: Cleaned = "clean", "Remove what was built.";
    }

    LOG_LEVEL: LogLevel = Input {
        key:     "log_level",
        ty:      Type::Enum,
        default: Some(LogLevel::Info),
        allowed: LogLevel::TOKENS,
        env:     Some(Env::new("DOOR_LOG_LEVEL")),
        arg:     Some(Arg { value_name: "LEVEL", ..Arg::pair("log-level", 'l') }),
        summary: "Log verbosity.",
        ..Input::EMPTY
    };

    // A program of its own `--format`, as tad, osfact, layer and attended have: neither the
    // door's `--format` nor `--answer-as` collides with it, and it keeps its own meaning.
    FORMAT: String = Input {
        key:     "format",
        ty:      Type::String,
        arg:     Some(Arg { value_name: "FORMAT", ..Arg::long("format") }),
        summary: "The program's own output format.",
        ..Input::EMPTY
    };

    TARGET: String, Command = Input {
        key:         "target",
        ty:          Type::Path,
        subcommands: &[Command::Build],
        arg:         Some(Arg { value_name: "TARGET", ..Arg::positional(0) }),
        summary:     "What to build.",
        ..Input::EMPTY
    };
}
