// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! The Cargo channel, observed from a consumer installed under `.cargo/bin`.
//!
//! `cargo` is a script that records its call. The caller's directory holds
//! another one, which a relative `PATH` entry would select.

#![cfg(all(feature = "self-update", unix))]
#![allow(
    clippy::unwrap_used,
    reason = "in a test, a panic IS the failure report; the production lints stand"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Command;

use ix_trace_rs::trace;

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// `tc_033`: an update runs the operator's Cargo with the repository's lockfile,
/// and nothing in the caller's directory selects the program.
#[trace("FR-018-AC-7", "FR-018-AC-8")]
#[test]
fn tc_033_a_cargo_update_is_locked_and_independent_of_the_callers_directory() {
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tc_033-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let bin = root.join("home/.cargo/bin");
    let project = root.join("project");
    let log = root.join("calls");
    fs::create_dir_all(&bin).unwrap();
    let consumer = bin.join("fixture");
    fs::hard_link(env!("CARGO_BIN_EXE_self_update_fixture"), &consumer).unwrap();
    script(
        &root.join("tools/cargo"),
        &format!(
            "pwd -P > '{log}'\necho \"$*\" >> '{log}'",
            log = log.display()
        ),
    );
    script(&project.join("tools/cargo"), "exit 1");

    let search = std::env::join_paths([Path::new("tools"), &root.join("tools")]).unwrap();
    let output = Command::new(&consumer)
        .current_dir(&project)
        .env("PATH", search)
        .output()
        .unwrap();
    let calls = fs::read_to_string(&log);
    let directory = bin.canonicalize().unwrap();
    fs::remove_dir_all(&root).unwrap();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        calls.unwrap(),
        format!(
            "{}\ninstall --git https://example.invalid/fixture-cli --locked --force\n",
            directory.display()
        )
    );
}
