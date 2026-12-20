//! The `argenv` command's own invocation surface, declared once with argenv, as any program's is.
//!
//! The commands, the flags each takes and the operands each reads are all here; the help
//! (`argenv --help`), the man page and the completions (`argenv argenv man`, `argenv argenv
//! completions SHELL`) and the parsing are derived from it. The tool reads no environment
//! variable.
use argenv_resolve::generate::Shell;
use argenv_resolve::*;

contract! {
    commands Command {
        Schema => SCHEMA = "schema", "Emit the JSON Schema contract.";
        Check => CHECK = "check", "Validate contract documents.";
        Lint => LINT = "lint", "Check an invocation against a contract.";
        Usage => USAGE = "usage", "Render the help text a contract implies.";
        Completions => COMPLETIONS = "completions", "Shell completions a contract implies.";
        Man => MAN = "man", "The man page a contract implies.";
    }

    HELP: bool = Input {
        key:     "help",
        ty:      Type::Bool,
        arg:     Some(Arg::pair("help", 'h')),
        summary: "Print this help.",
        ..Input::EMPTY
    };

    VERSION: bool = Input {
        key:     "version",
        ty:      Type::Bool,
        arg:     Some(Arg::pair("version", 'V')),
        summary: "Print the version.",
        ..Input::EMPTY
    };

    OUTPUT: String, Command = Input {
        key:         "output",
        ty:          Type::Path,
        subcommands: &[Command::Schema],
        arg:         Some(Arg { value_name: "PATH", ..Arg::pair("output", 'o') }),
        summary:     "Write the schema to PATH, making its folders, instead of printing it.",
        ..Input::EMPTY
    };

    LENIENT: bool, Command = Input {
        key:         "lenient",
        ty:          Type::Bool,
        subcommands: &[Command::Lint],
        arg:         Some(Arg::long("lenient")),
        summary:     "A misspelled flag or variable is a warning, not an error.",
        ..Input::EMPTY
    };

    // `completions` takes `--about` and `--date` as `man` does, and does not use them.
    PROGRAM: String, Command = Input {
        key:         "program",
        ty:          Type::String,
        subcommands: &[Command::Completions, Command::Man],
        arg:         Some(Arg { value_name: "NAME", ..Arg::long("program") }),
        summary:     "The program's name, when the document's `source` does not give it.",
        ..Input::EMPTY
    };

    ABOUT: String, Command = Input {
        key:         "about",
        ty:          Type::String,
        subcommands: &[Command::Completions, Command::Man],
        arg:         Some(Arg { value_name: "TEXT", ..Arg::long("about") }),
        summary:     "One line on what the program is, for the man page.",
        ..Input::EMPTY
    };

    DATE: String, Command = Input {
        key:         "date",
        ty:          Type::String,
        subcommands: &[Command::Completions, Command::Man],
        arg:         Some(Arg { value_name: "YYYY-MM-DD", ..Arg::long("date") }),
        summary:     "The man page's date.",
        ..Input::EMPTY
    };

    SHELL: Shell, Command = Input {
        key:         "shell",
        ty:          Type::Enum,
        allowed:     Shell::WORDS,
        required:    true,
        subcommands: &[Command::Completions],
        arg:         Some(Arg { value_name: "SHELL", ..Arg::positional(0) }),
        summary:     "The shell to complete for.",
        ..Input::EMPTY
    };

    DOCUMENTS: String, Command = Input {
        key:         "documents",
        ty:          Type::Path,
        required:    true,
        subcommands: &[Command::Check],
        arg:         Some(Arg { value_name: "PATH...", ..Arg::positional(0) }),
        summary:     "The contract documents to validate.",
        ..Input::EMPTY
    };

    DOCUMENT: String, Command = Input {
        key:         "document",
        ty:          Type::Path,
        required:    true,
        subcommands: &[Command::Lint, Command::Usage, Command::Man],
        arg:         Some(Arg { value_name: "PATH", ..Arg::positional(0) }),
        summary:     "The contract document.",
        ..Input::EMPTY
    };

    COMPLETIONS_DOCUMENT: String, Command = Input {
        key:         "completions_document",
        ty:          Type::Path,
        required:    true,
        subcommands: &[Command::Completions],
        arg:         Some(Arg { value_name: "PATH", ..Arg::positional(1) }),
        summary:     "The contract document.",
        ..Input::EMPTY
    };

    // Not read here: what follows `--` is read as the invocation to check ([`Resolution::rest`]).
    INVOCATION: String, Command = Input {
        key:         "invocation",
        ty:          Type::String,
        subcommands: &[Command::Lint],
        arg:         Some(Arg { value_name: "-- ARGS...", ..Arg::positional(1) }),
        summary:     "The invocation to check: the arguments after `--`.",
        ..Input::EMPTY
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_declaration_is_sound() {
        assert!(
            Contract::problems().is_empty(),
            "{:?}",
            Contract::problems()
        );
    }

    #[test]
    fn the_commands_are_the_six_the_tool_has_always_had() {
        assert_eq!(
            Command::TOKENS,
            &["schema", "check", "lint", "usage", "completions", "man"]
        );
    }
}
