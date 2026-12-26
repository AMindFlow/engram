use crate::{capture::{date,list,validate_slug,validate_text,write_doc},cli::Args,config::ResolvedConfig,frontmatter::{parse,quote_yaml_scalar},project_match::{inspect,portable},Result};
use std::{path::Path,time::SystemTime};

pub(crate) fn run(args:&Args,config:&ResolvedConfig) -> Result<u8> {
    validate_slug(&args.slug)?;
    let id = format!("proj-{}",args.slug);
    let kind = args.get("--type").unwrap_or("repo");
    let default_summary = format!("Personal overlay and bindings for {} ({kind})", args.slug);
    let summary = args.get("--summary").unwrap_or(&default_summary);
    let cwd = args.get("--cwd").unwrap_or(".");
    let detect = kind=="repo" || args.flag("--cwd");
    let checkout = inspect(cwd,detect)?;
    let rules = if !detect {Vec::new()} else if checkout.remotes.is_empty() {
        vec![portable(&checkout.root)?]
    } else {checkout.remotes.into_iter().collect()};
    let caps = args.csv("--cap");
    let applies = args.csv("--apply");
    let constraints = args.values("--constraint");
    for value in rules.iter().chain(&caps).chain(&applies).chain(constraints).map(String::as_str).chain([summary,&id]) {
        validate_text(value)?;
        if value.contains(['\n','\r']) {return Err("project fields must use a single line".into());}
    }
    let updated = date(SystemTime::now())?;
    let content = format!("---\nid: {id}\nkind: project\ntype: {kind}\nstatus: active\nmatch: {}\nrequires_cap: {}\napplies: {}\nconstraints: {}\nsummary: {}\nupdated: {updated}\n---\n\n# {}\n",
        list(&rules),list(&caps),list(&applies),list(constraints),quote_yaml_scalar(summary),args.slug);
    let (meta,_) = parse(&content,config.vault_config.budgets.frontmatter_lines)?;
    if meta.id.as_deref()!=Some(&id) || meta.match_rules!=rules || meta.requires_cap!=caps || meta.applies!=applies || meta.constraints!=constraints || meta.summary.as_deref()!=Some(summary) {
        return Err("project frontmatter round-trip failed".into());
    }
    let rel = Path::new(&config.vault_config.roles.projects).join(&args.slug).join("README.md");
    write_doc(&config.vault_root,&rel,&id,&content,args.flag("--force"),Some(&checkout.root))?;
    println!("engram-ref: {id}\npath: {}",rel.display());
    Ok(0)
}
