//! The surface of the door fixture, shared by the program (`door.rs`) and its test
//! (`tests/door.rs`), so the test knows what the program declares without reading its output.
use argenv_resolve::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Build,
    Clean,
}

impl Command {
    pub const TOKENS: &'static [&'static str] = &["build", "clean"];
}

impl FromRaw for Command {
    fn from_raw(s: &str) -> Option<Command> {
        Some(match s.trim() {
            "build" => Command::Build,
            "clean" => Command::Clean,
            _ => return None,
        })
    }
}

contract! {
    COMMAND: Command = Input {
        key:     "command",
        ty:      Type::Enum,
        allowed: Command::TOKENS,
        arg:     Some(Arg::positional(0)),
        summary: "What to do.",
        ..Input::EMPTY
    };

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

    // A program of its own `--format`, as tad, osfact, layer and attended have: the door's
    // `--format` must not collide with it.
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
