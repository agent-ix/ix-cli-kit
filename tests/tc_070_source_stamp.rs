// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! TC-070: source identity of real checkouts, and the stamp a build script bakes.
//!
//! The tests need `git`. The build test compiles a small package that depends on this
//! crate by path.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "in a test, a panic is the failure report"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_cli_kit::version::{SourceState, source_identity};
use ix_trace_rs::trace;

fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn git(checkout: &Path, args: &[&str]) -> String {
    run(Command::new("git")
        .arg("-C")
        .arg(checkout)
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_AUTHOR_NAME", "fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@invalid")
        .env("GIT_COMMITTER_NAME", "fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@invalid"))
}

/// An empty directory of this name under the target directory.
fn scratch(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.exists() {
        fs::remove_dir_all(&path).unwrap();
    }
    fs::create_dir_all(&path).unwrap();
    path
}

/// Commit every file of `root` as a new checkout and return the revision.
fn commit(root: &Path) -> String {
    git(root, &["init", "--quiet"]);
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "fixture"]);
    git(root, &["rev-parse", "HEAD"])
}

#[trace("FR-007-AC-4")]
#[test]
fn only_the_cargo_marker_leaves_a_checkout_clean() {
    let root = scratch("tc-070-state");
    let inner = root.join("inner");
    fs::create_dir(&inner).unwrap();
    fs::write(inner.join("source"), "one").unwrap();
    fs::write(root.join("top"), "one").unwrap();
    let revision = commit(&root);
    let state = |directory: &Path| {
        let identity = source_identity(directory);
        assert_eq!(identity.revision, revision);
        identity.state
    };

    fs::write(root.join(".cargo-ok"), "").unwrap();
    assert_eq!(state(&root), SourceState::Clean);
    assert_eq!(state(&inner), SourceState::Clean);

    // A change outside the given subdirectory still counts.
    fs::write(root.join("top"), "two").unwrap();
    assert_eq!(state(&inner), SourceState::Dirty);
    fs::write(root.join("top"), "one").unwrap();
    assert_eq!(state(&inner), SourceState::Clean);

    fs::write(inner.join("untracked"), "").unwrap();
    assert_eq!(state(&root), SourceState::Dirty);
}

/// A committed package whose build script bakes the identity with this crate.
fn package(root: &Path) -> String {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        format!(
            "[package]\nname = \"stamped\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [build-dependencies]\nix-cli-kit = {{ path = {:?} }}\n\n[workspace]\n",
            env!("CARGO_MANIFEST_DIR")
        ),
    )
    .unwrap();
    fs::write(
        root.join("build.rs"),
        "fn main() {\n    let root = std::env::var_os(\"CARGO_MANIFEST_DIR\").unwrap();\n    \
         let _ = ix_cli_kit::version::build::emit_source_provenance(\"STAMP\", root.as_ref());\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("src/main.rs"),
        "fn main() {\n    println!(\"{} {}\", env!(\"STAMP_SOURCE_REVISION\"), \
         env!(\"STAMP_SOURCE_STATE\"));\n}\n",
    )
    .unwrap();
    fs::write(root.join(".gitignore"), "Cargo.lock\n").unwrap();
    // Makes the two commits differ.
    fs::write(root.join("name"), root.display().to_string()).unwrap();
    commit(root)
}

/// Build a package into `target` and return what its binary reports.
fn stamp(package: &Path, target: &Path) -> String {
    run(Command::new(env!("CARGO"))
        .args(["build", "--offline", "--quiet"])
        .current_dir(package)
        .env("CARGO_TARGET_DIR", target));
    run(&mut Command::new(target.join("debug").join("stamped")))
}

#[trace("FR-007-AC-5")]
#[test]
fn checkouts_that_share_a_build_directory_keep_their_own_stamp() {
    let root = scratch("tc-070-shared");
    let [first, second, target] = ["first", "second", "target"].map(|name| root.join(name));
    // Both exist before the first build, so that file times show nothing new in either.
    let first_revision = package(&first);
    let second_revision = package(&second);

    assert_eq!(stamp(&first, &target), format!("{first_revision} clean"));
    assert_eq!(stamp(&second, &target), format!("{second_revision} clean"));
    assert_eq!(stamp(&first, &target), format!("{first_revision} clean"));
}
