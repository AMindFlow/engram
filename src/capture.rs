use crate::{
    cli::Args,
    config::{expand_path_vars, ResolvedConfig},
    frontmatter::{parse, quote_yaml_scalar},
    vault::{rel_markdown_path, visual_ref, Vault},
    Result,
};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn find_secret(input:&str) -> bool {
    let lower = input.to_ascii_lowercase();
    for (prefix, min, extra, case_insensitive) in [
        ("ghp_",10,"",false),("github_pat_",10,"_",false),("gho_",10,"",false),
        ("ghu_",10,"",false),("ghs_",10,"",false),("ghr_",10,"",false),
        ("sk-",16,"_-",false),("sk_live_",16,"_-",false),("sk_test_",16,"_-",false),
        ("xoxb-",10,"-",false),("xoxa-",10,"-",false),("xoxp-",10,"-",false),("xoxr-",10,"-",false),("xoxs-",10,"-",false),
        ("bearer ",20,"._-",true),
    ] {
        let hay = if case_insensitive { lower.as_str() } else { input };
        if hay.match_indices(prefix).any(|(i,_)| {
            let prev_ok = i == 0 || !hay[..i].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            prev_ok && hay[i+prefix.len()..].bytes()
                .take_while(|b|b.is_ascii_alphanumeric() || extra.as_bytes().contains(b)).take(min).count()==min
        }) {
            return true;
        }
    }
    for aws_prefix in ["AKIA","ASIA"] {
        if input.match_indices(aws_prefix).any(|(i,_)| {
            let prev_ok = i == 0 || !input[..i].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            prev_ok && input[i+4..].bytes()
                .take_while(|b|b.is_ascii_uppercase()||b.is_ascii_digit()).take(16).count()==16
        }) {
            return true;
        }
    }
    input.match_indices("BEGIN ").any(|(i,_)|{
        let rest = &input[i+6..];
        let n = rest.bytes().take_while(|b|b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(*b, b' ' | b'-')).count();
        n <= 52 && rest[..n].contains("PRIVATE KEY")
    })
}

pub fn has_home_path(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    for (prefix, sep) in [
        ("/users/", '/'),
        ("/home/", '/'),
        ("c:\\users\\", '\\'),
        ("c:/users/", '/'),
    ] {
        if lower.match_indices(prefix).any(|(i, _)| {
            let after = &input[i + prefix.len()..];
            after.split_once(sep).is_some_and(|(name, _)| {
                !name.is_empty()
                    && !name.starts_with('<')
                    && !name.contains(['\r', '\n', ' '])
            })
        }) {
            return true;
        }
    }
    false
}

pub(crate) fn valid_scope(value:&str) -> bool {
    value=="global" || value.split_once(':').is_some_and(|(scope,id)|matches!(scope,"repo"|"cap") && !id.is_empty() && !id.contains(char::is_whitespace))
}

pub(crate) fn slugify_summary(input: &str) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    if tokens.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for tok in tokens {
        if out.is_empty() {
            if tok.len() > 40 {
                return tok[..40].to_string();
            }
            out.push_str(&tok);
        } else if out.len() + 1 + tok.len() <= 40 {
            out.push('-');
            out.push_str(&tok);
        } else {
            break;
        }
    }
    out
}

