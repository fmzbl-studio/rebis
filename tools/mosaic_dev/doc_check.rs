//! Documentation gate: relative links, heading anchors and documented `mosaic`
//! commands. Rust port of the former `scripts/doc_check.py`.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::repo_root;

const EXEMPT_PREFIXES: &[(&str, &str)] = &[(
    "CHANGELOG.md",
    "historical release log: records the past, not current behaviour",
)];

const SHELL_TAGS: &[&str] = &["sh", "bash", "console", "shell", "zsh", "terminal"];
const ALWAYS_OK: &[&str] = &["--help", "-h", "help"];

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|_| {
        String::from_utf8_lossy(&fs::read(path).unwrap_or_default()).into_owned()
    })
}

fn is_exempt(page: &str) -> Option<&'static str> {
    EXEMPT_PREFIXES
        .iter()
        .find(|(prefix, _)| page == *prefix || page.starts_with(prefix))
        .map(|(_, why)| *why)
}

fn doc_pages(root: &Path) -> Vec<String> {
    let mut pages = vec![
        "README.md".to_string(),
        "CONTRIBUTING.md".to_string(),
        "tests/README.md".to_string(),
    ];
    let mut names: Vec<String> = fs::read_dir(root.join("docs"))
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    name.ends_with(".md").then(|| format!("docs/{name}"))
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    pages.extend(names);
    pages
}

/// The target of a markdown inline link on `line`, mirroring
/// `!?\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)`.
fn inline_link_targets(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] != '[' {
            index += 1;
            continue;
        }
        let Some(close_text_rel) = chars[index + 1..].iter().position(|&c| c == ']') else {
            index += 1;
            continue;
        };
        let close_text = index + 1 + close_text_rel;
        if chars.get(close_text + 1) != Some(&'(') {
            index += 1;
            continue;
        }
        let target_start = close_text + 2;
        let mut cursor = target_start;
        while cursor < chars.len() && !chars[cursor].is_whitespace() && chars[cursor] != ')' {
            cursor += 1;
        }
        if cursor == target_start {
            index += 1;
            continue;
        }
        let target: String = chars[target_start..cursor].iter().collect();
        let mut after = cursor;
        while after < chars.len() && chars[after].is_whitespace() {
            after += 1;
        }
        if after < chars.len() && chars[after] == '"' {
            if let Some(quote_rel) = chars[after + 1..].iter().position(|&c| c == '"') {
                after = after + 1 + quote_rel + 1;
                while after < chars.len() && chars[after].is_whitespace() {
                    after += 1;
                }
            }
        }
        if chars.get(after) == Some(&')') {
            out.push(target);
            index = after + 1;
        } else {
            index += 1;
        }
    }
    out
}

fn ref_link_target(line: &str) -> Option<String> {
    if !line.starts_with('[') {
        return None;
    }
    let close = line.find(']')?;
    if !line[close + 1..].starts_with(':') {
        return None;
    }
    let rest = line[close + 2..].trim_start();
    let target = rest.split_whitespace().next()?;
    Some(target.to_string())
}

fn strip_fences(text: &str) -> String {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push(line);
        }
    }
    out.join("\n")
}

/// (line number, line, tag) for every line inside a fence.
fn fenced_lines(text: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    let mut tag: Option<String> = None;
    for (number, line) in text.lines().enumerate() {
        let stripped = line.trim();
        if stripped.starts_with("```") {
            if tag.is_some() {
                tag = None;
            } else {
                let body = stripped[3..].trim();
                tag = Some(
                    body.split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                );
            }
            continue;
        }
        if let Some(current) = &tag {
            out.push((number + 1, line.to_string(), current.clone()));
        }
    }
    out
}

fn replace_markdown_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(close) = after.find(']') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let label = &after[..close];
        let tail = &after[close + 1..];
        if let Some(after_paren) = tail.strip_prefix('(') {
            if let Some(end) = after_paren.find(')') {
                out.push_str(label);
                rest = &after_paren[end + 1..];
                continue;
            }
        }
        out.push('[');
        out.push_str(label);
        out.push(']');
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn slug(text: &str) -> String {
    let text = replace_markdown_links(&text.replace('`', ""));
    let lowered = text.trim().to_lowercase();
    let filtered: String = lowered
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || c.is_whitespace())
        .collect();
    let mut out = String::new();
    let mut in_space = false;
    for ch in filtered.chars() {
        if ch.is_whitespace() {
            if !in_space {
                out.push('-');
                in_space = true;
            }
        } else {
            out.push(ch);
            in_space = false;
        }
    }
    out
}

fn headings(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let hashes = line.chars().take_while(|&c| c == '#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &line[hashes..];
        let Some(first) = rest.chars().next() else {
            continue;
        };
        if !first.is_whitespace() {
            continue;
        }
        out.insert(slug(rest.trim()));
    }
    out
}

fn dispatch_commands(root: &Path) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = ALWAYS_OK.iter().map(|s| s.to_string()).collect();
    let text = read(&root.join("src/main.rs"));
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        for marker in ["if cmd == ", "if one == "] {
            if let Some(position) = trimmed.find(marker) {
                let rest = trimmed[position + marker.len()..].trim();
                if let Some(quoted) = rest.strip_prefix('"') {
                    if let Some(end) = quoted.find('"') {
                        let word = &quoted[..end];
                        if !word.is_empty()
                            && word
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                        {
                            names.insert(word.to_string());
                        }
                    }
                }
            }
        }
    }
    names
}

