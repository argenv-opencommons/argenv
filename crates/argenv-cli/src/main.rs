//! `argenv` - emit and check ArgEnv contract documents.
//!
//! Its commands, flags and operands are declared once, in `contract.rs`; `argenv --help` prints
//! them, `argenv argenv man` and `argenv argenv completions SHELL` render them. `request.rs`
//! reads the invocation into a typed request and `commands.rs` does it.
mod commands;
mod contract;
mod request;

use request::Request;
use std::process::ExitCode;

fn main() -> ExitCode {
    match Request::of_this_run() {
        Ok(request) => request.run(),
        Err(refusal) => {
            eprintln!("argenv: {refusal}");
            ExitCode::from(2)
        }
    }
}
