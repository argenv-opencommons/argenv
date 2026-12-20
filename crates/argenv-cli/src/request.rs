//! What this run of `argenv` was asked to do: the invocation, resolved against the contract
//! (`contract.rs`), read once into a typed request - parsed at the edge, so nothing below
//! looks at argv.
use crate::contract::{Command, Contract};
use argenv_resolve::generate::Shell;
use argenv_resolve::*;

/// What the person said of the program a generated page is for.
#[derive(Debug)]
pub struct Said {
    pub program: Option<String>,
    pub about: Option<String>,
    pub date: Option<String>,
}

/// One thing `argenv` is asked to do, with what it needs to do it.
#[derive(Debug)]
pub enum Request {
    Help,
    Version,
    Schema {
        output: Option<String>,
    },
    Check {
        documents: Vec<String>,
    },
    Lint {
        document: String,
        policy: LintPolicy,
        argv: Vec<String>,
    },
    Usage {
        document: String,
    },
    Completions {
        shell: Shell,
        document: String,
        said: Said,
    },
    Man {
        document: String,
        said: Said,
    },
}

impl Request {
    /// The request this process was started with. Opens the door first (`argenv argenv ...`
    /// answers for the tool's own surface and exits); a flag, a variable or a value the contract
    /// does not allow is reported, and is the `Err`, with what to say of it.
    pub fn of_this_run() -> Result<Request, String> {
        // That the declaration is sound is a test's (`contract.rs`), not every run's.
        Contract::open_door();
        let records = Contract::records();
        let resolved = parse(&records);
        // Asking what argenv is wins over what else was said: `argenv lint --help` is help.
        if let Some(asked) = Request::about_itself(&resolved) {
            return Ok(asked);
        }
        let findings = lint(&records, &resolved);
        if report_problems(&findings, &Request::tolerance(&resolved)) > 0 {
            return Err("that is not an invocation argenv takes; see `argenv --help`".into());
        }
        Request::read(&resolved)
    }

    /// How strictly this invocation is read: as the tool read it before it was declared. A flag
    /// that belongs to another command is a warning, and `lint` and `usage`, which ignored what
    /// followed their document, still do. A flag with no command to run is still refused.
    fn tolerance(resolved: &Resolution) -> LintPolicy {
        let policy = LintPolicy::default().out_of_scope_flags(Severity::Warning);
        match Contract::command(resolved) {
            None => LintPolicy::default(),
            Some(Command::Lint | Command::Usage) => policy.unknown_flags(Severity::Warning),
            Some(_) => policy,
        }
    }

    /// `--help` or `--version`, when the invocation asks for one.
    fn about_itself(resolved: &Resolution) -> Option<Request> {
        if Contract::HELP.get_from(resolved) == Some(true) {
            Some(Request::Help)
        } else if Contract::VERSION.get_from(resolved) == Some(true) {
            Some(Request::Version)
        } else {
            None
        }
    }

    /// The request a resolved invocation makes.
    fn read(resolved: &Resolution) -> Result<Request, String> {
        let Some(command) = Contract::command(resolved) else {
            return Ok(Request::Help);
        };

        // What follows the command and comes before `--`: the operands.
        let positionals = resolved.positionals();
        let Some(operands) = positionals.get(1..positionals.len() - resolved.rest().len()) else {
            return Err("the command comes before `--`; see `argenv --help`".into());
        };
        let said = || Said {
            program: Contract::PROGRAM.get_from(resolved),
            about: Contract::ABOUT.get_from(resolved),
            date: Contract::DATE.get_from(resolved),
        };
        // How many operands each command takes is written here, as a pattern, and not in the
        // contract: argenv's contract has no variadic operand (`check PATH...`) and no tail
        // (what follows `--` in `lint`), so it cannot say it, and nothing derives it. A gap in
        // argenv, to be closed there; until then this match and `contract.rs` say it twice.
        match (command, operands) {
            (Command::Schema, []) => Ok(Request::Schema {
                output: Contract::OUTPUT.get_from(resolved),
            }),
            (Command::Check, documents) if !documents.is_empty() => Ok(Request::Check {
                documents: documents.to_vec(),
            }),
            (Command::Lint, [document, ..]) => Ok(Request::Lint {
                document: document.clone(),
                policy: if Contract::LENIENT.get_from(resolved) == Some(true) {
                    LintPolicy::lenient()
                } else {
                    LintPolicy::default()
                },
                argv: resolved.rest().to_vec(),
            }),
            (Command::Usage, [document, ..]) => Ok(Request::Usage {
                document: document.clone(),
            }),
            (Command::Completions, [_, document]) => Ok(Request::Completions {
                shell: Contract::SHELL
                    .get_from(resolved)
                    .ok_or("the shell is not one argenv completes for; see `argenv --help`")?,
                document: document.clone(),
                said: said(),
            }),
            (Command::Man, [document]) => Ok(Request::Man {
                document: document.clone(),
                said: said(),
            }),
            (command, _) => Err(format!(
                "`{}` is not given the arguments it takes; see `argenv --help`",
                command.token()
            )),
        }
    }
}
