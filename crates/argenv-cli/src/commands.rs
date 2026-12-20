//! What each request does: reads the documents it is given, asks the libraries, prints, and says
//! how it went. The imperative shell around `argenv` and `argenv-resolve`; what a document means
//! and what a contract implies are theirs.
use crate::contract::Contract;
use crate::request::{Request, Said};
use argenv::contract;
use argenv_resolve::generate::{self, GenerateError, Program, Shell, Surface};
use argenv_resolve::{lint, report_problems, Invocation, LintPolicy, ProcessEnv, Record};
use serde_json::Value;
use std::path::Path;
use std::process::ExitCode;

impl Request {
    /// Do what was asked; the exit status says how it went (0, 1 for a failure, 2 for a request
    /// that cannot be made).
    pub fn run(self) -> ExitCode {
        match self {
            Request::Help => help(),
            Request::Version => version(),
            Request::Schema { output } => schema(output.as_deref()),
            Request::Check { documents } => check(&documents),
            Request::Lint {
                document,
                policy,
                argv,
            } => lint_invocation(&document, &policy, &argv),
            Request::Usage { document } => usage(&document),
            Request::Completions {
                shell,
                document,
                said,
            } => completions(shell, &document, said),
            Request::Man { document, said } => man(&document, said),
        }
    }
}

/// Say why on standard error, and end with `status`.
fn refuse(message: impl std::fmt::Display, status: u8) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(status)
}

fn help() -> ExitCode {
    print!("{}", Contract::surface().help());
    ExitCode::SUCCESS
}

fn version() -> ExitCode {
    println!("argenv {}", env!("CARGO_PKG_VERSION"));
    ExitCode::SUCCESS
}

/// The JSON Schema contract, printed or written to a path.
fn schema(output: Option<&str>) -> ExitCode {
    let text = serde_json::to_string_pretty(&contract::json_schema()).expect("schema serialises");
    let Some(path) = output else {
        println!("{text}");
        return ExitCode::SUCCESS;
    };
    match write_schema(path, &text) {
        Ok(()) => {
            eprintln!("wrote {path}");
            ExitCode::SUCCESS
        }
        Err(message) => refuse(message, 1),
    }
}

/// `text` in the file at `path`, whose folders are made first; what cannot be done is said.
fn write_schema(path: &str, text: &str) -> Result<(), String> {
    if let Some(dir) = Path::new(path)
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
    {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("argenv: cannot create {}: {e}", dir.display()))?;
    }
    std::fs::write(path, format!("{text}\n"))
        .map_err(|e| format!("argenv: cannot write {path}: {e}"))
}

/// Every document checked, each reported; fails if any is not well formed.
fn check(documents: &[String]) -> ExitCode {
    let mut failed = false;
    for path in documents {
        match check_document(path) {
            Ok(inputs) => println!("{path}: ok ({inputs} inputs)"),
            Err(problems) => {
                for problem in problems {
                    eprintln!("{path}: {problem}");
                }
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The number of inputs of the document at `path`, or what is wrong with it.
fn check_document(path: &str) -> Result<usize, Vec<String>> {
    let text = std::fs::read_to_string(path).map_err(|e| vec![format!("cannot read: {e}")])?;
    let doc: Value = serde_json::from_str(&text).map_err(|e| vec![format!("invalid JSON: {e}")])?;
    let problems = contract::check_document(&doc);
    if problems.is_empty() {
        Ok(doc
            .get("inputs")
            .and_then(Value::as_array)
            .map_or(0, Vec::len))
    } else {
        Err(problems)
    }
}

/// Whether `argv`, with the variables this process has, satisfies the document's contract.
fn lint_invocation(document: &str, policy: &LintPolicy, argv: &[String]) -> ExitCode {
    let records = match read_surface(document) {
        Ok(surface) => surface.records,
        Err(message) => return refuse(message, 1),
    };
    let resolution = Invocation {
        args: argv,
        env: &ProcessEnv,
    }
    .resolve(&records);
    let findings = lint(&records, &resolution);
    if findings.is_empty() {
        println!("invocation satisfies {} declared inputs", records.len());
        return ExitCode::SUCCESS;
    }
    if report_problems(&findings, policy) > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The help text the document's contract implies, so documentation has one source.
fn usage(document: &str) -> ExitCode {
    match read_surface(document) {
        Ok(surface) => {
            print!("{}", generate::usage(&surface.records));
            ExitCode::SUCCESS
        }
        Err(message) => refuse(message, 1),
    }
}

/// The completions for `shell` the document's contract implies.
fn completions(shell: Shell, document: &str, said: Said) -> ExitCode {
    generated(document, said, |program, records| {
        generate::completions(shell, program, records)
    })
}

/// The man page the document's contract implies.
fn man(document: &str, said: Said) -> ExitCode {
    generated(document, said, generate::man_page)
}

/// What `render` makes of the program the document describes, as `said` names it.
fn generated(
    document: &str,
    said: Said,
    render: impl FnOnce(&Program<'_>, &[Record]) -> Result<String, GenerateError>,
) -> ExitCode {
    let surface = match read_surface(document) {
        Ok(surface) => surface,
        Err(message) => return refuse(message, 1),
    };
    let surface = match surface.described(said.program, said.about, said.date) {
        Ok(surface) => surface,
        Err(e) => return refuse(format!("argenv: {e}"), 2),
    };
    match surface.with_program(render) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => refuse(format!("argenv: {e}"), 1),
    }
}

/// The document at `path`, read once.
fn read_surface(path: &str) -> Result<Surface, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: cannot read: {e}"))?;
    Surface::from_document(&text, path).map_err(|e| format!("{path}: {e}"))
}
