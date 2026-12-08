//! Not a user-facing program: a program declared with argenv and nothing else, so `tests/door.rs`
//! can ask it, through its own `argenv` door, for its surface, and run its commands for their
//! answers.
#[path = "door_contract.rs"]
mod door_contract;

use argenv_resolve::*;
use door_contract::{Built, Cleaned, Command, Contract};

fn main() -> std::io::Result<()> {
    let resolved = Contract::parse_and_lint(OnProblems::FailOnError);
    match Contract::command(&resolved) {
        Some(Command::Build) => {
            let target = Contract::TARGET.get_from(&resolved).unwrap_or_default();
            Contract::BUILD.answer(&Built::of(&target), &resolved)
        }
        Some(Command::Clean) => Contract::CLEAN.answer(&Cleaned { removed: 3 }, &resolved),
        None => {
            println!("nothing to do");
            Ok(())
        }
    }
}
