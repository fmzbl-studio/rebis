//! Sync the Mosaic host bundle into a Fresco checkout.
//! Rust port of `contrib/vendor_mosaic.py`.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::repo_root;

const DIRECTORIES: &[&str] = &["src", "tests", "examples", "tools"];
const FILES: &[&str] = &[
    "Cargo.toml",
    "README.md",
    "CHANGELOG.md",
    "CONTRIBUTING.md",
    "LICENSE",
    "rustfmt.toml",
];

fn collect(dir: &Path, base: &Path, out: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().and_then(|name| name.to_str()) == Some("target") {
                continue;
            }
            collect(&path, base, out)?;
        } else if path.is_file() {
            let relative = path
                .strip_prefix(base)
                .map_err(|error| error.to_string())?
                .to_path_buf();
            out.insert(relative);
        }
    }
    Ok(())
}

pub fn run(args: &[String]) -> Result<i32, String> {
    let mut fresco: Option<PathBuf> = None;
    let mut check = false;
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            other if other.starts_with('-') => {
                return Err(format!("vendor: unknown option {other:?}"));
            }
            other => {
                if fresco.is_some() {
                    return Err("vendor: expected one Fresco workspace root".into());
                }
                fresco = Some(PathBuf::from(other));
            }
        }
    }
    let fresco = fresco.ok_or("vendor: expected a Fresco workspace root")?;
    let root = repo_root();
    let workspace =
        fs::canonicalize(&fresco).map_err(|error| format!("{}: {error}", fresco.display()))?;
    let destination = workspace.join("vendor/mosaic-lang");
    if !workspace.join("Cargo.toml").is_file() || !destination.is_dir() {
        return Err("expected a Fresco workspace with vendor/mosaic-lang".into());
    }
    let destination_canon = fs::canonicalize(&destination)
        .map_err(|error| format!("{}: {error}", destination.display()))?;
    let root_canon = fs::canonicalize(&root).map_err(|error| error.to_string())?;
    if destination_canon == root_canon || destination_canon.starts_with(&root_canon) {
        return Err("destination must be outside the Mosaic checkout".into());
    }
    let mut expected = BTreeSet::new();
    for name in FILES {
        expected.insert(PathBuf::from(name));
    }
    for directory in DIRECTORIES {
        let path = root.join(directory);
        if path.is_dir() {
            collect(&path, &root, &mut expected)?;
        }
    }
    let mut extras = Vec::new();
    for directory in DIRECTORIES {
        let path = destination.join(directory);
        if !path.is_dir() {
            continue;
        }
        let mut found = BTreeSet::new();
        collect(&path, &destination, &mut found)?;
        for relative in found {
            if !expected.contains(&relative) {
                extras.push(relative);
            }
        }
    }
    extras.sort();
    if !extras.is_empty() {
        for path in extras {
            eprintln!("extra vendored file: {}", path.display());
        }
        return Ok(1);
    }
    let mut changed = Vec::new();
    for relative in &expected {
        let source = root.join(relative);
        let target = destination.join(relative);
        let source_bytes =
            fs::read(&source).map_err(|error| format!("{}: {error}", source.display()))?;
        if target.is_file() {
            if let Ok(target_bytes) = fs::read(&target) {
                if source_bytes == target_bytes {
                    continue;
                }
            }
        }
        changed.push(relative.clone());
        if check {
            println!("differs: {}", relative.display());
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            fs::write(&target, source_bytes)
                .map_err(|error| format!("{}: {error}", target.display()))?;
        }
    }
    if check && !changed.is_empty() {
        return Ok(1);
    }
    if check {
        println!(
            "{}: {} files identical",
            destination.display(),
            expected.len()
        );
    } else {
        println!("{}: synced {} files", destination.display(), changed.len());
    }
    Ok(0)
}