pub(crate) fn encode_md_destination(rel_path: &str) -> String {
    let mut out = String::with_capacity(rel_path.len());
    for b in rel_path.bytes() {
        if matches!(
            b,
            b' ' | b'#' | b'?' | b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'\\' | b'%'
        ) {
            out.push_str(&format!("%{b:02X}"));
        } else if b.is_ascii() {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub(crate) fn escape_md_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    for ch in label.chars() {
        if matches!(ch, '[' | ']' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

struct IdReservation {
    path: std::path::PathBuf,
}

impl Drop for IdReservation {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn reserve_unique_id(
    vault_root: &Path,
    atoms_rel: &str,
    vault: &Vault,
    now: SystemTime,
    day: &str,
) -> Result<(String, IdReservation)> {
    let atoms_dir = vault_root.join(atoms_rel);
    fs::create_dir_all(&atoms_dir).map_err(|e| e.to_string())?;
    let canon_root = vault_root.canonicalize().map_err(|e| format!("vault root: {e}"))?;
    let canon_dir = atoms_dir.canonicalize().map_err(|e| format!("atoms dir: {e}"))?;
    if !canon_dir.starts_with(&canon_root) {
        return Err("refusing to reserve ID outside vault root".into());
    }
    for _ in 0..16 {
        let id = observation_id(now, day)?;
        if vault.id_index.contains_key(&id) {
            continue;
        }
        let lock_path = canon_dir.join(format!(".tmp-id-{id}.lock"));
        match OpenOptions::new().write(true).create_new(true).open(&lock_path) {
            Ok(_) => {
                return Ok((id, IdReservation { path: lock_path }));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("failed to allocate unique observation ID after retries".into())
}

pub(crate) fn resolve_related_links(
    vault: &Vault,
    from_rel: &str,
    self_id: &str,
    explicit_ids: &[String],
    auto_ids: &[String],
) -> Result<Vec<(String, String, String)>> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for id in explicit_ids {
        if id == self_id || !seen.insert(id.clone()) {
            continue;
        }
        match vault.id_index.get(id) {
            None => return Err(format!("--link target '{id}' not found in vault")),
            Some(idxs) if idxs.len() > 1 => {
                return Err(format!("--link target '{id}' matches duplicate IDs in vault"))
            }
            Some(idxs) => {
                let doc = &vault.docs[idxs[0]];
                let rel = encode_md_destination(&rel_markdown_path(from_rel, &doc.rel_path));
                let summary = doc.meta.summary.clone().unwrap_or_default();
                validate_text_field(&format!("linked doc '{id}' path"), &doc.rel_path)?;
                validate_text_field(&format!("linked doc '{id}' summary"), &summary)?;
                out.push((id.clone(), rel, summary));
            }
        }
    }
    for id in auto_ids {
        if id == self_id || !seen.insert(id.clone()) {
            continue;
        }
        if let Some(doc) = vault.find_unique(id).filter(|d| d.active()) {
            let rel = encode_md_destination(&rel_markdown_path(from_rel, &doc.rel_path));
            let summary = doc.meta.summary.clone().unwrap_or_default();
            if find_secret(&doc.rel_path)
                || has_home_path(&doc.rel_path)
                || find_secret(&summary)
                || has_home_path(&summary)
            {
                return Err(format!(
                    "auto-linked doc '{id}' contains potential secret or hardcoded home path; clean it before capturing"
                ));
            }
            out.push((id.clone(), rel, summary));
        }
    }
    Ok(out)
}

pub(crate) fn append_related_section(
    body: &mut String,
    links: &[(String, String, String)],
) {
    let missing: Vec<&(String, String, String)> = links
        .iter()
        .filter(|(_, rel, _)| !body.contains(rel.as_str()))
        .collect();
    if missing.is_empty() {
        return;
    }
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    if !body.is_empty() {
        body.push('\n');
    }
    body.push_str("## Related\n");
    for (id, rel, summary) in missing {
        let label = escape_md_label(id);
        if summary.is_empty() {
            body.push_str(&format!("- [{label}]({rel})\n"));
        } else {
            body.push_str(&format!("- [{label}]({rel}) — {summary}\n"));
        }
    }
}

pub(crate) fn validate_slug(slug:&str) -> Result<()> {
    if slug.is_empty() || !slug.as_bytes()[0].is_ascii_alphanumeric() ||
        !slug.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_')) {
        return Err("expected an ASCII slug using letters, numbers, hyphens or underscores".into());
    }
    Ok(())
}

pub(crate) fn validate_nested_slug(slug: &str) -> Result<()> {
    let parts: Vec<&str> = slug.split('/').collect();
    if parts.is_empty() || parts.len() > 2 {
        return Err("expected <slug> or <domain>/<slug> (at most 2 ASCII path segments)".into());
    }
    for part in parts {
        if part == ".." || part == "." {
            return Err("path traversal segment is not allowed in slug".into());
        }
        validate_slug(part)?;
    }
    Ok(())
}

pub(crate) fn validate_text_field(field:&str, s:&str) -> Result<()> {
    if find_secret(s) {return Err(format!("potential secret detected in {field}"));}
    if has_home_path(s) {return Err(format!("hardcoded user home path detected in {field}"));}
    Ok(())
}

pub(crate) fn validate_text(s:&str) -> Result<()> {
    validate_text_field("input", s)
}

pub(crate) fn date(now:SystemTime) -> Result<String> {
    let days = now.duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_secs()/86400;
    // Civil date from days since the Unix epoch, using March-based Gregorian eras.
    let z = days + 719468;
    let era = z / 146097;
    let doe = z % 146097;
    let yoe = (doe - doe/1460 + doe/36524 - doe/146096)/365;
    let doy = doe - (365*yoe + yoe/4 - yoe/100);
    let mp = (5*doy+2)/153;
    let day = doy - (153*mp+2)/5 + 1;
    let month = if mp<10 {mp+3} else {mp-9};
    let year = era*400+yoe+u64::from(month<=2);
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

fn observation_id(now:SystemTime,day:&str) -> Result<String> {
    let mut bytes = [0;8];
    File::open("/dev/urandom").and_then(|mut f|f.read_exact(&mut bytes)).map_err(|e|format!("random ID: {e}"))?;
    let mut seed = u64::from_ne_bytes(bytes) ^ u64::from(std::process::id()) ^ now.duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos() as u64;
    let code:String = (0..6).map(|_| {
        let digit = char::from_digit((seed%36) as u32,36).unwrap();
        seed/=36;
        digit
    }).collect();
    Ok(format!("obs-{}-{code}",day.replace('-',"")))
}

pub(crate) fn list(values:&[String]) -> String {
    format!("[{}]",values.iter().map(|s|quote_yaml_scalar(s)).collect::<Vec<_>>().join(", "))
}

fn rand_nonce() -> u64 {
    let mut bytes = [0u8; 8];
    if let Ok(mut f) = File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    u64::from_ne_bytes(bytes) ^ nanos ^ ((std::process::id() as u64) << 17)
}

pub(crate) fn write_doc(root:&Path, relative:&Path, id:&str, data:&str, force:bool, protected:Option<&Path>) -> Result<()> {
    if relative.is_absolute()
        || relative.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)))
    {
        return Err(format!("refusing to write outside vault root: {}", relative.display()));
    }
    let canon_root = root.canonicalize().map_err(|e| format!("vault root: {e}"))?;
    if protected.is_some_and(|p| canon_root.starts_with(p)) {
        return Err("refusing to write inside --cwd".into());
    }
    let path = canon_root.join(relative);
    let dir = path.parent().ok_or("invalid output path")?;
    let mut current = canon_root.clone();
    for component in relative.parent().ok_or("invalid output path")?.components() {
        current.push(component);
        match current.symlink_metadata() {
            Ok(meta) if !meta.is_dir() => return Err(format!("unsafe directory: {}",current.display())),
            Ok(_) => current = current.canonicalize().map_err(|e|e.to_string())?,
            Err(e) if e.kind()==std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
        if !current.starts_with(&canon_root) {
            return Err(format!("unsafe directory escapes vault root: {}", current.display()));
        }
        if protected.is_some_and(|p|current.starts_with(p)) {return Err("refusing to write inside --cwd".into());}
    }
    if let Ok(meta) = path.symlink_metadata() {
        if !force || !meta.is_file() {
            return Err(format!(
                "file already exists: {} (pass --force to overwrite)",
                relative.display()
            ));
        }
    }
    fs::create_dir_all(dir).map_err(|e|e.to_string())?;
    let canon_dir = dir.canonicalize().map_err(|e| e.to_string())?;
    if !canon_dir.starts_with(&canon_root) {
        return Err(format!("refusing to write outside vault root: {}", canon_dir.display()));
    }
    let temp = canon_dir.join(format!(".tmp-{id}-{}-{:x}", std::process::id(), rand_nonce()));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
    let mut published = false;
    let result = (|| -> std::io::Result<()> {
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if force {
            #[cfg(unix)]
            if let Ok(existing_meta) = fs::symlink_metadata(&path) {
                if existing_meta.is_file() {
                    fs::set_permissions(&temp, existing_meta.permissions())?;
                }
            }
            fs::rename(&temp, &path)?;
            published = true;
            Ok(())
        } else {
            // Publish only into an unused name, including during concurrent captures.
            fs::hard_link(&temp, &path)?;
            published = true;
            if let Err(cleanup) = fs::remove_file(&temp) {
                eprintln!("engram: warning: failed to remove temp file '{}': {cleanup}", temp.display());
            }
            Ok(())
        }
    })();
    if let Err(e) = result {
        if !published && temp.exists() {
            let _ = fs::remove_file(&temp);
        }
        return Err(e.to_string());
    }
    Ok(())
}

pub(crate) fn run(args:&Args,config:&ResolvedConfig) -> Result<u8> {
    let category = args.get("--category").unwrap();
    let authority = args.get("--authority").unwrap();
    let scope = args.get("--scope").unwrap();
    let summary = args.get("--summary").unwrap();
    let slug = args.get("--slug");
    let body = match args.get("--body-file") {
        Some(path) => {
            let expanded = expand_path_vars(path);
            fs::read_to_string(&expanded).map_err(|e|format!("body file '{expanded}': {e}"))?
        }
        None => args.get("--body").unwrap_or_default().to_owned(),
    };
    for key in ["--summary","--scope","--source","--slug","--facets","--supersedes","--link","--visual-ref"] {
        if let Some(value) = args.get(key) {
            validate_text_field(key, value)?;
            if value.contains(['\n','\r']) {return Err(format!("{key} must use a single line"));}
        }
    }
    for key in ["--supersedes", "--link"] {
        for item in args.csv(key) {
            validate_text_field(key, &item)?;
            if item.contains(['\n', '\r']) {return Err(format!("{key} must use a single line"));}
        }
    }
    validate_text_field(if args.flag("--body-file") { "--body-file" } else { "--body" }, &body)?;
    if !matches!(category,"feedback"|"taste"|"pitfall"|"env"|"decision") {return Err("invalid category".into());}
    if !matches!(authority,"user-confirmed"|"agent-inferred") {return Err("invalid authority".into());}
    if !valid_scope(scope) {return Err("invalid scope".into());}
    if summary.chars().count()>160 {return Err("summary must have 1 to 160 characters".into());}
    if let Some(value) = slug {validate_slug(value)?;}
    if matches!(category, "pitfall" | "decision") && body.trim().chars().count() < 40 {
        eprintln!(
            "engram: warning: {category} atom has a brief or empty body; include context, why, and concrete example/steps for human readers"
        );
    }
    if let Some(target) = args.get("--visual-ref") {
        let abs = visual_ref(&config.vault_root, target, &config.vault_config.roles.captures)?;
        let info = crate::vault::inspect_visual_asset(&abs);
        if info.is_tiny_placeholder() {
            if let (Some(w), Some(h)) = (info.width, info.height) {
                eprintln!(
                    "engram: warning: visual_ref '{target}' is a tiny placeholder ({w}x{h} px); not sufficient for visual review"
                );
            }
        }
    }
    let now = SystemTime::now();
    let day = date(now)?;
    let vault = Vault::load(&config.vault_root, &config.vault_config)?;
    let (id, _id_lock) = reserve_unique_id(
        &config.vault_root,
        &config.vault_config.roles.atoms,
        &vault,
        now,
        &day,
    )?;
    let suffix = id.rsplit_once('-').map(|(_, s)| s).unwrap_or(id.as_str());
    let derived_slug = slug
        .map(slugify_summary)
        .unwrap_or_else(|| slugify_summary(summary));
    let name = if derived_slug.is_empty() {
        format!("{day}-{category}-{suffix}.md")
    } else {
        format!("{day}-{category}-{derived_slug}-{suffix}.md")
    };
    let path = Path::new(&config.vault_config.roles.atoms).join(name);
    let path_rel = path.to_string_lossy().replace('\\', "/");

    let auto_ids: Vec<String> = scope
        .strip_prefix("repo:")
        .or_else(|| scope.strip_prefix("cap:"))
        .map(|s| vec![s.to_string()])
        .unwrap_or_default();
    let explicit_links = args.csv("--link");
    let related = resolve_related_links(&vault, &path_rel, &id, &explicit_links, &auto_ids)?;

    let mut rendered_body = if body.trim().is_empty() {
        format!("# {summary}\n")
    } else if body.trim_start().starts_with("# ") {
        let mut s = body;
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s
    } else {
        let mut s = format!("# {summary}\n\n{body}");
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s
    };
    append_related_section(&mut rendered_body, &related);

    let mut text = format!("---\nsummary: {}\nauthority: {authority}\n", quote_yaml_scalar(summary));
    if scope != "global" {
        text.push_str(&format!("scope: {}\n", quote_yaml_scalar(scope)));
    }
    for (key,flag) in [("source","--source"),("visual_ref","--visual-ref")] {
        if let Some(value) = args.get(flag) {text.push_str(&format!("{key}: {}\n",quote_yaml_scalar(value)));}
    }
    for (key,flag) in [("facets","--facets"),("supersedes","--supersedes")] {
        if args.flag(flag) {text.push_str(&format!("{key}: {}\n",list(&args.csv(flag))));}
    }
    text.push_str("---\n\n");
    text.push_str(&rendered_body);
    validate_text_field("generated atom output", &text)?;
    let budgets = &config.vault_config.budgets;
    if text.lines().count()>budgets.atom_lines {return Err(format!("atom exceeds {} lines",budgets.atom_lines));}
    let (mut meta,_) = parse(&text,budgets.frontmatter_lines)?;
    let role = crate::vault::detect_role(&path_rel, &config.vault_config);
    crate::vault::infer_meta_from_path(&path_rel, role.as_deref(), &config.vault_config, &mut meta);
    if meta.id.as_deref()!=Some(&id)
        || meta.kind.as_deref()!=Some("atom")
        || meta.category.as_deref()!=Some(category)
        || meta.created.as_deref()!=Some(day.as_str())
        || meta.summary.as_deref()!=Some(summary)
        || meta.scope.as_deref()!=Some(scope)
        || meta.source.as_deref()!=args.get("--source")
        || meta.visual_ref.as_deref()!=args.get("--visual-ref")
        || (args.flag("--facets") && meta.facets != args.csv("--facets"))
        || (args.flag("--supersedes") && meta.supersedes != args.csv("--supersedes"))
    {
        return Err("atom frontmatter round-trip failed".into());
    }
    write_doc(&config.vault_root,&path,&id,&text,false,None)?;
    println!("engram-ref: {id}\npath: {}",path.display());
    Ok(0)
}
