//! Not a user-facing program: a program declared with argenv and nothing else, so `tests/door.rs`
//! can ask it, through its own `argenv` door, for its surface.
#[path = "door_contract.rs"]
mod door_contract;

use argenv_resolve::*;
use door_contract::{Command, Contract};

fn main() {
    let resolved = Contract::parse_and_lint(OnProblems::FailOnError);
    match Contract::COMMAND.get_from(&resolved) {
        Some(Command::Build) => println!("build {:?}", Contract::TARGET.get_from(&resolved)),
        Some(Command::Clean) => println!("clean"),
        None => println!("nothing to do"),
    }
}
