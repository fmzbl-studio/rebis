//! Markdown-paper builders and listing checker.
//! Rust port of `paper/mdpaper.py`, `paper/build-*-paper.py` and
//! `paper/check-listings.py`.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::json::{self, Json};
use crate::repo_root;

fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            other => out.push(other),
        }
    }
    out
}

fn replace_code(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'`' {
            if let Some(rel) = bytes[index + 1..].iter().position(|&b| b == b'`') {
                let close = index + 1 + rel;
                if close > index + 1 {
                    out.push_str("<code>");
                    out.push_str(&text[index + 1..close]);
                    out.push_str("</code>");
                    index = close + 1;
                    continue;
                }
            }
        }
        let ch = text[index..].chars().next().unwrap();
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

fn replace_double_star(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'*') {
            let inner_start = index + 2;
            let mut close = inner_start;
            while close < bytes.len() && bytes[close] != b'*' {
                close += 1;
            }
            if close > inner_start
                && bytes.get(close) == Some(&b'*')
                && bytes.get(close + 1) == Some(&b'*')
            {
                out.push_str("<strong>");
                out.push_str(&text[inner_start..close]);
                out.push_str("</strong>");
                index = close + 2;
                continue;
            }
        }
        let ch = text[index..].chars().next().unwrap();
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

fn replace_single_star(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'*' {
            let inner_start = index + 1;
            let mut close = inner_start;
            while close < bytes.len() && bytes[close] != b'*' {
                close += 1;
            }
            if close > inner_start && bytes.get(close) == Some(&b'*') {
                out.push_str("<em>");
                out.push_str(&text[inner_start..close]);
                out.push_str("</em>");
                index = close + 1;
                continue;
            }
        }
        let ch = text[index..].chars().next().unwrap();
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

fn replace_links(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'[' {
            if let Some(label_rel) = bytes[index + 1..].iter().position(|&b| b == b']') {
                let label_end = index + 1 + label_rel;
                if label_end > index + 1 && bytes.get(label_end + 1) == Some(&b'(') {
                    if let Some(url_rel) = bytes[label_end + 2..].iter().position(|&b| b == b')') {
                        let url_end = label_end + 2 + url_rel;
                        out.push_str("<a href=\"");
                        out.push_str(&text[label_end + 2..url_end]);
                        out.push_str("\">");
                        out.push_str(&text[index + 1..label_end]);
                        out.push_str("</a>");
                        index = url_end + 1;
                        continue;
                    }
                }
            }
        }
        let ch = text[index..].chars().next().unwrap();
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

fn inline(text: &str) -> String {
    let escaped = html_escape(text);
    let code = replace_code(&escaped);
    let bold = replace_double_star(&code);
    let italic = replace_single_star(&bold);
    replace_links(&italic)
}

fn separator(line: &str) -> bool {
    line.starts_with('|')
        && line.len() > 1
        && line[1..]
            .chars()
            .all(|ch| ch.is_whitespace() || matches!(ch, ':' | '|' | '-'))
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

pub fn markdown(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut para: Vec<String> = Vec::new();
    let mut code: Vec<String> = Vec::new();
    let mut in_code = false;
    let mut list_kind: Option<&str> = None;
    let mut table: Vec<String> = Vec::new();

    fn flush_para(out: &mut Vec<String>, para: &mut Vec<String>) {
        if !para.is_empty() {
            let joined = para
                .iter()
                .map(|line| line.trim())
                .collect::<Vec<_>>()
                .join(" ");
            out.push(format!("<p>{}</p>", inline(&joined)));
            para.clear();
        }
    }
    fn close_list(out: &mut Vec<String>, list_kind: &mut Option<&str>) {
        if let Some(kind) = list_kind.take() {
            out.push(format!("</{kind}>"));
        }
    }
    fn flush_table(out: &mut Vec<String>, table: &mut Vec<String>) {
        if table.is_empty() {
            return;
        }
        let mut header: Option<&str> = None;
        let mut body_start = 0;
        if table.len() >= 2 && separator(&table[1]) {
            header = Some(table[0].as_str());
            body_start = 2;
        }
        let mut rows = vec!["<table>".to_string()];
        if let Some(header) = header {
            let mut row = String::from("<thead><tr>");
            for cell in cells(header) {
                row.push_str("<th>");
                row.push_str(&inline(&cell));
                row.push_str("</th>");
            }
            row.push_str("</tr></thead>");
            rows.push(row);
        }
        rows.push("<tbody>".to_string());
        for row_line in &table[body_start..] {
            if separator(row_line) {
                continue;
            }
            let mut row = String::from("<tr>");
            for cell in cells(row_line) {
                row.push_str("<td>");
                row.push_str(&inline(&cell));
                row.push_str("</td>");
            }
            row.push_str("</tr>");
            rows.push(row);
        }
        rows.push("</tbody></table>".to_string());
        out.push(rows.join(""));
        table.clear();
    }

    for line in text.lines() {
        let figure = if !in_code && line.starts_with("[[FIGURE:") && line.ends_with("]]") {
            let inner = &line["[[FIGURE:".len()..line.len() - 2];
            inner.split_once('|').filter(|(filename, caption)| {
                !filename.is_empty() && !filename.contains(['|', ']']) && !caption.is_empty()
            })
        } else {
            None
        };
        if let Some((filename, caption)) = figure {
            flush_para(&mut out, &mut para);
            close_list(&mut out, &mut list_kind);
            flush_table(&mut out, &mut table);
            out.push(format!(
                "<figure class=\"full\"><img src=\"assets/{}\" alt=\"\"><figcaption>{}</figcaption></figure>",
                html_escape(filename),
                inline(caption)
            ));
            continue;
        }
        if line.starts_with("```") {
            flush_para(&mut out, &mut para);
            close_list(&mut out, &mut list_kind);
            flush_table(&mut out, &mut table);
            if in_code {
                out.push(format!(
                    "<pre><code>{}</code></pre>",
                    html_escape(&code.join("\n"))
                ));
                code.clear();
                in_code = false;
            } else {
                in_code = true;
            }
            continue;
        }
        if in_code {
            code.push(line.to_string());
            continue;
        }
        let hashes = line.chars().take_while(|&c| c == '#').count();
        if (1..=4).contains(&hashes)
            && line[hashes..]
                .chars()
                .next()
                .is_some_and(char::is_whitespace)
        {
            flush_para(&mut out, &mut para);
            close_list(&mut out, &mut list_kind);
            flush_table(&mut out, &mut table);
            out.push(format!(
                "<h{hashes}>{}</h{hashes}>",
                inline(line[hashes..].trim_start())
            ));
            continue;
        }
        if line.starts_with("- ") || line.starts_with("* ") {
            flush_para(&mut out, &mut para);
            if list_kind != Some("ul") {
                close_list(&mut out, &mut list_kind);
                out.push("<ul>".into());
                list_kind = Some("ul");
            }
            out.push(format!("<li>{}</li>", inline(line[2..].trim_start())));
            continue;
        }
        let ordered = {
            let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0
                && line[digits..].starts_with('.')
                && line[digits + 1..]
                    .chars()
                    .next()
                    .is_some_and(char::is_whitespace)
            {
                Some(line[digits + 2..].trim_start())
            } else {
                None
            }
        };
        if let Some(content) = ordered {
            flush_para(&mut out, &mut para);
            if list_kind != Some("ol") {
                close_list(&mut out, &mut list_kind);
                out.push("<ol>".into());
                list_kind = Some("ol");
            }
            out.push(format!("<li>{}</li>", inline(content)));
            continue;
        }
        if line.starts_with('|') {
            flush_para(&mut out, &mut para);
            close_list(&mut out, &mut list_kind);
            table.push(line.to_string());
            continue;
        }
        if line.trim().is_empty() {
            flush_para(&mut out, &mut para);
            close_list(&mut out, &mut list_kind);
            flush_table(&mut out, &mut table);
            continue;
        }
        para.push(line.to_string());
    }
    flush_para(&mut out, &mut para);
    close_list(&mut out, &mut list_kind);
    flush_table(&mut out, &mut table);
    out.join("\n")
}

fn document(title: &str, css: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\n<title>{title}</title>\n<link rel=\"stylesheet\" href=\"{css}\"></head><body><article>{body}</article></body></html>"
    )
}

pub fn build_paper(args: &[String]) -> Result<i32, String> {
    let kind = args
        .first()
        .map(String::as_str)
        .ok_or("paper-build: expected examples|systems|category")?;
    let root = repo_root();
    let paper = root.join("paper");
    let output_arg = args.get(1).map(PathBuf::from);
    let (document_text, default_output) = match kind {
        "examples" => {
            let text = fs::read_to_string(paper.join("examples-paper.md"))
                .map_err(|error| format!("examples-paper.md: {error}"))?;
            let body = markdown(&text);
            (
                document("Mosaic by Example", "examples-paper.css", &body),
                paper.join("examples-paper.html"),
            )
        }
        "category" => {
            let text = fs::read_to_string(paper.join("category-paper.md"))
                .map_err(|error| format!("category-paper.md: {error}"))?;
            let body = markdown(&text);
            (
                document(
                    "Categorical Types and Cost Contracts in Mosaic",
                    "category-paper.css",
                    &body,
                ),
                paper.join("category-paper.html"),
            )
        }
        "systems" => {
            let parts: Vec<PathBuf> = vec![
                paper.join("systems-paper.md"),
                root.join("docs/SPEC.md"),
                root.join("docs/HOSTS.md"),
                root.join("docs/STD.md"),
                root.join("docs/STD_API.md"),
                root.join("docs/AGENT_GUIDE.md"),
                root.join("docs/STD_CONTEXT.md"),
            ];
            let labels = [
                "Appendix A · Normative language specification",
                "Appendix B · Host contract",
                "Appendix C · Standard-library architecture",
                "Appendix D · Standard-library API",
                "Appendix E · Authoring large programs",
                "Appendix F · Context applications",
            ];
            let mut sections = Vec::new();
            for (index, path) in parts.iter().enumerate() {
                let text = fs::read_to_string(path)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                if index > 0 {
                    sections.push(format!(
                        "<div class=\"appendix-label\">{}</div>",
                        labels[index - 1]
                    ));
                }
                sections.push(markdown(&text));
            }
            let body = sections.join("\n");
            (
                document(
                    "Mosaic: Semantics, Expansion, and Large Agent Systems",
                    "systems-paper.css",
                    &body,
                ),
                paper.join("systems-paper.html"),
            )
        }
        other => return Err(format!("paper-build: unknown paper {other:?}")),
    };
    let output = output_arg.unwrap_or(default_output);
    fs::write(&output, document_text).map_err(|error| format!("{}: {error}", output.display()))?;
    println!("{}", output.display());
    Ok(0)
}

fn extract_mosaic_listings(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("```mosaic\n") {
        let after = &rest[start + "```mosaic\n".len()..];
        if let Some(end) = after.find("\n```") {
            out.push(after[..end].to_string());
            rest = &after[end + "\n```".len()..];
        } else {
            break;
        }
    }
    out
}

pub fn check_listings(_args: &[String]) -> Result<i32, String> {
    let root = repo_root();
    let papers = ["systems-paper.md", "examples-paper.md", "category-paper.md"];
    let mut programs: Vec<(String, String)> = Vec::new();
    for name in papers {
        let path = root.join("paper").join(name);
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let found = extract_mosaic_listings(&text);
        if found.is_empty() {
            eprintln!("{name} contains no Mosaic listings");
            return Ok(1);
        }
        for program in found {
            programs.push((name.to_string(), program));
        }
    }
    let relative = "docs/STD_CONTEXT.md";
    let path = root.join(relative);
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    for program in extract_mosaic_listings(&text) {
        programs.push((relative.to_string(), program));
    }
    let status = Command::new("cargo")
        .args(["build", "--quiet", "-p", "mosaic-lang", "--bin", "mosaic"])
        .current_dir(&root)
        .status()
        .map_err(|error| format!("cargo build: {error}"))?;
    if !status.success() {
        return Err(format!("cargo build failed with {status}"));
    }
    let metadata = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(&root)
        .output()
        .map_err(|error| format!("cargo metadata: {error}"))?;
    if !metadata.status.success() {
        return Err("cargo metadata failed".into());
    }
    let metadata_text = String::from_utf8_lossy(&metadata.stdout);
    let metadata_json =
        json::parse(&metadata_text).map_err(|error| format!("cargo metadata: {error}"))?;
    let target = metadata_json
        .get("target_directory")
        .and_then(Json::as_str)
        .ok_or("cargo metadata: missing target_directory")?;
    let binary = Path::new(target).join("debug").join("mosaic");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let temp = std::env::temp_dir().join(format!("mosaic-paper-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&temp).map_err(|error| format!("{}: {error}", temp.display()))?;
    for (index, (name, program)) in programs.iter().enumerate() {
        let listing = temp.join(format!("listing-{:02}.mosaic", index + 1));
        fs::write(&listing, program).map_err(|error| format!("{}: {error}", listing.display()))?;
        let result = Command::new(&binary)
            .arg("check")
            .arg(&listing)
            .current_dir(&root)
            .stdout(Stdio::null())
            .status()
            .map_err(|error| format!("{}: {error}", binary.display()))?;
        if !result.success() {
            let _ = fs::remove_dir_all(&temp);
            eprintln!("{name}: listing {} does not parse", index + 1);
            return Ok(1);
        }
    }
    let _ = fs::remove_dir_all(&temp);
    let mut names: Vec<&str> = papers.to_vec();
    names.push("docs/STD_CONTEXT.md");
    for name in names {
        let count = programs.iter().filter(|(source, _)| source == name).count();
        println!("{name}: {count} Mosaic listings parse");
    }
    Ok(0)
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_browser() -> Option<PathBuf> {
    if let Some(explicit) = env::var_os("CHROMIUM") {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    for name in ["chromium", "google-chrome", "chrome"] {
        if let Some(found) = find_in_path(name) {
            return Some(found);
        }
    }
    let home = env::var_os("HOME")?;
    fn walk(dir: &Path, depth: usize) -> Option<PathBuf> {
        if depth > 8 {
            return None;
        }
        let entries = fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = walk(&path, depth + 1) {
                    return Some(found);
                }
            } else if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                if matches!(name, "chromium" | "chrome" | "chrome-headless-shell") {
                    return Some(path);
                }
            }
        }
        None
    }
    walk(&PathBuf::from(home).join(".fresco/browser"), 0)
}

pub fn render(args: &[String]) -> Result<i32, String> {
    let kind = args
        .first()
        .map(String::as_str)
        .ok_or("paper-render: expected paper|examples|systems|category|presentation")?;
    let root = repo_root();
    let paper = root.join("paper");
    let (input, default_output) = match kind {
        "paper" => (paper.join("paper.html"), paper.join("paper.pdf")),
        "examples" => (
            paper.join("examples-paper.html"),
            paper.join("mosaic-by-example.pdf"),
        ),
        "systems" => (
            paper.join("systems-paper.html"),
            paper.join("mosaic-systems-paper.pdf"),
        ),
        "category" => (
            paper.join("category-paper.html"),
            paper.join("category-paper.pdf"),
        ),
        "presentation" => (
            root.join("presentation/presentation.html"),
            root.join("presentation/mosaic-philosophy.pdf"),
        ),
        other => return Err(format!("paper-render: unknown target {other:?}")),
    };
    let output = args.get(1).map(PathBuf::from).unwrap_or(default_output);
    if !input.is_file() || fs::metadata(&input).map(|m| m.len()).unwrap_or(0) == 0 {
        eprintln!(
            "paper: required source is missing or empty: {}",
            input.display()
        );
        return Ok(1);
    }
    if kind == "paper" {
        for required in [
            paper.join("paper.css"),
            paper.join("assets/05_agent_architecture.svg"),
            paper.join("assets/06_canvas_editor.svg"),
        ] {
            if !required.is_file() || fs::metadata(&required).map(|m| m.len()).unwrap_or(0) == 0 {
                eprintln!(
                    "paper: required source is missing or empty: {}",
                    required.display()
                );
                return Ok(1);
            }
        }
    }
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let weasyprint = env::var_os("WEASYPRINT")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .or_else(|| find_in_path("weasyprint"))
        .or_else(|| {
            let fallback = PathBuf::from("/home/facu/code/ra/.venv/bin/weasyprint");
            fallback.is_file().then_some(fallback)
        });
    let rendered = if kind == "paper" && weasyprint.is_some() {
        let renderer = weasyprint.as_ref().unwrap();
        Command::new(renderer)
            .arg("--base-url")
            .arg(&paper)
            .args(["--pdf-tags", "--srgb", "--optimize-images"])
            .arg(&input)
            .arg(&output)
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    } else if let Some(browser) = find_browser() {
        Command::new(browser)
            .args([
                "--headless",
                "--disable-gpu",
                "--no-sandbox",
                "--allow-file-access-from-files",
                "--no-pdf-header-footer",
            ])
            .arg(format!("--print-to-pdf={}", output.display()))
            .arg(format!("file://{}", input.display()))
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    } else {
        eprintln!("paper: no HTML-to-PDF renderer found");
        eprintln!("set WEASYPRINT=/path/to/weasyprint or CHROMIUM=/path/to/chromium");
        return Ok(1);
    };
    if !rendered || fs::metadata(&output).map(|m| m.len()).unwrap_or(0) == 0 {
        eprintln!(
            "paper: renderer did not create a non-empty PDF: {}",
            output.display()
        );
        return Ok(1);
    }
    println!("paper: wrote {}", output.display());
    Ok(0)
}
