use crate::{bind, capture, check, config, context, doctor, inbox, index, init, merge, new, Result};
use std::{collections::BTreeMap, ffi::OsString};

const COMMANDS: &[(&str, &str)] = &[
    ("context", "--cwd --project --facets --budget --require* --probe! --strict-caps! --format"),
    ("capture", "--category --authority --scope --summary --facets --source --visual-ref --supersedes* --link* --slug --body --body-file"),
    ("check", "--strict! --format"),
    ("init", "--target --lang --obsidian! --allow-nonempty!"),
    ("bind", "--cwd --type --cap* --apply* --constraint* --doc-lang --summary --notes --body-file --update! --force!"),
    ("new", "--summary --facets --read-when* --requires-local! --body --body-file --incorporates* --supersedes* --visual-ref --link* --force!"),
    ("merge", "--summary --facets --read-when* --incorporates* --supersedes* --link* --append --append-file"),
    ("doctor", "--probe! --strict-caps! --format"),
    ("inbox", "--format"),
    ("index", ""),
];

#[derive(Default)]
pub(crate) struct Args {
    pub command: String,
    pub new_kind: String,
    pub slug: String,
    values: BTreeMap<String, Vec<String>>,
}

impl Args {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(|v| v[0].as_str())
    }
    pub fn flag(&self, key: &str) -> bool { self.values.contains_key(key) }
    pub fn values(&self, key: &str) -> &[String] {
        self.values.get(key).map_or(&[], Vec::as_slice)
    }
    pub fn csv(&self, key: &str) -> Vec<String> {
        self.values(key).iter().flat_map(|v| v.split(',')).map(|s| s.trim().to_owned()).collect()
    }
    fn help(&self, options: &str) {
        if self.command.is_empty() {
            println!("Usage: engram [--vault PATH_OR_NAME] [--config PATH] <command> [options]\nCommands: context, capture, check, init (--target), bind, new, merge, doctor, inbox, index");
        } else {
            let positional = match self.command.as_str() {
                "bind" => " <slug>",
                "merge" => " <target-id>",
                "new" => " <core|taste|capability|craft|note|draft|brief> [slug]",
                _ => "",
            };
            println!("Usage: engram {}{} [options]", self.command, positional);
            for option in options.split_whitespace() {
                let name = option.trim_end_matches(['!', '*']);
                let value = match name {
                    "--format" if self.command == "context" => " <md|json>",
                    "--format" => " <text|json>",
                    "--type" => " <repo|infra>",
                    "--budget" => " <section+meta chars>",
                    "--project" => " <slug|id>",
                    "--category" => " <feedback|taste|pitfall|env|decision>",
                    "--authority" => " <user-confirmed|agent-inferred>",
                    "--scope" => " <global|repo:id|cap:id>",
                    "--facets" => " <csv>",
                    "--cap" | "--apply" | "--require" | "--read-when" | "--link" | "--incorporates" | "--supersedes" => " <value[,value]>",
                    "--lang" | "--doc-lang" => " <language>",
                    "--constraint" => " <text>",
                    _ if option.ends_with('!') => "",
                    _ => " <value>",
                };
                let repeat = match name {
                    "--constraint" => " (repeatable)",
                    _ if option.ends_with('*') => " (repeatable or CSV)",
                    _ => "",
                };
                println!("  {name}{value}{repeat}");
            }
            if self.command == "new" {
                println!("Paths: core [slug] -> 10-me/CORE.md (slug optional, defaults to 'core') | taste <slug|domain/slug> -> 10-me/... | capability <slug|domain/slug> -> 20-env/... | craft <slug|domain/slug> -> 30-craft/... | note <proj/topic> -> 40-projects/<proj>/<topic>.md");
                println!("Note: taste, capability, craft, and note require --read-when <trigger> and --summary <= 100 chars.");
            } else if self.command == "bind" {
                println!("Note: --update --summary refreshes frontmatter summary (and updates the matching default summary line right below # <slug>; custom prose is preserved).");
            } else if self.command == "index" {
                println!("Note: Rebuilds CLI-managed <!-- engram:index:start/end --> blocks across root, domain, and populated project/subdir INDEX.md files.");
            } else if self.command == "doctor" {
                println!("Note: PROBE_OK reflects only the exit code of the configured probe command.");
            }
            if self.command != "init" { println!("  --vault <PATH_OR_NAME>  --config <PATH>"); }
        }
        println!("  -h, --help  -V, --version");
    }

    fn parse(input: impl Iterator<Item=OsString>) -> Result<Option<Self>> {
        let mut args = Self::default();
        let mut options = "";
        let mut end_of_opts = false;
        let mut input = input.map(|s| s.into_string().map_err(|_| "arguments must be UTF-8".to_string()));
        while let Some(token) = input.next() {
            let token = token?;
            if !end_of_opts && token == "--" {
                end_of_opts = true;
                continue;
            }
            if !end_of_opts {
                match token.as_str() {
                    "-h" | "--help" => { args.help(options); return Ok(None); }
                    "-V" | "--version" => { println!("engram {}", env!("CARGO_PKG_VERSION")); return Ok(None); }
                    _ => {}
                }
            }
            if args.command.is_empty() {
                if !end_of_opts && matches!(token.as_str(), "--vault" | "--config") {
                    // fall through to global option handling
                } else if !end_of_opts && token.starts_with("--") && token.contains('=') {
                    let (k, _) = token.split_once('=').unwrap();
                    if !matches!(k, "--vault" | "--config") {
                        return Err("unknown command or option, see engram --help".into());
                    }
                } else {
                    options = COMMANDS.iter().find(|(name,_)| *name == token).ok_or("unknown command or option, see engram --help")?.1;
                    args.command = token;
                    continue;
                }
            } else if matches!(args.command.as_str(), "bind" | "merge") && (end_of_opts || !token.starts_with('-')) && args.slug.is_empty() {
                args.slug = token;
                continue;
            } else if args.command == "new" && (end_of_opts || !token.starts_with('-')) && args.new_kind.is_empty() {
                args.new_kind = token;
                continue;
            } else if args.command == "new" && (end_of_opts || !token.starts_with('-') || token == "-") && args.slug.is_empty() {
                args.slug = token;
                continue;
            }
            let (opt_name, inline_val) = if !end_of_opts && token.starts_with("--") {
                match token.split_once('=') {
                    Some((k, v)) => (k, Some(v.to_string())),
                    None => (token.as_str(), None),
                }
            } else {
                (token.as_str(), None)
            };
            let option = if matches!(opt_name, "--vault" | "--config") {
                opt_name
            } else {
                options.split_whitespace().find(|s| s.trim_end_matches(['!', '*']) == opt_name)
                    .ok_or_else(|| format!("unexpected argument for {}, see --help", args.command))?
            };
            if args.flag(opt_name) && !option.ends_with('*') {
                return Err(format!("repeated {opt_name}"));
            }
            let value = if option.ends_with('!') {
                if inline_val.is_some() {
                    return Err(format!("flag {opt_name} does not accept a value"));
                }
                String::new()
            } else {
                let value = match inline_val {
                    Some(v) => v,
                    None => input.next().ok_or_else(|| format!("missing value for {opt_name}"))??,
                };
                if value.trim().is_empty() && !matches!(opt_name, "--body" | "--notes" | "--append") {
                    return Err(format!("missing value for {opt_name}"));
                }
                value
            };
            args.values.entry(opt_name.to_string()).or_default().push(value);
        }
        if args.command == "new" && args.new_kind == "core" && args.slug.is_empty() {
            args.slug = "core".to_string();
        }
        let required: &[&str] = match args.command.as_str() {
            "" => return Err("missing command, see engram --help".into()),
            "init" => {
                if args.flag("--vault") || args.flag("--config") { return Err("init uses --target".into()); }
                &["--target"]
            }
            "capture" => &["--category", "--authority", "--scope", "--summary"],
            "bind" if args.slug.is_empty() => return Err("bind requires a slug".into()),
            "merge" if args.slug.is_empty() => return Err("merge requires a target ID".into()),
            "new" if args.new_kind.is_empty() || args.slug.is_empty() => {
                return Err("new requires <kind> <slug> (kinds: core, taste, capability, craft, note, draft, brief)".into())
            }
            _ => &[],
        };
        for key in required {
            if !args.flag(key) { return Err(format!("missing {key}")); }
        }
        if args.flag("--body") && args.flag("--body-file") { return Err("choose --body or --body-file".into()); }
        if args.flag("--notes") && args.flag("--body-file") { return Err("choose --notes or --body-file".into()); }
        if args.flag("--append") && args.flag("--append-file") { return Err("choose --append or --append-file".into()); }
        if args.flag("--update") && args.flag("--force") { return Err("choose --update or --force, not both".into()); }
        if let Some(format) = args.get("--format") {
            let primary = if args.command == "context" { "md" } else { "text" };
            if format != primary && format != "json" { return Err(format!("--format must be {primary} or json")); }
        }
        if let Some(budget) = args.get("--budget") {
            budget.parse::<usize>().map_err(|_| "--budget must be a nonnegative integer")?;
        }
        if !matches!(args.get("--type"),None|Some("repo"|"infra")) { return Err("--type must be repo or infra".into()); }
        if args.command == "capture" {
            if let Some(cat) = args.get("--category") {
                if !matches!(cat, "feedback" | "taste" | "pitfall" | "env" | "decision") {
                    return Err(format!("invalid --category '{cat}'"));
                }
            }
            if let Some(auth) = args.get("--authority") {
                if !matches!(auth, "user-confirmed" | "agent-inferred") {
                    return Err(format!("invalid --authority '{auth}'"));
                }
            }
            if let Some(scope) = args.get("--scope") {
                if !crate::capture::valid_scope(scope) {
                    return Err(format!("invalid --scope '{scope}'"));
                }
            }
            if let Some(slug) = args.get("--slug") {
                crate::capture::validate_slug(slug)?;
            }
            if let Some(summary) = args.get("--summary") {
                if summary.contains(['\n', '\r']) || summary.chars().count() > 160 {
                    return Err("--summary must be a single line of 1 to 160 characters".into());
                }
            }
        }
        if args.command == "init" {
            if let Some(lang) = args.get("--lang") {
                crate::init::validate_doc_language("--lang", lang)?;
            }
        }
        if args.command == "bind" {
            crate::capture::validate_slug(&args.slug)?;
            if let Some(lang) = args.get("--doc-lang") {
                crate::init::validate_doc_language("--doc-lang", lang)?;
            }
            if let Some(summary) = args.get("--summary") {
                if summary.contains(['\n', '\r']) || summary.chars().count() > 100 {
                    return Err("--summary must be a single-line subject label of 1 to 100 characters".into());
                }
            }
        }
        if args.command == "merge" {
            if let Some(summary) = args.get("--summary") {
                if summary.contains(['\n', '\r']) || summary.chars().count() > 100 {
                    return Err("--summary must be a single-line subject label of 1 to 100 characters".into());
                }
            }
        }
        if args.command == "new" {
            if !matches!(args.new_kind.as_str(), "core" | "taste" | "capability" | "craft" | "note" | "draft" | "brief") {
                return Err(format!("invalid kind '{}' (expected: core, taste, capability, craft, note, draft, brief)", args.new_kind));
            }
            if matches!(args.new_kind.as_str(), "taste" | "capability" | "craft" | "note") {
                crate::capture::validate_nested_slug(&args.slug)?;
                if args.new_kind == "note" && !args.slug.contains('/') {
                    return Err("new note requires <project-slug>/<topic>".into());
                }
                if args.csv("--read-when").is_empty() {
                    return Err(format!(
                        "new {} requires --read-when <trigger> (specify when to load this note and any exclusions)",
                        args.new_kind
                    ));
                }
            } else {
                crate::capture::validate_slug(&args.slug)?;
            }
            let prefix = match args.new_kind.as_str() {
                "taste" => Some("taste-"),
                "capability" => Some("cap-"),
                "craft" => Some("craft-"),
                _ => None,
            };
            if let Some(p) = prefix {
                if !args.slug.contains('/') {
                    if let Some(bare) = args.slug.strip_prefix(p) {
                        crate::capture::validate_slug(bare)
                            .map_err(|_| format!("slug '{}' is empty or invalid after stripping '{p}'", args.slug))?;
                    }
                }
            }
            if let Some(summary) = args.get("--summary") {
                if summary.contains(['\n', '\r']) || summary.chars().count() > 100 {
                    return Err("--summary must be a single-line subject label of 1 to 100 characters (put rules in body and triggers in --read-when)".into());
                }
            }
        }
        for key in ["--require","--facets","--apply","--cap","--supersedes","--incorporates","--link","--read-when"] {
            if args.csv(key).iter().any(String::is_empty) { return Err(format!("empty list item for {key}")); }
        }
        Ok(Some(args))
    }
}

pub fn run(input: impl Iterator<Item=OsString>) -> u8 {
    let fail = |code, message: String| {
        eprintln!("engram: {message}");
        code
    };
    let args = match Args::parse(input) {
        Ok(Some(args)) => args,
        Ok(None) => return 0,
        Err(error) => return fail(2,error),
    };
    if args.command == "init" {
        return init::run(&args).unwrap_or_else(|error| fail(1,error));
    }
    let config = match config::resolve(&args) {
        Ok(config) => config,
        Err(error) => return fail(2,error),
    };
    let result = match args.command.as_str() {
        "context" => context::run(&args, &config),
        "capture" => capture::run(&args, &config),
        "check" => check::run(&args, &config),
        "bind" => bind::run(&args, &config),
        "new" => new::run(&args, &config),
        "merge" => merge::run(&args, &config),
        "doctor" => doctor::run(&args, &config),
        "inbox" => inbox::run(&args, &config),
        "index" => index::run(&args, &config),
        _ => unreachable!(),
    };
    result.unwrap_or_else(|error| fail(1,error))
}
