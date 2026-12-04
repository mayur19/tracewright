//! Every task ID mentioned in the code, the budgets, the scripts or the
//! spec must exist in docs/TASKS.md.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ids_in(text: &str) -> BTreeSet<String> {
    let b = text.as_bytes();
    let mut out = BTreeSet::new();
    let mut i = 0;
    while i + 3 < b.len() {
        if &b[i..i + 3] == b"TW-" && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) {
            let mut j = i + 3;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 3 {
                out.insert(String::from_utf8_lossy(&b[i..j]).into_owned());
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == "target" || name == "node_modules" || name == "dist" {
            continue;
        }
        if p.is_dir() {
            walk(&p, out);
        } else if ["rs", "ts", "mjs", "json", "md"].iter().any(|x| name.ends_with(&format!(".{x}"))) {
            out.push(p);
        }
    }
}

#[test]
fn every_referenced_task_exists() {
    let r = root();
    let tasks = std::fs::read_to_string(r.join("docs/TASKS.md")).unwrap();
    let defined: BTreeSet<String> = tasks
        .lines()
        .filter_map(|l| l.strip_prefix("### "))
        .flat_map(|l| ids_in(l))
        .collect();
    assert!(defined.len() >= 150, "only {} tasks defined", defined.len());
    let mut files = Vec::new();
    for d in ["crates", "web/src", "budgets", "scripts"] {
        walk(&r.join(d), &mut files);
    }
    files.push(r.join("docs/SPEC.md"));
    files.push(r.join("README.md"));
    let mut missing = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        for id in ids_in(&text) {
            if !defined.contains(&id) {
                missing.push(format!("{} in {}", id, f.display()));
            }
        }
    }
    assert!(missing.is_empty(), "task IDs not in TASKS.md: {missing:?}");
}
