//! The command-line tool, and the artifacts committed to this repository.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_argenv")
}
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}
fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .env_clear()
        .output()
        .expect("runs")
}
fn run_with_env(args: &[&str], vars: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(bin());
    cmd.args(args).env_clear();
    for (k, v) in vars {
        cmd.env(k, v);
    }
    cmd.output().expect("runs")
}
fn write_temp(name: &str, v: &serde_json::Value) -> PathBuf {
    let p = std::env::temp_dir().join(format!("argenv-test-{name}.json"));
    std::fs::write(&p, serde_json::to_vec_pretty(v).unwrap()).unwrap();
    p
}

fn valid_document() -> serde_json::Value {
    serde_json::json!({
        "contract_version": 1,
        "source": "app@test",
        "precedence": ["arg", "env", "default"],
        "inputs": [
            { "key": "hdr", "type": "bool", "stability": "stable",
              "env": { "name": "APP_HDR" },
              "arg": { "long": "hdr", "arity": 0, "negatable": true, "repeatable": false } },
            { "key": "log_level", "type": "enum", "stability": "stable",
              "allowed": ["info", "warn"], "since": "1.0", "reviewed": "2026-01-01",
              "env": { "name": "APP_LOG_LEVEL" },
              "arg": { "long": "log-level", "short": "l", "arity": 1,
                       "value_name": "LEVEL", "negatable": false, "repeatable": false } }
        ]
    })
}

#[test]
fn schema_prints_the_contract() {
    let out = run(&["schema"]);
    assert!(out.status.success());
    let s: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(s["$schema"], "https://json-schema.org/draft/2020-12/schema");
    assert!(s["properties"]["inputs"]["items"]["properties"]["key"].is_object());
    assert!(
        s["definitions"]["ArgBinding"].is_object(),
        "bindings are described"
    );
}

#[test]
fn help_and_version_succeed_and_an_unknown_command_does_not() {
    for flag in ["--help", "-h", "--version", "-V"] {
        assert!(run(&[flag]).status.success(), "{flag}");
    }
    assert_eq!(run(&["frobnicate"]).status.code(), Some(2));
}

#[test]
fn the_committed_schema_is_the_one_this_model_produces() {
    let committed =
        std::fs::read_to_string(repo().join("schema/argenv-contract.v1.schema.json")).unwrap();
    let fresh = String::from_utf8(run(&["schema"]).stdout).unwrap();
    assert_eq!(
        committed.trim(),
        fresh.trim(),
        "the committed schema is stale: regenerate it with `argenv schema -o …`"
    );
}

#[test]
fn the_published_api_copy_matches_the_committed_schema() {
    let root = repo();
    let a = std::fs::read_to_string(root.join("schema/argenv-contract.v1.schema.json")).unwrap();
    let b = std::fs::read_to_string(root.join("api/v1/contract.schema.json")).unwrap();
    assert_eq!(
        a.trim(),
        b.trim(),
        "api/v1/contract.schema.json is out of date"
    );
}