fn check_links(root: &Path, pages: &[String]) -> Vec<String> {
    let mut findings = Vec::new();
    let mut total = 0;
    for page in pages {
        let path = root.join(page);
        let text = strip_fences(&read(&path));
        for (index, line) in text.lines().enumerate() {
            let mut targets = inline_link_targets(line);
            if let Some(reference) = ref_link_target(line) {
                targets.push(reference);
            }
            for target in targets {
                total += 1;
                let url = target.split('#').next().unwrap_or_default();
                if url.is_empty() {
                    continue;
                }
                if is_remote(url) {
                    continue;
                }
                let resolved = resolve_relative(&path.parent().unwrap_or(root), url);
                if !resolved.exists() {
                    findings.push(format!(
                        "{page}:{}: broken relative link -> {target}",
                        index + 1
                    ));
                }
            }
        }
    }
    println!(
        "links: {total} relative links checked, {} broken",
        findings.len()
    );
    findings
}

fn is_remote(url: &str) -> bool {
    let mut chars = url.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    let mut saw_colon = false;
    for ch in chars {
        if ch == ':' {
            saw_colon = true;
            break;
        }
        if !(ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-')) {
            return false;
        }
    }
    saw_colon
}

fn resolve_relative(base: &Path, url: &str) -> PathBuf {
    let raw = base.join(url);
    // Normalize `.` and `..` lexically without requiring the target to exist.
    let mut normalized = PathBuf::new();
    for component in raw.components() {
        use std::path::Component;
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

fn check_anchors(root: &Path, pages: &[String]) -> Vec<String> {
    let mut findings = Vec::new();
    let mut total = 0;
    for page in pages {
        let path = root.join(page);
        let text = strip_fences(&read(&path));
        for (index, line) in text.lines().enumerate() {
            for target in inline_link_targets(line) {
                let Some((where_part, fragment)) = target.split_once('#') else {
                    continue;
                };
                total += 1;
                if fragment.is_empty() {
                    continue;
                }
                let host = if where_part.is_empty() {
                    path.clone()
                } else {
                    resolve_relative(&path.parent().unwrap_or(root), where_part)
                };
                if !host.exists() || host.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                if !headings(&read(&host)).contains(&fragment.to_lowercase()) {
                    findings.push(format!("{page}:{}: no such anchor -> {target}", index + 1));
                }
            }
        }
    }
    println!("anchors: {total} anchors checked, {} bad", findings.len());
    findings
}

fn check_commands(root: &Path, pages: &[String]) -> Vec<String> {
    let mut findings = Vec::new();
    let top = dispatch_commands(root);
    let mut total = 0;
    for page in pages {
        let path = root.join(page);
        for (number, line, tag) in fenced_lines(&read(&path)) {
            if !SHELL_TAGS.contains(&tag.to_lowercase().as_str()) {
                continue;
            }
            let trimmed = line.trim();
            let after_prompt = trimmed
                .strip_prefix('$')
                .map(str::trim_start)
                .unwrap_or(trimmed);
            let Some(rest) = after_prompt.strip_prefix("mosaic") else {
                continue;
            };
            if !rest.chars().next().is_some_and(char::is_whitespace) {
                continue;
            }
            let rest = rest.trim();
            if rest.is_empty() || rest.starts_with('#') {
                continue;
            }
            let word = rest.split_whitespace().next().unwrap_or_default();
            if word.starts_with('-') || word.starts_with('<') || word.starts_with('[') {
                continue;
            }
            total += 1;
            if !top.contains(word) {
                findings.push(format!(
                    "{page}:{number}: unknown subcommand -> mosaic {word}"
                ));
            }
        }
    }
    println!(
        "commands: {total} documented commands checked, {} unknown",
        findings.len()
    );
    findings
}

pub fn run(args: &[String]) -> Result<i32, String> {
    let command = args.first().map(String::as_str).unwrap_or("all");
    if !matches!(command, "all" | "links" | "anchors" | "commands") {
        return Err(format!(
            "doc-check: unknown command {command:?}; expected all|links|anchors|commands"
        ));
    }
    if args.len() > 1 {
        return Err(format!("doc-check: unexpected argument {:?}", args[1]));
    }
    let root = repo_root();
    let mut pages = Vec::new();
    for page in doc_pages(&root) {
        if let Some(why) = is_exempt(&page) {
            println!("exempt: {page} ({why})");
            continue;
        }
        if !root.join(&page).is_file() {
            println!("links: 0 relative links checked, 1 broken");
            println!("  missing page: {page}");
            return Ok(1);
        }
        pages.push(page);
    }
    let mut findings = Vec::new();
    if matches!(command, "all" | "links") {
        findings.extend(check_links(&root, &pages));
    }
    if matches!(command, "all" | "anchors") {
        findings.extend(check_anchors(&root, &pages));
    }
    if matches!(command, "all" | "commands") {
        findings.extend(check_commands(&root, &pages));
    }
    for finding in &findings {
        println!("  {finding}");
    }
    if !findings.is_empty() {
        println!(
            "FAILED: {} findings across {} pages",
            findings.len(),
            pages.len()
        );
        return Ok(1);
    }
    println!("OK: {} pages clean", pages.len());
    Ok(0)
}
