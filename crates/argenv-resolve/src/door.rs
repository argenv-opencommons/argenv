//! Opening the program's own door: `prog argenv contract|usage|man|completions SHELL`.
//!
//! The door is declared by `argenv` ([`DOOR`], [`crate::door_record`]); here it is opened. A program
//! declared with [`contract!`](crate::contract!) opens it in `parse_and_lint` with nothing more to
//! write. A program that says more about itself than its records - command summaries, [`Asked`]
//! positionals - opens it with its own [`Program`] before it parses:
//!
//! ```no_run
//! use argenv_resolve::{door, generate::Program};
//! # let program: Program<'_> = todo!();
//! # let records = vec![];
//! door::open(&program, &records); // exits when argv[1] is `argenv`
//! ```
//!
//! The door is the first argument, as a command is: `prog --verbose argenv usage` is not the door.
//! What follows the word is the door's own, never the program's: `--format` after
//! `argenv contract` is the door's even in a program with a `--format` of its own. A program whose
//! first positional takes any word has no door ([`crate::door_opens`]): `grep argenv FILE` searches.
//!
//! [`Asked`]: crate::generate::Asked
use crate::generate::{self, Command, GenerateError, Program, Shell};
use crate::{door_opens, edn, with_door, Record, DOOR, DOOR_SUMMARY};

/// What a question at the door asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Rendering {
    /// The contract document, as JSON or EDN.
    Contract(Format),
    /// The help text.
    Usage,
    /// The man page.
    Man,
    /// Completions for one shell.
    Completions(Shell),
}

/// How the contract is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Format {
    /// JSON, the published schema's form; the default.
    Json,
    /// EDN, the same value as maps, vectors and keywords ([`crate::edn`]).
    Edn,
}

/// The door's grammar, for a question it does not understand.
pub const USAGE: &str =
    "argenv contract [--format edn|json] | usage | man | completions bash|zsh|fish|nushell";

/// Why a question at the door was not answered.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DoorError {
    /// The words after `argenv` are not a question the door knows ([`USAGE`]).
    Question(String),
    /// The program's own surface cannot be rendered.
    Generate(GenerateError),
}

impl std::fmt::Display for DoorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DoorError::Question(what) => write!(f, "{what}\nusage: {USAGE}"),
            DoorError::Generate(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for DoorError {}

impl Rendering {
    /// The question the words after `argenv` ask.
    pub fn parse(words: &[String]) -> Result<Rendering, DoorError> {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let question = |what: String| Err(DoorError::Question(what));
        match words.as_slice() {
            ["contract"] => Ok(Rendering::Contract(Format::Json)),
            ["contract", "--format", format] => Format::parse(format).map(Rendering::Contract),
            ["contract", flag] if flag.starts_with("--format=") => {
                Format::parse(&flag["--format=".len()..]).map(Rendering::Contract)
            }
            ["usage"] => Ok(Rendering::Usage),
            ["man"] => Ok(Rendering::Man),
            ["completions", shell] => match Shell::parse(shell) {
                Some(shell) => Ok(Rendering::Completions(shell)),
                None => question(format!("no completions for the shell `{shell}`")),
            },
            [] => question("the door asks what to render".into()),
            _ => question(format!(
                "`{}` is not a question the door knows",
                words.join(" ")
            )),
        }
    }
}

impl Format {
    fn parse(word: &str) -> Result<Format, DoorError> {
        match word {
            "json" => Ok(Format::Json),
            "edn" => Ok(Format::Edn),
            other => Err(DoorError::Question(format!(
                "the contract is written as edn or json, not `{other}`"
            ))),
        }
    }
}

/// What `program` answers to `rendering`, from `records` and the door itself.
///
/// The door is in what is rendered, when the program has one, even where `records` and `program`
/// leave it out, so a program that opens the door shows it.
pub fn render(
    program: &Program<'_>,
    records: &[Record],
    rendering: Rendering,
) -> Result<String, GenerateError> {
    let records = with_door(records.to_vec());
    let mut commands: Vec<Command<'_>> = program.commands.to_vec();
    if door_opens(&records) && !commands.iter().any(|c| c.name == DOOR) {
        commands.push(Command {
            name: DOOR,
            summary: DOOR_SUMMARY,
        });
    }
    let program = Program {
        commands: &commands,
        ..*program
    };
    Ok(match rendering {
        Rendering::Contract(format) => {
            let source = format!("{}@{}", program.name, program.version);
            let document = crate::document(&source, &records);
            match format {
                Format::Json => {
                    let mut text =
                        serde_json::to_string_pretty(&document).expect("a document serialises");
                    text.push('\n');
                    text
                }
                Format::Edn => edn::write(&document),
            }
        }
        Rendering::Usage => generate::usage(&records),
        Rendering::Man => generate::man_page(&program, &records)?,
        Rendering::Completions(shell) => generate::completions(shell, &program, &records)?,
    })
}

/// The answer to `words`, the argv after the program's name, when they open the door; `None`
/// when they do not, or when the program has no door ([`door_opens`]), and it runs as itself.
pub fn answer(
    program: &Program<'_>,
    records: &[Record],
    words: &[String],
) -> Option<Result<String, DoorError>> {
    let (first, rest) = words.split_first()?;
    if first != DOOR || !door_opens(records) {
        return None;
    }
    Some(
        Rendering::parse(rest)
            .and_then(|r| render(program, records, r).map_err(DoorError::Generate)),
    )
}

/// Open the door when this process was run as `prog argenv ...`: print the answer and exit, with
/// status 0, 2 for a question the door does not know, or 1 when the surface cannot be rendered.
/// Otherwise return, and the program runs as itself.
pub fn open(program: &Program<'_>, records: &[Record]) {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let Some(answer) = answer(program, records, &words) else {
        return;
    };
    match answer {
        Ok(text) => {
            let mut out = std::io::stdout().lock();
            match std::io::Write::write_all(&mut out, text.as_bytes())
                .and_then(|()| std::io::Write::flush(&mut out))
            {
                Ok(()) => std::process::exit(0),
                // A reader that stops early (`| head`) is no failure of the door's.
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => std::process::exit(0),
                Err(e) => {
                    eprintln!("{} {DOOR}: cannot write the answer: {e}", program.name);
                    std::process::exit(1);
                }
            }
        }
        Err(e) => {
            eprintln!("{} {DOOR}: {e}", program.name);
            std::process::exit(match e {
                DoorError::Question(_) => 2,
                DoorError::Generate(_) => 1,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_declared_rendering_is_a_question_the_door_knows() {
        for word in crate::DOOR_RENDERINGS {
            let mut words = vec![word.to_string()];
            if *word == "completions" {
                words.push("bash".into());
            }
            assert!(Rendering::parse(&words).is_ok(), "{word}");
            assert!(USAGE.contains(word), "{word}");
        }
    }

    #[test]
    fn a_program_whose_first_word_is_free_runs_as_itself() {
        let pattern = crate::Input::<String> {
            key: "pattern",
            ty: crate::Type::String,
            arg: Some(crate::Arg::positional(0)),
            ..crate::Input::EMPTY
        }
        .to_record();
        let program = Program {
            name: "grep",
            version: "1",
            about: "",
            commands: &[],
            exit_status: &[],
            see_also: &[],
            date: "",
            asked: &[],
        };
        let words = vec![DOOR.to_string(), "README.md".to_string()];
        assert_eq!(answer(&program, &[pattern], &words), None);
    }
}
