//! The help text a contract implies: its inputs by group, each with its signature and summary.
use super::{model, Flag, Model, Program};
use crate::Record;
use std::collections::BTreeMap;

/// The usage text for `records`: each group, in name order, under its name in capitals; each
/// input on one line, its signature (or, for an input without an argument form, its variable
/// names) padded to 30 columns, then its summary.
pub fn usage(records: &[Record]) -> String {
    let mut groups: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for r in records {
        groups
            .entry(r.group.clone().unwrap_or_else(|| "options".into()))
            .or_default()
            .push(r);
    }
    let mut out = String::new();
    for (group, records) in groups {
        out.push_str(&format!("\n{}\n", group.to_uppercase()));
        for r in records {
            let signature = match r.usage() {
                s if s.is_empty() => r.env_names().join(", "),
                s => s,
            };
            let summary = r.summary.as_deref().unwrap_or("");
            out.push_str(&format!("    {signature:<30} {summary}\n"));
        }
    }
    out
}

/// What a person reads for `--help`: the program, its version and what it is; its commands, each
/// with its summary; how each is typed, with the flags and arguments scoped to it; then the
/// options every command takes ([`usage`] of the inputs that belong to no command).
///
/// Nothing is written twice: the commands are the program's own ([`Program::commands`]), and what
/// each takes is read from the inputs scoped to it, as the man page reads them.
pub fn help(program: &Program<'_>, records: &[Record]) -> String {
    let Model { flags, .. } = model(records);
    let mut out = program.name.to_string();
    if !program.version.is_empty() {
        out.push_str(&format!(" {}", program.version));
    }
    out.push('\n');
    if !program.about.is_empty() {
        out.push_str(&format!("{}\n", program.about));
    }

    let commands: Vec<(String, &str)> = program
        .commands
        .iter()
        .map(|command| {
            let mut words = vec![program.name.to_string(), command.name.to_string()];
            words.extend(
                flags
                    .iter()
                    .filter(|f| f.scope.iter().any(|s| s == command.name))
                    .map(|f| format!("[{}]", signature(f))),
            );
            words.extend(operands(records, command.name));
            (words.join(" "), command.summary)
        })
        .collect();
    if !commands.is_empty() {
        let width = program
            .commands
            .iter()
            .map(|c| c.name.len())
            .max()
            .unwrap_or(0);
        out.push_str("\nCOMMANDS\n");
        for command in program.commands {
            out.push_str(&format!(
                "    {:<width$}  {}\n",
                command.name, command.summary
            ));
        }
        out.push_str("\nUSAGE\n");
        for (words, _) in &commands {
            out.push_str(&format!("    {words}\n"));
        }
    }

    let everywhere: Vec<Record> = records
        .iter()
        .filter(|r| {
            r.subcommands.is_empty() && r.arg.as_ref().is_some_and(|a| a.position.is_none())
        })
        .cloned()
        .collect();
    out.push_str(&usage(&everywhere));
    out
}

/// The operands scoped to `command`, in order, as help writes them: the declared `value_name` as
/// it stands (text, not shell code, so `-- ARGS...` may be said), in brackets when optional.
fn operands(records: &[Record], command: &str) -> Vec<String> {
    let mut found: Vec<(u32, String)> = records
        .iter()
        .filter(|r| r.subcommands.iter().any(|s| s == command))
        .filter_map(|r| {
            let arg = r.arg.as_ref()?;
            let name = arg
                .value_name
                .clone()
                .unwrap_or_else(|| r.key.to_uppercase());
            let name = if r.required {
                name
            } else {
                format!("[{name}]")
            };
            Some((u32::from(arg.position?), name))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, name)| name).collect()
}

/// A flag as help writes it: `-o, --output <PATH>`.
fn signature(flag: &Flag) -> String {
    let mut spellings: Vec<String> = Vec::new();
    spellings.extend(flag.short.iter().map(|s| format!("-{s}")));
    spellings.extend(flag.long.iter().map(|l| format!("--{l}")));
    let mut out = spellings.join(", ");
    if flag.takes_value {
        out.push_str(&format!(" <{}>", flag.value_name));
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::generate::Surface;

    const DOCUMENT: &str = r#"{
        "contract_version": 1, "source": "app@1.0",
        "commands": [
            { "name": "run", "summary": "Run it." },
            { "name": "stop", "summary": "Stop it." }
        ],
        "inputs": [
            { "key": "verbose", "type": "bool", "summary": "Say more.",
              "arg": { "long": "verbose", "short": "v", "arity": 0 } },
            { "key": "force", "type": "bool", "subcommands": ["run"],
              "arg": { "long": "force", "arity": 0 } },
            { "key": "target", "type": "string", "required": true, "subcommands": ["run"],
              "arg": { "arity": 1, "position": 0, "value_name": "TARGET" } },
            { "key": "output", "type": "path", "subcommands": ["stop"],
              "arg": { "long": "output", "short": "o", "arity": 1, "value_name": "PATH" } }
        ]
    }"#;

    #[test]
    fn help_lists_each_command_with_what_it_takes_then_the_options_all_share() {
        let mut surface = Surface::from_document(DOCUMENT, "app.json").unwrap();
        surface.about = "Does things.".into();
        assert_eq!(
            surface.help(),
            "app 1.0\nDoes things.\n\
             \nCOMMANDS\n\
             \x20   run   Run it.\n\
             \x20   stop  Stop it.\n\
             \nUSAGE\n\
             \x20   app run [--force] TARGET\n\
             \x20   app stop [-o, --output <PATH>]\n\
             \nOPTIONS\n\
             \x20   -v, --verbose                  Say more.\n"
        );
    }

    #[test]
    fn help_says_an_operand_as_declared_and_brackets_it_when_optional() {
        let mut surface = Surface::from_document(DOCUMENT, "app.json").unwrap();
        surface.records[2].required = false;
        surface.records[2].arg.as_mut().unwrap().value_name = Some("-- ARGS...".into());
        assert!(
            surface
                .help()
                .contains("    app run [--force] [-- ARGS...]\n"),
            "{}",
            surface.help()
        );
    }

    #[test]
    fn help_shows_answer_as_only_when_a_command_answers() {
        let mut surface = Surface::from_document(DOCUMENT, "app.json").unwrap();
        surface.records = crate::with_answer_as(surface.records);
        assert!(
            !surface.help().contains("--answer-as"),
            "{}",
            surface.help()
        );
        surface.commands[0].answers = Some(serde_json::json!({ "type": "object" }));
        assert!(surface.help().contains("--answer-as"), "{}", surface.help());
    }

    #[test]
    fn help_of_a_program_with_no_commands_is_its_name_about_and_options() {
        let mut surface = Surface::from_document(DOCUMENT, "app.json").unwrap();
        surface.commands.clear();
        surface.records.retain(|r| r.subcommands.is_empty());
        assert_eq!(
            surface.help(),
            "app 1.0\napp command line\n\nOPTIONS\n    -v, --verbose                  Say more.\n"
        );
    }
}
