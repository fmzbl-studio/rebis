//! PDF build and text-overflow checks. Rust port of `docs/build.py` and
//! `scripts/pdf_check.py`. Pandoc and Tectonic remain external tools.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::repo_root;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_named(work: &Path, source_dir: &Path, names: &[&str]) -> Result<(), String> {
    for name in names {
        let source = source_dir.join(name);
        let bytes = fs::read(&source).map_err(|error| format!("{}: {error}", source.display()))?;
        fs::write(work.join(name), bytes)
            .map_err(|error| format!("{}: {error}", work.join(name).display()))?;
    }
    Ok(())
}

fn replace_href(body: &str) -> String {
    const BASE: &str = "https://github.com/fmzbl/mosaic/blob/main/src/reference_docs/";
    let mut out = String::new();
    let mut rest = body;
    while let Some(start) = rest.find("\\href{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 6..];
        let Some(close) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let target = &after[..close];
        if target.ends_with(".md") && !target.contains('}') {
            out.push_str("\\href{");
            out.push_str(BASE);
            if let Some(stripped) = target.strip_prefix("../") {
                out.push_str(stripped);
            } else {
                out.push_str("docs/");
                out.push_str(target);
            }
            out.push('}');
        } else {
            out.push_str("\\href{");
            out.push_str(target);
            out.push('}');
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

pub fn build_docs() -> Result<i32, String> {
    let root = repo_root();
    let docs = root.join("docs");
    let examples = root.join("examples");
    let spec_path = root.join("src/reference_docs/docs/SPEC.md");
    let spec = fs::read_to_string(&spec_path)
        .map_err(|error| format!("{}: {error}", spec_path.display()))?;
    let marker = "## `$` does not run its operands";
    let source = spec
        .split_once(marker)
        .map(|(before, _)| before)
        .unwrap_or(&spec);

    let mut child = Command::new("pandoc")
        .args(["-f", "gfm", "-t", "latex", "--no-highlight"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| format!("pandoc: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("pandoc stdin unavailable")?
        .write_all(source.as_bytes())
        .map_err(|error| format!("pandoc stdin: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("pandoc: {error}"))?;
    if !output.status.success() {
        return Err(format!("pandoc failed with {}", output.status));
    }
    let pandoc_body = String::from_utf8_lossy(&output.stdout).into_owned();
    let remainder = pandoc_body
        .split_once("\n\n")
        .map(|(_, rest)| rest)
        .unwrap_or(&pandoc_body);
    let mut body = format!("\\section{{Grammar and evaluation rules}}\n{remainder}");
    body = body
        .replace("@{}ll@{}", "@{}p{.27\\linewidth}p{.67\\linewidth}@{}")
        .replace(
            "@{}lll@{}",
            "@{}p{.16\\linewidth}p{.32\\linewidth}p{.43\\linewidth}@{}",
        );
    body = replace_href(&body);
    body = body
        .replace('∩', "$\\cap$")
        .replace('≡', "$\\equiv$")
        .replace('−', "$\\mathord{-}$");

    let temp = TempDir::new("mosaic-docs")?;
    let work = &temp.0;
    fs::write(work.join("language.tex"), body).map_err(|error| format!("language.tex: {error}"))?;
    copy_named(work, &docs, &["mosaic.tex"])?;
    let mut overfull: Vec<String> = Vec::new();
    let mut run_tectonic = |name: &str| -> Result<(), String> {
        let output = Command::new("tectonic")
            .arg(name)
            .current_dir(work)
            .output()
            .map_err(|error| format!("tectonic: {error}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        print!("{stdout}{stderr}");
        if !output.status.success() {
            return Err(format!("tectonic {name} failed with {}", output.status));
        }
        for line in stdout.lines().chain(stderr.lines()) {
            if line.contains("Overfull \\hbox") {
                overfull.push(line.to_string());
            }
        }
        Ok(())
    };
    run_tectonic("mosaic.tex")?;
    copy_named(work, &examples, &["triage.mosaic", "echo.rs"])?;
    copy_named(work, &docs, &["guide.tex"])?;
    run_tectonic("guide.tex")?;
    if !overfull.is_empty() {
        eprintln!("docs: {} overfull box(es):", overfull.len());
        for line in &overfull {
            eprintln!("  {line}");
        }
        return Ok(1);
    }
    for name in ["mosaic.pdf", "guide.pdf"] {
        let bytes = fs::read(work.join(name))
            .map_err(|error| format!("{}: {error}", work.join(name).display()))?;
        fs::write(docs.join(name), bytes)
            .map_err(|error| format!("{}: {error}", docs.join(name).display()))?;
    }
    Ok(0)
}

pub fn pdf_check() -> Result<i32, String> {
    let root = repo_root();
    let docs = root.join("docs");
    let guide = docs.join("guide.tex");
    if Command::new("tectonic").arg("--version").output().is_err() {
        eprintln!("pdf: tectonic not found on PATH");
        return Ok(1);
    }
    if !guide.is_file() {
        eprintln!("pdf: missing {}", guide.display());
        return Ok(1);
    }
    let temp = TempDir::new("mosaic-pdf")?;
    let work = &temp.0;
    copy_named(work, &docs, &["guide.tex"])?;
    copy_named(work, &root.join("examples"), &["triage.mosaic", "echo.rs"])?;
    let output = Command::new("tectonic")
        .args(["--keep-logs", "guide.tex"])
        .current_dir(work)
        .output()
        .map_err(|error| format!("tectonic: {error}"))?;
    let log_path = work.join("guide.log");
    if !output.status.success() || !log_path.is_file() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        eprintln!("pdf: tectonic rc={}; no usable log", output.status);
        let tail = |text: &str| -> String {
            let chars: Vec<char> = text.chars().collect();
            let start = chars.len().saturating_sub(2000);
            chars[start..].iter().collect()
        };
        eprintln!("{}", tail(&stdout));
        eprintln!("{}", tail(&stderr));
        return Ok(1);
    }
    let log = fs::read_to_string(&log_path).unwrap_or_default();
    let overfull: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("Overfull \\hbox"))
        .collect();
    if !overfull.is_empty() {
        println!("pdf: {} overfull box(es) in the guide:", overfull.len());
        for line in overfull {
            println!("  {line}");
        }
        return Ok(1);
    }
    println!("pdf: guide renders, 0 overfull boxes");
    Ok(0)
}
