#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn fixture(command: &str, outputs: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    git(dir.path(), &["config", "user.email", "test@example.com"]);
    git(dir.path(), &["config", "user.name", "Test"]);
    git(dir.path(), &["config", "commit.gpgsign", "false"]);
    let quoted = serde_json::to_string(command).unwrap();
    let outputs = serde_json::to_string(outputs).unwrap();
    fs::write(
        dir.path().join("bver.toml"),
        format!(
            r#"current-version = "1.2.3"
[[file]]
src = "version.txt"
[[hook]]
command = ["sh", "-c", {quoted}]
files = {outputs}
[git]
actions = ["commit", "tag"]
run-pre-commit = "disabled"
tag-template = "v{{new-version}}"
"#
        ),
    )
    .unwrap();
    fs::write(dir.path().join("version.txt"), "1.2.3\n").unwrap();
    fs::write(dir.path().join("Cargo.lock"), "old lock\n").unwrap();
    fs::write(dir.path().join("unrelated.txt"), "original\n").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "initial"]);
    dir
}

fn bump(root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bver"))
        .args(["bump", "patch", "--yes"])
        .current_dir(root)
        .output()
        .unwrap()
}

#[test]
fn hook_outputs_are_committed_and_tagged_without_unrelated_edits() {
    let dir = fixture(
        "cp version.txt Cargo.lock; cp version.txt new.lock",
        &["Cargo.lock", "new.lock"],
    );
    fs::write(dir.path().join("unrelated.txt"), "user edit\n").unwrap();
    fs::create_dir(dir.path().join("nested")).unwrap();
    let result = bump(&dir.path().join("nested"));
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(git(dir.path(), &["show", "v1.2.4:Cargo.lock"]), "1.2.4\n");
    assert_eq!(git(dir.path(), &["show", "v1.2.4:new.lock"]), "1.2.4\n");
    assert_eq!(
        git(dir.path(), &["show", "v1.2.4:unrelated.txt"]),
        "original\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("unrelated.txt")).unwrap(),
        "user edit\n"
    );
}

#[test]
fn failed_hook_restores_existing_edits_and_removes_new_outputs_without_committing() {
    let dir = fixture(
        "cp version.txt Cargo.lock; touch new.lock; exit 7",
        &["Cargo.lock", "new.lock"],
    );
    fs::write(dir.path().join("Cargo.lock"), "user lock edit\n").unwrap();
    let before = git(dir.path(), &["rev-parse", "HEAD"]);
    let result = bump(dir.path());
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Hook"));
    assert_eq!(
        fs::read_to_string(dir.path().join("version.txt")).unwrap(),
        "1.2.3\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("Cargo.lock")).unwrap(),
        "user lock edit\n"
    );
    assert!(!dir.path().join("new.lock").exists());
    assert_eq!(git(dir.path(), &["rev-parse", "HEAD"]), before);
    assert!(git(dir.path(), &["tag"]).is_empty());
}

#[test]
fn invalid_hook_output_is_rejected_before_editing() {
    let dir = fixture("exit 0", &["../outside.lock"]);
    assert!(!bump(dir.path()).status.success());
    assert_eq!(
        fs::read_to_string(dir.path().join("version.txt")).unwrap(),
        "1.2.3\n"
    );
}

#[test]
fn selective_commit_refuses_an_existing_index() {
    let dir = fixture("cp version.txt Cargo.lock", &["Cargo.lock"]);
    fs::write(dir.path().join("unrelated.txt"), "staged user edit\n").unwrap();
    git(dir.path(), &["add", "unrelated.txt"]);
    let result = bump(dir.path());
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("staged changes"));
    assert_eq!(
        fs::read_to_string(dir.path().join("version.txt")).unwrap(),
        "1.2.3\n"
    );
    assert_eq!(
        git(dir.path(), &["diff", "--cached", "--name-only"]),
        "unrelated.txt\n"
    );
}

#[test]
fn invalid_git_actions_are_rejected_before_editing() {
    let dir = fixture("exit 0", &[]);
    let config = dir.path().join("bver.toml");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("actions = [\"commit\", \"tag\"]", "actions = [\"tag\"]"),
    )
    .unwrap();
    assert!(!bump(dir.path()).status.success());
    assert_eq!(
        fs::read_to_string(dir.path().join("version.txt")).unwrap(),
        "1.2.3\n"
    );
}