#[test]
fn the_published_example_is_a_valid_document() {
    let example = repo().join("api/v1/example.json");
    let out = run(&["check", example.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn check_accepts_a_wellformed_document() {
    let p = write_temp("ok", &valid_document());
    let out = run(&["check", p.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("2 inputs"));
}

/// A named way of corrupting a document, so each case reads as a sentence.
type Mutation = (&'static str, fn(&mut serde_json::Value));

#[test]
fn check_rejects_every_kind_of_malformed_entry() {
    let cases: &[Mutation] = &[
        ("unknown type", |d| {
            d["inputs"][0]["type"] = serde_json::json!("nonsense")
        }),
        ("unknown stability", |d| {
            d["inputs"][0]["stability"] = serde_json::json!("sorta")
        }),
        ("malformed version", |d| {
            d["inputs"][1]["since"] = serde_json::json!("1.x")
        }),
        ("malformed date", |d| {
            d["inputs"][1]["reviewed"] = serde_json::json!("2026-13-45")
        }),
        ("missing key", |d| {
            d["inputs"][0].as_object_mut().unwrap().remove("key");
        }),
        ("enum without tokens", |d| {
            d["inputs"][1]["allowed"] = serde_json::json!([])
        }),
        ("deprecated without details", |d| {
            d["inputs"][0]["stability"] = serde_json::json!("deprecated")
        }),
        ("wrong contract version", |d| {
            d["contract_version"] = serde_json::json!(99)
        }),
        ("no binding at all", |d| {
            let o = d["inputs"][0].as_object_mut().unwrap();
            o.remove("env");
            o.remove("arg");
        }),
        ("arg without arity", |d| {
            d["inputs"][0]["arg"]
                .as_object_mut()
                .unwrap()
                .remove("arity");
        }),
        ("impossible arity", |d| {
            d["inputs"][0]["arg"]["arity"] = serde_json::json!(7)
        }),
        ("flag claimed twice", |d| {
            d["inputs"][1]["arg"]["long"] = serde_json::json!("hdr")
        }),
        ("variable claimed twice", |d| {
            d["inputs"][1]["env"]["name"] = serde_json::json!("APP_HDR")
        }),
    ];
    for (label, mutate) in cases {
        let mut doc = valid_document();
        mutate(&mut doc);
        let p = write_temp("bad", &doc);
        let out = run(&["check", p.to_str().unwrap()]);
        assert!(!out.status.success(), "`{label}` should have been rejected");
    }
}

#[test]
fn check_accepts_the_subcommands_field_the_model_itself_emits() {
    let mut doc = valid_document();
    doc["inputs"][0]["subcommands"] = serde_json::json!(["create", "delete"]);
    let p = write_temp("subcommands", &doc);
    let out = run(&["check", p.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn check_recognises_every_field_the_schema_declares() {
    // The list of known fields is read from the schema, so a field added to the model can
    // never be rejected by the tool that validates the model's own documents.
    let schema = argenv::contract::json_schema();
    let fields: Vec<String> = schema["properties"]["inputs"]["items"]["properties"]
        .as_object()
        .expect("the schema describes a record's fields")
        .keys()
        .cloned()
        .collect();
    assert!(
        fields.iter().any(|f| f == "subcommands"),
        "the schema should describe `subcommands`: {fields:?}"
    );
    for field in fields {
        let mut doc = valid_document();
        doc["inputs"][0][&field] = serde_json::Value::Null;
        let p = write_temp(&format!("field-{field}"), &doc);
        let out = run(&["check", p.to_str().unwrap()]);
        assert!(
            !String::from_utf8_lossy(&out.stderr).contains("unrecognised field"),
            "`{field}` is in the schema but check does not recognise it"
        );
    }
}

#[test]
fn check_flags_an_unrecognised_field_so_a_typo_is_visible() {
    let mut doc = valid_document();
    doc["inputs"][0]["sumary"] = serde_json::json!("misspelled");
    let p = write_temp("typo-field", &doc);
    let out = run(&["check", p.to_str().unwrap()]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("unrecognised field"));
}

#[test]
fn lint_checks_arguments_and_environment_together() {
    let p = write_temp("lint", &valid_document());
    let path = p.to_str().unwrap();

    let ok = run_with_env(&["lint", path, "--", "--log-level", "warn"], &[]);
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );

    let bad_arg = run_with_env(&["lint", path, "--", "--log-level", "loud"], &[]);
    assert!(
        !bad_arg.status.success(),
        "an out-of-domain argument must fail"
    );

    let bad_env = run_with_env(&["lint", path], &[("APP_HDR", "perhaps")]);
    assert!(
        !bad_env.status.success(),
        "an out-of-domain variable must fail"
    );
}

#[test]
fn lint_fails_on_a_typo_in_either_surface_by_default() {
    let p = write_temp("lint-typo", &valid_document());
    let path = p.to_str().unwrap();

    let flag = run_with_env(&["lint", path, "--", "--log-levl", "warn"], &[]);
    let stderr = String::from_utf8_lossy(&flag.stderr);
    assert!(stderr.contains("did you mean --log-level"), "{stderr}");
    assert!(
        stderr.contains("error:"),
        "a typo'd flag is an error: {stderr}"
    );
    assert!(!flag.status.success());

    let var = run_with_env(&["lint", path], &[("APP_LOG_LEVL", "warn")]);
    let stderr = String::from_utf8_lossy(&var.stderr);
    assert!(stderr.contains("did you mean APP_LOG_LEVEL"), "{stderr}");
    assert!(!var.status.success(), "a typo'd variable is an error too");
}

#[test]
fn lint_lenient_reports_typos_as_warnings_and_succeeds() {
    let p = write_temp("lint-lenient", &valid_document());
    let path = p.to_str().unwrap();

    let flag = run_with_env(
        &["lint", "--lenient", path, "--", "--log-levl", "warn"],
        &[],
    );
    let stderr = String::from_utf8_lossy(&flag.stderr);
    assert!(
        stderr.contains("warning:") && stderr.contains("did you mean --log-level"),
        "{stderr}"
    );
    assert!(flag.status.success(), "lenient: reported, not fatal");

    let var = run_with_env(&["lint", "--lenient", path], &[("APP_LOG_LEVL", "warn")]);
    assert!(String::from_utf8_lossy(&var.stderr).contains("warning:"));
    assert!(var.status.success());
}

#[test]
fn lint_lenient_is_not_lenient_about_values() {
    let p = write_temp("lint-lenient-value", &valid_document());
    let out = run_with_env(
        &[
            "lint",
            "--lenient",
            p.to_str().unwrap(),
            "--",
            "--log-level",
            "loud",
        ],
        &[],
    );
    assert!(
        !out.status.success(),
        "an out-of-domain value is an error under any policy"
    );
}

/// A contract where `--dry-run` belongs to `create` and `--force` to `delete`.
fn scoped_document() -> serde_json::Value {
    serde_json::json!({
        "contract_version": 1,
        "source": "app@test",
        "precedence": ["arg", "env", "default"],
        "inputs": [
            { "key": "dry_run", "type": "bool", "stability": "stable", "subcommands": ["create"],
              "arg": { "long": "dry-run", "arity": 0, "negatable": false, "repeatable": false } },
            { "key": "force", "type": "bool", "stability": "stable", "subcommands": ["delete"],
              "arg": { "long": "force", "arity": 0, "negatable": false, "repeatable": false } }
        ]
    })
}

#[test]
fn lint_fails_on_a_flag_given_to_a_subcommand_it_does_not_belong_to() {
    let p = write_temp("lint-scope", &scoped_document());
    let path = p.to_str().unwrap();

    let wrong = run_with_env(&["lint", path, "--", "delete", "--dry-run"], &[]);
    let stderr = String::from_utf8_lossy(&wrong.stderr);
    assert!(
        !wrong.status.success(),
        "by default it is an error: {stderr}"
    );
    assert!(
        stderr.contains("--dry-run does not apply to `delete` (it applies to: create)"),
        "{stderr}"
    );

    let right = run_with_env(&["lint", path, "--", "create", "--dry-run"], &[]);
    assert!(
        right.status.success(),
        "{}",
        String::from_utf8_lossy(&right.stderr)
    );

    let lenient = run_with_env(
        &["lint", "--lenient", path, "--", "delete", "--dry-run"],
        &[],
    );
    assert!(lenient.status.success(), "a lenient project carries on");
    assert!(String::from_utf8_lossy(&lenient.stderr).contains("warning:"));
}

#[test]
fn completions_are_generated_for_every_shell_from_a_published_contract() {
    let p = write_temp("completions", &scoped_document());
    let path = p.to_str().unwrap();
    for (shell, needle) in [
        ("bash", "complete -F _app app"),
        ("zsh", "#compdef app"),
        ("fish", "complete -c app"),
        ("nushell", "export extern \"app create\""),
    ] {
        let out = run(&["completions", shell, path]);
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "{shell}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(text.contains(needle), "{shell} lacks `{needle}`:\n{text}");
        assert!(
            text.contains("dry-run") && text.contains("force"),
            "{shell}"
        );
    }
    // the commands come from the contract's own scoping
    let bash = run(&["completions", "bash", path]);
    let text = String::from_utf8_lossy(&bash.stdout);
    assert!(text.contains("create|delete)"), "{text}");
}

#[test]
fn completions_can_be_named_and_a_bad_request_is_refused_clearly() {
    let p = write_temp("completions-name", &scoped_document());
    let path = p.to_str().unwrap();
    let named = run(&["completions", "fish", path, "--program", "my-tool"]);
    assert!(String::from_utf8_lossy(&named.stdout).contains("complete -c my-tool"));

    assert_eq!(
        run(&["completions", "powershell", path]).status.code(),
        Some(2)
    );
    assert_eq!(run(&["completions", "bash"]).status.code(), Some(2));
    assert_eq!(
        run(&["completions", "bash", path, "--nope"]).status.code(),
        Some(2)
    );
    // a name that is not a plain name is never written into shell code
    let hostile = run(&["completions", "bash", path, "--program", "a;rm -rf ~"]);
    assert!(!hostile.status.success());
    assert!(
        hostile.stdout.is_empty(),
        "nothing is emitted for a refused name"
    );
    assert!(String::from_utf8_lossy(&hostile.stderr).contains("not a plain name"));
}

#[test]
fn man_renders_a_page_from_a_published_contract() {
    let p = write_temp("man", &scoped_document());
    let out = run(&[
        "man",
        p.to_str().unwrap(),
        "--date",
        "2026-10-23",
        "--about",
        "does things",
    ]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.starts_with(".TH APP 1 \"2026-10-23\" \"app test\""),
        "{text}"
    );
    assert!(text.contains("app \\- does things"), "{text}");
    assert!(text.contains("\\fB\\-\\-dry\\-run\\fR"), "{text}");
}

#[test]
fn lint_ignores_the_rest_of_the_environment() {
    let p = write_temp("lint-noise", &valid_document());
    let out = run_with_env(
        &["lint", p.to_str().unwrap()],
        &[("PATH", "/usr/bin"), ("HOME", "/root")],
    );
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("PATH"));
}

#[test]
fn usage_renders_help_from_the_contract() {
    let p = write_temp("usage", &valid_document());
    let out = run(&["usage", p.to_str().unwrap()]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("-l, --log-level <LEVEL>"), "{text}");
    assert!(text.contains("--hdr"), "{text}");
}

// ---------------------------------------------------------------------------------------------
// What every command prints and returns, for good argv and bad, pinned from the binary before it
// was declared with argenv (capture-refactor-compare): stdout, stderr and the exit code, whole.

/// What a run printed and returned.
#[derive(Debug, PartialEq)]
struct Ran {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn ran(dir: &Path, args: &[&str]) -> Ran {
    let out = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .env_clear()
        .output()
        .expect("runs");
    Ran {
        code: out.status.code(),
        stdout: String::from_utf8(out.stdout).expect("UTF-8"),
        stderr: String::from_utf8(out.stderr).expect("UTF-8"),
    }
}

/// A folder of its own, holding the documents the pinned runs read by relative name.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argenv-pin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let write = |file: &str, v: &serde_json::Value| {
        std::fs::write(dir.join(file), serde_json::to_vec_pretty(v).unwrap()).unwrap()
    };
    write("valid.json", &valid_document());
    write("scoped.json", &scoped_document());
    write(
        "empty.json",
        &serde_json::json!({ "contract_version": 1, "inputs": [] }),
    );
    write(
        "no-inputs.json",
        &serde_json::json!({ "contract_version": 1, "source": "app@1" }),
    );
    write(
        "wrong-version.json",
        &serde_json::json!({ "contract_version": 99, "source": "app@test", "inputs": [] }),
    );
    std::fs::write(dir.join("not-json.json"), "not json").unwrap();
    std::fs::write(dir.join("a-file"), "").unwrap();
    dir
}

/// `args` run in `dir` print `stdout` and `stderr` and return `code`.
#[track_caller]
fn pinned(dir: &Path, args: &[&str], code: i32, stdout: &str, stderr: &str) {
    assert_eq!(
        ran(dir, args),
        Ran {
            code: Some(code),
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        },
        "argenv {}",
        args.join(" ")
    );
}

const NOT_JSON: &str = "not-json.json: invalid JSON: expected ident at line 1 column 2\n";
const NO_FILE: &str = "nope.json: cannot read: No such file or directory (os error 2)\n";

#[test]
fn pinned_help_and_version() {
    let dir = scratch("help");
    let version = format!("argenv {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        pinned(&dir, &[flag], 0, &version, "");
    }
    let help = ran(&dir, &["--help"]);
    assert_eq!(help.code, Some(0));
    assert_eq!(help.stderr, "");
    for args in [&[][..], &["-h"]] {
        assert_eq!(ran(&dir, args), help, "{args:?}");
    }
    // Generated from the declaration (`src/contract.rs`); it was typed by hand, three times.
    assert_eq!(help.stdout, HELP);
    // as any command's `--help` is
    assert_eq!(ran(&dir, &["lint", "--help"]), help);
}

/// What `argenv --help` prints, whole: each command with its summary, how each is typed (the
/// flags and operands scoped to it), and the options all share.
const HELP: &str = concat!(
    "argenv ",
    env!("CARGO_PKG_VERSION"),
    "\n",
    "Emit and check ArgEnv contract documents.\n",
    "\n",
    "COMMANDS\n",
    "    schema       Emit the JSON Schema contract.\n",
    "    check        Validate contract documents.\n",
    "    lint         Check an invocation against a contract.\n",
    "    usage        Render the help text a contract implies.\n",
    "    completions  Shell completions a contract implies.\n",
    "    man          The man page a contract implies.\n",
    "    argenv       This program's own surface, rendered by itself.\n",
    "\n",
    "USAGE\n",
    "    argenv schema [-o, --output <PATH>]\n",
    "    argenv check PATH...\n",
    "    argenv lint [--lenient] PATH [-- ARGS...]\n",
    "    argenv usage PATH\n",
    "    argenv completions [--program <NAME>] [--about <TEXT>] [--date <YYYY-MM-DD>] SHELL PATH\n",
    "    argenv man [--program <NAME>] [--about <TEXT>] [--date <YYYY-MM-DD>] PATH\n",
    "    argenv argenv [RENDERING]\n",
    "\n",
    "OPTIONS\n",
    "    -h, --help                     Print this help.\n",
    "    -V, --version                  Print the version.\n",
);

/// What every request the contract does not allow ends with, after what is wrong with it.
const SEE_HELP: &str = "argenv: that is not an invocation argenv takes; see `argenv --help`\n";

#[test]
fn pinned_an_unknown_command_is_refused_with_the_commands_there_are_and_exits_2() {
    let dir = scratch("unknown");
    pinned(
        &dir,
        &["frobnicate"],
        2,
        "",
        &format!(
            "error: command (from argument) is `frobnicate`, which is invalid: accepted: \
             schema, check, lint, usage, completions, man\n{SEE_HELP}"
        ),
    );
    // a flag before the command is the contract's to place: it belongs to `lint`
    pinned(
        &dir,
        &["--lenient"],
        2,
        "",
        &format!("error: --lenient only applies to: lint\n{SEE_HELP}"),
    );
}

#[test]
fn argenv_is_asked_for_its_own_surface_through_its_door() {
    let dir = scratch("door");
    let usage = run_stdout(&dir, &["argenv", "usage"]);
    assert!(usage.contains("-o, --output <PATH>"), "{usage}");
    let page = run_stdout(&dir, &["argenv", "man"]);
    assert!(page.contains("\\fBlint\\fR"), "{page}");
    let contract = run_stdout(&dir, &["argenv", "contract"]);
    assert!(contract.contains("\"completions\""), "{contract}");
    pinned(&dir, &["argenv", "nonsense"], 2, "", "argenv argenv: `nonsense` is not a question the door knows\nusage: argenv contract [--format edn|json] | usage | man | completions bash|zsh|fish|nushell\n");
}

#[test]
fn flags_and_operands_are_read_wherever_the_contract_places_them() {
    let dir = scratch("placing");
    // before the command, and in the `--output=PATH` form
    pinned(
        &dir,
        &["--lenient", "lint", "valid.json"],
        0,
        "invocation satisfies 2 declared inputs\n",
        "",
    );
    pinned(
        &dir,
        &["schema", "--output=x.json"],
        0,
        "",
        "wrote x.json\n",
    );
    // Leniency the tool had before it was declared, kept: a flag that belongs to another command
    // is a warning, what follows `--` is ignored by every command but `lint`, and `usage` and
    // `lint` ignore what follows their document (the next change makes each of these exit 2).
    pinned(
        &dir,
        &["check", "--lenient", "valid.json"],
        0,
        "valid.json: ok (2 inputs)\n",
        "warning: --lenient does not apply to `check` (it applies to: lint)\n",
    );
    pinned(
        &dir,
        &["check", "valid.json", "--", "x"],
        0,
        "valid.json: ok (2 inputs)\n",
        "",
    );
    pinned(
        &dir,
        &["usage", "valid.json", "x"],
        0,
        "\nOPTIONS\n    --hdr                          \n    -l, --log-level <LEVEL>        \n",
        "",
    );
    pinned(
        &dir,
        &["lint", "valid.json", "x"],
        0,
        "invocation satisfies 2 declared inputs\n",
        "",
    );
    // `lint DOC --log-level warn`, the `--` forgotten: the flag is ignored, with a warning
    pinned(
        &dir,
        &["lint", "valid.json", "--log-level", "warn"],
        0,
        "invocation satisfies 2 declared inputs\n",
        "warning: --log-level is not a declared flag\n",
    );
    pinned(
        &dir,
        &["usage", "valid.json", "--bogus"],
        0,
        "\nOPTIONS\n    --hdr                          \n    -l, --log-level <LEVEL>        \n",
        "warning: --bogus is not a declared flag\n",
    );
    pinned(
        &dir,
        &["--", "schema"],
        2,
        "",
        "argenv: the command comes before `--`; see `argenv --help`\n",
    );
    // the document is the operand before `--`, never the first thing after it
    pinned(
        &dir,
        &["lint", "--", "--dry-run"],
        2,
        "",
        "argenv: `lint` is not given the arguments it takes; see `argenv --help`\n",
    );
}

#[test]
fn pinned_schema() {
    let dir = scratch("schema");
    let operands = "argenv: `schema` is not given the arguments it takes; see `argenv --help`\n";
    pinned(&dir, &["schema", "extra"], 2, "", operands);
    pinned(&dir, &["schema", "-o", "a", "b"], 2, "", operands);
    pinned(
        &dir,
        &["schema", "-o"],
        2,
        "",
        &format!("error: -o needs a value\n{SEE_HELP}"),
    );

    for flag in ["-o", "--output"] {
        pinned(
            &dir,
            &["schema", flag, "sub/dir/out.json"],
            0,
            "",
            "wrote sub/dir/out.json\n",
        );
    }
    let written = std::fs::read_to_string(dir.join("sub/dir/out.json")).unwrap();
    assert_eq!(written, format!("{}\n", run_stdout(&dir, &["schema"])));

    // a folder that cannot be made says so, naming it (it was once swallowed, and the failure
    // blamed the file), and the run fails
    let out = ran(&dir, &["schema", "-o", "a-file/x/out.json"]);
    assert_eq!(out.code, Some(1));
    assert!(out.stdout.is_empty());
    assert!(
        out.stderr
            .starts_with("argenv: cannot create a-file/x: Not a directory"),
        "{}",
        out.stderr
    );
    assert!(!dir.join("a-file/x").exists());
}

fn run_stdout(dir: &Path, args: &[&str]) -> String {
    let out = ran(dir, args);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    out.stdout.trim_end().to_string()
}

#[test]
fn pinned_check() {
    let dir = scratch("check");
    pinned(
        &dir,
        &["check"],
        2,
        "",
        &format!("error: documents is required but was not supplied\n{SEE_HELP}"),
    );
    pinned(&dir, &["check", "nope.json"], 1, "", NO_FILE);
    pinned(&dir, &["check", "not-json.json"], 1, "", NOT_JSON);
    pinned(
        &dir,
        &["check", "valid.json", "scoped.json"],
        0,
        "valid.json: ok (2 inputs)\nscoped.json: ok (2 inputs)\n",
        "",
    );
    pinned(
        &dir,
        &["check", "no-inputs.json", "empty.json"],
        1,
        "empty.json: ok (0 inputs)\n",
        "no-inputs.json: missing inputs array\n",
    );
    // every document is read: a good one after a bad one is still reported
    pinned(
        &dir,
        &["check", "scoped.json", "nope.json"],
        1,
        "scoped.json: ok (2 inputs)\n",
        NO_FILE,
    );
    pinned(
        &dir,
        &["check", "wrong-version.json"],
        1,
        "",
        "wrong-version.json: contract_version 99 is not supported (this tool speaks 1)\n",
    );
}

#[test]
fn pinned_lint() {
    let dir = scratch("lint");
    let usage = format!("error: document is required but was not supplied\n{SEE_HELP}");
    pinned(&dir, &["lint"], 2, "", &usage);
    pinned(&dir, &["lint", "--lenient"], 2, "", &usage);
    pinned(&dir, &["lint", "nope.json"], 1, "", NO_FILE);
    pinned(&dir, &["lint", "not-json.json"], 1, "", NOT_JSON);
    pinned(
        &dir,
        &["lint", "valid.json"],
        0,
        "invocation satisfies 2 declared inputs\n",
        "",
    );
    pinned(
        &dir,
        &["lint", "empty.json"],
        0,
        "invocation satisfies 0 declared inputs\n",
        "",
    );
    pinned(
        &dir,
        &["lint", "scoped.json", "--", "create", "--dry-run"],
        0,
        "invocation satisfies 2 declared inputs\n",
        "",
    );
    pinned(
        &dir,
        &["lint", "valid.json", "--", "--log-level", "loud"],
        1,
        "",
        "error: log_level (from argument) is `loud`, which is invalid: accepted: info, warn\n",
    );
    pinned(
        &dir,
        &["lint", "valid.json", "--", "--log-levl", "warn"],
        1,
        "",
        "error: --log-levl is not a declared flag; did you mean --log-level?\n",
    );
    pinned(
        &dir,
        &[
            "lint",
            "--lenient",
            "valid.json",
            "--",
            "--log-levl",
            "warn",
        ],
        0,
        "",
        "warning: --log-levl is not a declared flag; did you mean --log-level?\n",
    );
    pinned(
        &dir,
        &["lint", "valid.json", "--", "--hdr=yes"],
        1,
        "",
        "error: --hdr takes no value\n",
    );
    pinned(
        &dir,
        &["lint", "scoped.json", "--", "delete", "--dry-run"],
        1,
        "",
        "error: --dry-run does not apply to `delete` (it applies to: create)\n",
    );
}

#[test]
fn pinned_usage() {
    let dir = scratch("usage");
    pinned(
        &dir,
        &["usage"],
        2,
        "",
        &format!("error: document is required but was not supplied\n{SEE_HELP}"),
    );
    pinned(&dir, &["usage", "nope.json"], 1, "", NO_FILE);
    pinned(&dir, &["usage", "not-json.json"], 1, "", NOT_JSON);
    pinned(
        &dir,
        &["usage", "valid.json"],
        0,
        "\nOPTIONS\n    --hdr                          \n    -l, --log-level <LEVEL>        \n",
        "",
    );
}

const NO_DOCUMENT: &str = "error: document is required but was not supplied\n";
const NOT_PLAIN: &str = " is not a plain name (letters, digits and `_ . -` only), so it cannot be written into a shell completion\n";

#[test]
fn pinned_completions() {
    let dir = scratch("completions");
    let no_document = "error: completions_document is required but was not supplied\n";
    pinned(
        &dir,
        &["completions"],
        2,
        "",
        &format!("error: shell is required but was not supplied\n{no_document}{SEE_HELP}"),
    );
    pinned(
        &dir,
        &["completions", "bash"],
        2,
        "",
        &format!("{no_document}{SEE_HELP}"),
    );
    pinned(
        &dir,
        &["completions", "bash", "scoped.json", "extra"],
        2,
        "",
        "argenv: `completions` is not given the arguments it takes; see `argenv --help`\n",
    );
    pinned(
        &dir,
        &["completions", "powershell", "scoped.json"],
        2,
        "",
        &format!(
            "error: shell (from argument) is `powershell`, which is invalid: \
             accepted: bash, zsh, fish, nushell, nu\n{SEE_HELP}"
        ),
    );
    pinned(
        &dir,
        &["completions", "bash", "scoped.json", "--nope"],
        2,
        "",
        &format!("error: --nope is not a declared flag\n{SEE_HELP}"),
    );
    pinned(
        &dir,
        &["completions", "bash", "scoped.json", "--program"],
        2,
        "",
        &format!("error: --program needs a value\n{SEE_HELP}"),
    );
    pinned(&dir, &["completions", "bash", "nope.json"], 1, "", NO_FILE);
    pinned(
        &dir,
        &["completions", "fish", "scoped.json", "--program", "a;b"],
        1,
        "",
        &format!("argenv: `a;b`{NOT_PLAIN}"),
    );
    pinned(
        &dir,
        &["completions", "bash", "empty.json"],
        2,
        "",
        "argenv: the document names no program (`source`); pass --program NAME\n",
    );
    // `nu` is nushell; the program, the about and the date are accepted as the man page's are
    let nu = ran(&dir, &["completions", "nu", "scoped.json"]);
    assert_eq!(nu.code, Some(0), "{}", nu.stderr);
    assert!(nu.stdout.contains("export extern \"app create\""));
    let named = ran(
        &dir,
        &[
            "completions",
            "bash",
            "scoped.json",
            "--about",
            "x",
            "--date",
            "y",
        ],
    );
    assert_eq!((named.code, named.stderr.as_str()), (Some(0), ""));
    // the document names no program, so one is given
    let given = ran(
        &dir,
        &["completions", "bash", "empty.json", "--program", "mine"],
    );
    assert_eq!((given.code, given.stderr.as_str()), (Some(0), ""));
    assert!(given.stdout.contains("complete -F _mine mine"));
}

#[test]
fn pinned_man() {
    let dir = scratch("man");
    pinned(&dir, &["man"], 2, "", &format!("{NO_DOCUMENT}{SEE_HELP}"));
    pinned(
        &dir,
        &["man", "scoped.json", "extra"],
        2,
        "",
        "argenv: `man` is not given the arguments it takes; see `argenv --help`\n",
    );
    pinned(
        &dir,
        &["man", "scoped.json", "--date"],
        2,
        "",
        &format!("error: --date needs a value\n{SEE_HELP}"),
    );
    pinned(
        &dir,
        &["man", "scoped.json", "--bogus"],
        2,
        "",
        &format!("error: --bogus is not a declared flag\n{SEE_HELP}"),
    );
    pinned(&dir, &["man", "nope.json"], 1, "", NO_FILE);
    pinned(
        &dir,
        &["man", "scoped.json", "--program", "a b"],
        1,
        "",
        &format!("argenv: `a b`{NOT_PLAIN}"),
    );
    pinned(
        &dir,
        &["man", "empty.json"],
        2,
        "",
        "argenv: the document names no program (`source`); pass --program NAME\n",
    );
    pinned(
        &dir,
        &["man", "no-inputs.json"],
        1,
        "",
        "no-inputs.json: missing `inputs`\n",
    );
    // the document's own commands are read from the one document
    let mut doc = scoped_document();
    doc["commands"] = serde_json::json!([{ "name": "create", "summary": "Make one." }]);
    std::fs::write(dir.join("with-commands.json"), doc.to_string()).unwrap();
    let page = run_stdout(&dir, &["man", "with-commands.json", "--date", "2026-10-23"]);
    assert!(page.contains("Make one."), "{page}");
    doc["commands"] = serde_json::json!("not a list");
    std::fs::write(dir.join("bad-commands.json"), doc.to_string()).unwrap();
    let out = ran(&dir, &["man", "bad-commands.json"]);
    assert_eq!(out.code, Some(1));
    assert!(
        out.stderr
            .starts_with("bad-commands.json: cannot read commands: "),
        "{}",
        out.stderr
    );
}
