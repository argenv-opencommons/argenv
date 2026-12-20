//! Resolve an [`argenv`] contract against a real invocation — argv and
//! envp — with precedence, defaults, and linting.
//!
//! `argenv` declares what a program accepts, as data, and does not read
//! argv or envp at all. This crate is the other half: it depends on
//! `argenv` for [`Input`]/[`Record`] and adds exactly the runtime concern
//! `argenv` deliberately leaves out. A program's contract never needs to
//! know how it gets resolved; this crate never needs to know anything
//! `argenv` doesn't already say.
//!
//! Re-exports everything from `argenv`, so `use argenv_resolve::*;` is the
//! only import most consumers ever need.
//!
//! # The common case
//!
//! ```
//! use argenv_resolve::*;
//!
//! contract! {
//!     LOG_LEVEL: LogLevel = Input {
//!         key:     "log_level",
//!         ty:      Type::Enum,
//!         default: Some(LogLevel::Info),
//!         allowed: LogLevel::TOKENS,
//!         env:     Some(Env::new("APP_LOG_LEVEL")),
//!         arg:     Some(Arg { value_name: "LEVEL", ..Arg::pair("log-level", 'l') }),
//!         summary: "Log verbosity.",
//!         ..Input::EMPTY
//!     };
//! }
//!
//! // In main(): let resolved = Contract::parse_and_lint(OnProblems::FailOnError);
//! let args = vec!["--log-level".to_string(), "warn".to_string()];
//! let env = std::collections::BTreeMap::new();
//! let resolved = Invocation { args: &args, env: &env }.resolve(&Contract::records());
//!
//! assert_eq!(Contract::LOG_LEVEL.get_from(&resolved), Some(LogLevel::Warn));
//! assert_eq!(resolved.source("log_level"), Some(Source::Arg));
//! ```
//!
//! # Reading this crate
//!
//! * [`contract!`] — declare a contract and get `records()`, `problems()`,
//!   and `parse_and_lint()` generated for you. Start here.
//! * [`parse()`] — the one-liner: read process argv+env, resolve, done.
//! * [`Invocation`], [`Resolution`], [`Source`] — resolving argv and envp
//!   directly, with provenance for every value. Use this in tests, to
//!   inject specific args/env rather than mutating global process state.
//! * [`lint()`] — what an invocation gets wrong.
//! * [`OnProblems`], [`handle_problems()`] — named policies for what to do
//!   about it, instead of a hand-rolled loop per project.
//! * [`InputResolveExt`] — the trait giving [`Input`] its `get`/`get_from`/
//!   etc. methods. Implemented for every `Input<T, C>`; you will not
//!   usually name this trait directly, just `use argenv_resolve::*;`.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Declare a program's invocation surface as a typed contract.
///
/// Generates a `Contract` struct with one `pub const` per input, plus
/// `records()`, `problems()`, and `parse_and_lint()` — the three things every
/// consumer needs and would otherwise write by hand for each project.
///
/// # Usage
///
/// ```
/// use argenv_resolve::*;
///
/// contract! {
///     /// Verbosity level — both a flag and an env var.
///     LOG_LEVEL: LogLevel = Input {
///         key:     "log_level",
///         ty:      Type::Enum,
///         default: Some(LogLevel::Info),
///         allowed: LogLevel::TOKENS,
///         env:     Some(Env::new("APP_LOG_LEVEL")),
///         arg:     Some(Arg { value_name: "LEVEL", ..Arg::pair("log-level", 'l') }),
///         summary: "Log verbosity.",
///         ..Input::EMPTY
///     };
///
///     /// HDR output switch.
///     HDR: bool = Input {
///         key:     "hdr",
///         ty:      Type::Bool,
///         default: Some(false),
///         env:     Some(Env::new("APP_HDR")),
///         arg:     Some(Arg { negatable: true, ..Arg::long("hdr") }),
///         summary: "Expose HDR output to the application.",
///         ..Input::EMPTY
///     };
/// }
///
/// let p = Contract::problems();
/// assert!(p.is_empty(), "{p:#?}");
///
/// // In main(), one line resolves and enforces the policy:
/// // let resolved = Contract::parse_and_lint(OnProblems::FailOnError);
/// // let level = Contract::LOG_LEVEL.get_from_or_default(&resolved);
/// ```
///
/// # Commands, and what each answers with
///
/// A `commands ENUM { ... }` block before the inputs is the contract's only declaration of the
/// program's commands: each its variant, its constant, its word, its summary, and the type it
/// answers with ([`Command`], feature `answers`; none written, it answers with nothing). From it
/// `contract!` derives the enum, the dispatch positional (`Contract::COMMAND`, the first
/// argument), `Contract::command(&resolved)`, and the commands of the contract, the man page and
/// completions - nothing lists them a second time:
///
/// ```
/// # #[cfg(feature = "answers")] mod example {
/// use argenv_resolve::schemars::JsonSchema;
/// use argenv_resolve::*;
///
/// #[derive(serde::Serialize, JsonSchema)]
/// #[schemars(crate = "argenv_resolve::schemars")]
/// pub struct Listing { items: Vec<String> }
///
/// contract! {
///     commands Command {
///         List => LIST: Listing = "list", "List the items.";
///         Clean => CLEAN = "clean", "Remove them all.";
///     }
///     VERBOSE: bool, Command = Input { key: "verbose", ty: Type::Bool,
///         arg: Some(Arg::long("verbose")), subcommands: &[Command::List], ..Input::EMPTY };
/// }
///
/// pub fn check() {
///     assert!(Contract::problems().is_empty(), "{:?}", Contract::problems());
///     let listing = Listing { items: vec!["a".into()] };
///     assert_eq!(Contract::LIST.render(&listing, door::Format::Text), "items\t[\"a\"]\n");
///     assert_eq!(Contract::commands()[0].answers.as_ref().unwrap()["type"], "object");
///     assert_eq!(Contract::commands()[1].answers, None);
///     assert_eq!(Command::TOKENS, &["list", "clean"]);
///     let args = vec!["clean".to_string()];
///     let env = std::collections::BTreeMap::new();
///     let resolved = Invocation { args: &args, env: &env }.resolve(&Contract::records());
///     assert_eq!(Contract::command(&resolved), Some(Command::Clean));
/// }
/// # }
/// # #[cfg(feature = "answers")] example::check();
/// ```
///
/// # What is generated
///
/// - `pub struct Contract;`
/// - `impl Contract { pub const $ID: Input<$T, ..> = ...; ... }` — one typed
///   constant per input, carrying both its declaration and (via
///   [`InputResolveExt`]) its accessor.
/// - one `pub const` per command, a [`Command`] whose `answer` ([`CommandAnswerExt`]) writes
///   its answer as EDN, JSON or text, and `Contract::commands() -> Vec<CommandRecord>`, each
///   with the schema of its answer (empty when the program declares none).
/// - `Contract::records() -> Vec<Record>` — every input as a portable contract record, then
///   `--answer-as` ([`answer_as_record`]), and last the program's own door ([`door_record`]).
/// - `Contract::surface()` and `Contract::open_door()` — the program as its door renders it,
///   and the door: run as `prog argenv contract|usage|man|completions SHELL`, the program
///   prints its own surface and exits ([`door`]).
/// - `Contract::problems() -> Vec<String>` — every declaration error across
///   the contract (per-input `check()`, plus `check_unique`). Call this in a
///   test so a bad declaration fails the build rather than a user's launch.
/// - `Contract::parse_and_lint(policy: OnProblems) -> Resolution` — opens the
///   door, then reads the process argv and env, resolves, lints, and applies the given policy.
///   The one call that replaces manual `parse` + `lint` + error-loop wiring.
#[macro_export]
macro_rules! contract {
    // What every contract generates: the inputs, and what the commands block (when there is
    // one) derived - its constants, its records, and the dispatch positional.
    (
        @contract
        consts { $($consts:tt)* }
        commands { $($commands:tt)* }
        dispatch { $($dispatch:tt)* }
        $( $(#[$m:meta])* $id:ident : $t:ty $(, $c:ty)? = $body:expr ; )+
    ) => {
        /// This program's invocation surface, declared as typed constants.
        pub struct Contract;

        impl Contract {
            $($consts)*

            // The optional `, $c:ty` is the input's subcommand-enum
            // parameter (see `Input::subcommands`) - omitted, it defaults to
            // `NoCommand` exactly as writing `Input<$t>` by hand would.
            $( $(#[$m])* pub const $id: $crate::Input<$t $(, $c)?> = $body; )+

            /// Every command, with the schema of what it answers with
            /// ([`$crate::Command`]); empty when the program declares none.
            pub fn commands() -> Vec<$crate::CommandRecord> {
                vec![ $($commands)* ]
            }

            /// Every input projected to a portable [`$crate::Record`].
            ///
            /// Hand this to [`$crate::lint`], [`$crate::document`], or any
            /// tool that works from the cross-language contract. The last is
            /// the program's own door ([`$crate::with_door`]), when it has one;
            /// it is opened by `parse_and_lint`, or by `open_door` in a program
            /// that resolves otherwise.
            pub fn records() -> Vec<$crate::Record> {
                $crate::with_door($crate::with_answer_as(vec![
                    $($dispatch)*
                    $( Contract::$id.to_record() ),+
                ]))
            }

            /// This program as its door renders it: its records, and what Cargo
            /// says of it - the binary's name (the package's, when the contract is
            /// declared outside a binary), its version and its description. Built
            /// without Cargo, the name is `program` and the rest empty.
            pub fn surface() -> $crate::generate::Surface {
                let name = match (option_env!("CARGO_BIN_NAME"), option_env!("CARGO_PKG_NAME")) {
                    (Some(name), _) | (None, Some(name)) => name,
                    (None, None) => "program",
                };
                $crate::generate::Surface {
                    name: name.to_string(),
                    version: option_env!("CARGO_PKG_VERSION").unwrap_or("").to_string(),
                    about: option_env!("CARGO_PKG_DESCRIPTION").unwrap_or("").to_string(),
                    date: String::new(),
                    records: Contract::records(),
                    commands: Contract::commands(),
                }
            }

            /// Open the program's own door: when run as `prog argenv ...`, print
            /// the surface asked for and exit ([`$crate::door::open_with`]), or,
            /// asked `prog argenv answer ...`, run with the answer's format chosen.
            /// `parse_and_lint` does this first.
            pub fn open_door() {
                let surface = Contract::surface();
                surface.with_program(|program, records| {
                    $crate::door::open_with(program, records, &surface.commands)
                });
            }

            /// Every declaration error across the whole contract.
            ///
            /// Empty means valid. Call this once at startup (or in a test)
            /// so a bad declaration fails loudly rather than silently doing
            /// the wrong thing at runtime.
            pub fn problems() -> Vec<String> {
                let mut v = Vec::new();
                $( v.extend(Contract::$id.check()); )+
                v.extend($crate::check_unique(&Contract::records()));
                v.extend($crate::check_commands(&Contract::commands()));
                v
            }

            /// Parse the process argv and env, lint the result, and apply
            /// the given policy — all in one call.
            ///
            /// Panics on declaration errors (bugs in this program, not user
            /// input) before touching argv/env, so they never reach production.
            /// Applies `policy` to invocation problems (user mistakes).
            pub fn parse_and_lint(policy: $crate::OnProblems) -> $crate::Resolution {
                Contract::parse_and_lint_with(policy, &$crate::LintPolicy::default())
            }

            /// [`Self::parse_and_lint`] with this program's own [`LintPolicy`]:
            /// which findings are errors and which are only warnings. The default
            /// treats a misspelled flag or variable as an error.
            pub fn parse_and_lint_with(
                on: $crate::OnProblems,
                lint_policy: &$crate::LintPolicy,
            ) -> $crate::Resolution {
                let p = Contract::problems();
                assert!(p.is_empty(), "declaration errors: {p:#?}");
                Contract::open_door();
                let resolved = $crate::parse(&Contract::records());
                $crate::handle_problems_with(
                    &$crate::lint(&Contract::records(), &resolved),
                    on,
                    lint_policy,
                );
                resolved
            }
        }
    };

    // A contract without commands.
    ( $( $(#[$m:meta])* $id:ident : $t:ty $(, $c:ty)? = $body:expr ; )+ ) => {
        $crate::contract! {
            @contract
            consts {}
            commands {}
            dispatch {}
            $( $(#[$m])* $id : $t $(, $c)? = $body ; )+
        }
    };

    // A contract with commands: the block is their only declaration. The enum, the dispatch
    // positional (`command`, the first argument), its parsing, and each command's constant are
    // derived from it.
    (
        commands $e:ident {
            $(
                $(#[$cm:meta])*
                $v:ident => $cid:ident $(: $ca:ty)? = $cname:literal, $csummary:literal ;
            )+
        }
        $( $(#[$m:meta])* $id:ident : $t:ty $(, $c:ty)? = $body:expr ; )+
    ) => {
        /// This program's commands, as its contract declares them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $e {
            $( $(#[$cm])* $v, )+
        }

        impl $e {
            /// Every command's word, in the order declared.
            pub const TOKENS: &'static [&'static str] = &[ $( $cname ),+ ];

            /// The word typed to run this command.
            pub const fn token(self) -> &'static str {
                match self { $( $e::$v => $cname, )+ }
            }
        }

        impl $crate::FromRaw for $e {
            fn from_raw(s: &str) -> Option<$e> {
                match s.trim() {
                    $( $cname => Some($e::$v), )+
                    _ => None,
                }
            }
        }

        impl $crate::__serde::Serialize for $e {
            fn serialize<S: $crate::__serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.token())
            }
        }

        $crate::contract! {
            @contract
            consts {
                // A command's optional `: $ca:ty` is the type it answers with -
                // omitted, it answers with `Nothing`, as `Command<>` says.
                $(
                    $(#[$cm])*
                    pub const $cid: $crate::Command<$($ca)?> = $crate::Command {
                        name: $cname,
                        summary: $csummary,
                        answers: ::core::marker::PhantomData,
                    };
                )+

                /// The command to run: the first argument, derived from the commands block.
                pub const COMMAND: $crate::Input<$e> = $crate::Input {
                    key: "command",
                    ty: $crate::Type::Enum,
                    allowed: $e::TOKENS,
                    arg: Some($crate::Arg { value_name: "COMMAND", ..$crate::Arg::positional(0) }),
                    summary: "The command to run.",
                    ..$crate::Input::EMPTY
                };

                /// The command this invocation runs, if it names one.
                pub fn command(resolved: &$crate::Resolution) -> Option<$e> {
                    $crate::InputResolveExt::get_from(&Contract::COMMAND, resolved)
                }
            }
            commands { $( Contract::$cid.to_record(), )+ }
            dispatch { Contract::COMMAND.to_record(), }
            $( $(#[$m])* $id : $t $(, $c)? = $body ; )+
        }
    };
}

#[doc(hidden)]
pub use serde as __serde;

pub mod door;
mod ext;
pub mod generate;
mod invocation;
mod lint;
mod problems;
mod source;

pub use argenv::*;
pub use ext::{answer_as, CommandAnswerExt, InputResolveDefaultExt, InputResolveExt};
pub use invocation::{Invocation, Resolution, Resolved, Source};
pub use lint::{lint, Finding, LintPolicy, Severity};
pub use problems::{handle_problems, handle_problems_with, report_problems, OnProblems};
pub use source::{EnvSource, ProcessEnv};

/// Parse the current process's argument vector and environment against a
/// declared model, returning a fully resolved [`Resolution`].
///
/// This is the one-liner for the common case — no manual argv slicing,
/// no `Invocation` construction, no `ProcessEnv` import needed:
///
/// ```no_run
/// # use argenv_resolve::*;
/// # pub const HOST: Input<String> = Input {
/// #     key: "host", ty: Type::String,
/// #     env: Some(Env::new("APP_HOST")),
/// #     arg: Some(Arg { value_name: "HOST", ..Arg::long("host") }),
/// #     ..Input::EMPTY
/// # };
/// let model = vec![HOST.to_record()];
/// let resolution = argenv_resolve::parse(&model);
/// let host = HOST.get_from(&resolution);
/// ```
///
/// For tests, inject specific args and env via [`Invocation`] directly
/// rather than mutating global process state.
pub fn parse(model: &[Record]) -> Resolution {
    let args: Vec<String> = std::env::args().skip(1).collect();
    Invocation {
        args: &args,
        env: &ProcessEnv,
    }
    .resolve(model)
}
