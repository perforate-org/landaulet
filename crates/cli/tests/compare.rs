//! How often it is right that a function no longer keeps what an earlier version of it promised:
//! over the functions in `versions/after.rs`, which say what is known of each, and were those in
//! `versions/before.rs`. What comes out is in `compare.md`. It needs Valgrind and git.

#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
#![expect(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

const BEFORE: &str = include_str!("versions/before.rs");
const AFTER: &str = include_str!("versions/after.rs");

fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

fn git(within: &Path, arguments: &[&str]) {
    let status = Command::new("git")
        .current_dir(within)
        .args(["-c", "user.name=test", "-c", "user.email=test@localhost"])
        .args(["-c", "commit.gpgsign=false"])
        .args(arguments)
        .status()
        .unwrap();
    assert!(status.success(), "git {arguments:?}");
}

/// A repository whose last commit has the functions as they were, and whose files have them as they
/// are now.
fn repository() -> PathBuf {
    let root = file("versions");
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    std::fs::create_dir_all(root.join("src")).unwrap();
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let landaulet = workspace.join("crates/rust").canonicalize().unwrap();
    let manifest = format!(
        "[package]\nname = \"versions\"\nedition = \"2024\"\n\n[workspace]\n\n\
         [dependencies]\nlandaulet = {{ path = \"{}\" }}\n",
        landaulet.display()
    );
    std::fs::write(root.join("Cargo.toml"), manifest).unwrap();
    // The crates that are there already.
    std::fs::copy(workspace.join("Cargo.lock"), root.join("Cargo.lock")).unwrap();
    std::fs::write(root.join("src/main.rs"), BEFORE).unwrap();
    git(&root, &["init", "--quiet"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "--message", "before"]);
    std::fs::write(root.join("src/main.rs"), AFTER).unwrap();
    root
}

fn compare(within: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_landaulet"))
        .current_dir(within)
        .args(["compare", "--since", "HEAD", "--format", "json"])
        .args(["--bin", "versions", "--batch"])
        .env("XDG_CACHE_HOME", file("versions-cache"))
        .env("CARGO_TARGET_DIR", file("versions-target"))
        .env("CARGO_NET_OFFLINE", "true")
        .output()
        .unwrap()
}

/// The functions, each with the first word of what is known of it.
fn known() -> impl Iterator<Item = (&'static str, &'static str)> {
    let mut word = "";
    AFTER.lines().filter_map(move |line| {
        if let Some(text) = line.strip_prefix("/// ") {
            word = text.split(':').next().unwrap();
        }
        let name = line.strip_prefix("fn ")?.split('(').next()?;
        let word = std::mem::take(&mut word);
        (!word.is_empty()).then_some((name, word))
    })
}

#[test]
fn how_often_it_is_right() {
    let root = repository();
    let output = compare(&root);
    let said = String::from_utf8(output.stdout).unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{said}{errors}");
    let compared: Value = serde_json::from_str(&said).unwrap();
    let functions = compared["functions"].as_array().unwrap();
    let rows = known().map(|(name, truth)| {
        let truth = truth.to_lowercase();
        let found = functions.iter().find(|it| it["name"] == name);
        let found = found.map_or("keeps", |it| it["verdict"].as_str().unwrap());
        let why = functions.iter().find(|it| it["name"] == name);
        let why = why.and_then(|it| it["because"][0].as_str());
        let why = why.map_or_else(String::new, |it| format!("`{it}`"));
        let judged = if found == truth { "right" } else { "WRONG" };
        format!("| `{name}` | {truth} | {found} | {why} | {judged} |\n")
    });
    let rows: String = rows.collect();
    let table = format!(
        "| Function | Known | Found | Because of | |\n| --- | --- | --- | --- | --- |\n{rows}"
    );
    assert!(
        include_str!("compare.md").contains(&table),
        "write into tests/compare.md:\n{table}\n{said}"
    );
    // Nothing is left of what was checked out.
    let trees = root.join(".git/worktrees");
    assert!(!trees.exists() || trees.read_dir().unwrap().next().is_none());
}
