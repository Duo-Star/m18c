//! Development automation for m18c.
//!
//! Usage:
//!   cargo run -p m18c-xtask -- check-layers

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use toml::Value;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("check-layers") => match check_layers() {
            Ok(()) => {
                println!("layer check passed");
                ExitCode::SUCCESS
            }
            Err(errors) => {
                for error in errors {
                    eprintln!("layer violation: {error}");
                }
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: cargo run -p m18c-xtask -- check-layers");
            ExitCode::from(2)
        }
    }
}

fn check_layers() -> Result<(), Vec<String>> {
    let root = workspace_root();
    let crates_dir = root.join("crates");

    let mut errors = Vec::new();

    let entries = fs::read_dir(&crates_dir)
        .map_err(|err| vec![format!("cannot read {}: {err}", crates_dir.display())])?;

    for entry in entries.flatten() {
        let manifest_path = entry.path().join("Cargo.toml");
        if !manifest_path.is_file() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();
        let deps = read_dependencies(&manifest_path, &mut errors);
        check_allowed(&name, &deps, &mut errors);
        check_banned_sources(&entry.path(), &name, &mut errors);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("xtask lives in crates/m18c-xtask")
        .to_path_buf()
}

fn read_dependencies(manifest_path: &Path, errors: &mut Vec<String>) -> BTreeSet<String> {
    let mut deps = BTreeSet::new();
    let text = match fs::read_to_string(manifest_path) {
        Ok(text) => text,
        Err(err) => {
            errors.push(format!("cannot read {}: {err}", manifest_path.display()));
            return deps;
        }
    };

    let value: Value = match toml::from_str(&text) {
        Ok(value) => value,
        Err(err) => {
            errors.push(format!("invalid TOML {}: {err}", manifest_path.display()));
            return deps;
        }
    };

    collect_dep_tables(&value, &mut deps);
    deps
}

fn collect_dep_tables(value: &Value, deps: &mut BTreeSet<String>) {
    let Some(table) = value.as_table() else {
        return;
    };

    for (key, child) in table {
        if matches!(
            key.as_str(),
            "dependencies" | "dev-dependencies" | "build-dependencies"
        ) {
            if let Some(dep_table) = child.as_table() {
                deps.extend(dep_table.keys().cloned());
            }
        } else if key == "target"
            && let Some(targets) = child.as_table()
        {
            for target in targets.values() {
                collect_dep_tables(target, deps);
            }
        }
    }
}

fn check_allowed(name: &str, deps: &BTreeSet<String>, errors: &mut Vec<String>) {
    let allowed: &[&str] = match name {
        "m18c-domain" => &[],
        "m18c-core" => &["m18c-domain"],
        "m18c-app" => &["m18c-domain", "m18c-core"],
        "m18c-infra" => &["m18c-domain", "m18c-core"],
        "m18c-ui" => &[],
        "m18c-gui" => &[
            "m18c-domain",
            "m18c-core",
            "m18c-infra",
            "m18c-app",
            "m18c-ui",
        ],
        "m18c-cli" => &["m18c-domain", "m18c-core", "m18c-infra", "m18c-app"],
        "m18c-xtask" => return,
        _ => {
            errors.push(format!("{name}: unknown crate; add it to xtask rules"));
            return;
        }
    };

    for dep in deps {
        if dep.starts_with("m18c-") && !allowed.contains(&dep.as_str()) {
            errors.push(format!(
                "{name} must not depend on {dep} (allowed: {allowed:?})"
            ));
        }
    }
}

fn check_banned_sources(crate_dir: &Path, name: &str, errors: &mut Vec<String>) {
    let banned: &[&str] = match name {
        "m18c-domain" | "m18c-core" => &[
            "reqwest",
            "tokio",
            "std::fs",
            "egui::",
            "eframe",
            "tauri",
            "m18c_infra",
            "m18c_app",
            "m18c_gui",
            "m18c_cli",
        ],
        "m18c-ui" => &[
            "m18c_app",
            "m18c_core",
            "m18c_infra",
            "m18c_gui",
            "m18c_cli",
        ],
        _ => return,
    };

    let src = crate_dir.join("src");
    let mut files = Vec::new();
    collect_rs_files(&src, &mut files);

    for file in files {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for token in banned {
            if text.contains(token) {
                errors.push(format!(
                    "{} contains banned token {token:?}",
                    file.display()
                ));
            }
        }
    }
}

fn collect_rs_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}
