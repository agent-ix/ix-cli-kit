// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Stream discipline and the exit taxonomy, observed from outside the process.
//!
//! Provenance: `quire-cli/src/io.rs:206-221` records the incident these tests
//! prevent recurring — a run that produced a 0-byte stdout file while 90,462
//! bytes went to stderr.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "in a test, a panic IS the failure report; the production lints stand"
)]

use std::process::Command;

use ix_cli_kit::Outcome;

const FIXTURE: &str = env!("CARGO_BIN_EXE_version_fixture");

/// Trace: FR-003-AC-1
/// Trace: FR-003-AC-2
/// Trace: FR-003-AC-7
/// `tc_010`: the payload lands on stdout, the diagnostic lands on stderr, and
/// neither appears on the other stream.
#[test]
fn tc_010_results_go_to_stdout_and_diagnostics_go_to_stderr() {
    let output = Command::new(FIXTURE).arg("report").output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();

    // The fixture exits `Internal` when a write failed, so `Partial` shows none did.
    assert_eq!(
        output.status.code(),
        Some(i32::from(Outcome::Partial.code()))
    );
    assert!(
        !stdout.is_empty(),
        "stdout was empty; stderr was {stderr:?}"
    );
    assert!(stdout.starts_with('{'), "{stdout:?}");
    assert!(
        !stdout.contains("finding"),
        "a diagnostic reached stdout: {stdout:?}"
    );
    assert!(stderr.contains("one finding was reported"), "{stderr:?}");
    assert!(
        !stderr.contains("\"alpha\": {"),
        "the payload reached stderr: {stderr:?}"
    );
}

/// Trace: FR-001-AC-2
/// `tc_011`: a run with findings exits `Partial` (1) and still carries a complete
/// payload. This is the distinction three of five surveyed CLIs invented
/// independently and none of them could express in its exit code.
#[test]
fn tc_011_findings_present_exits_partial_and_still_carries_a_payload() {
    let output = Command::new(FIXTURE).arg("report").output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(i32::from(Outcome::Partial.code()))
    );
    assert!(Outcome::Partial.carries_payload());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(parsed["alpha"]["a"], 1);
}

/// Trace: FR-006-AC-5
/// `tc_012`: results are emitted canonically — keys sorted at every depth — so a
/// consumer can diff two runs byte for byte.
#[test]
fn tc_012_the_emitted_payload_is_canonical_at_every_depth() {
    let output = Command::new(FIXTURE).arg("report").output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.trim_end(), r#"{"alpha":{"a":1,"b":2},"zeta":1}"#);
}

/// Trace: FR-001-AC-5
/// `tc_013`: bad argv exits `Invalid` (3), not `Refused` (2). The two are
/// different questions and the survey found the ecosystem answering them with
/// the same number.
#[test]
fn tc_013_bad_argv_exits_invalid() {
    let output = Command::new(FIXTURE).arg("--nope").output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(i32::from(Outcome::Invalid.code()))
    );
    assert!(output.stdout.is_empty(), "a diagnostic reached stdout");
}

/// Run the fixture's `report` with one stream on a device that is always full.
#[cfg(target_os = "linux")]
fn report_with_full(stream: fn(&mut Command, std::process::Stdio)) -> std::process::Output {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let mut command = Command::new(FIXTURE);
    command
        .arg("report")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    stream(&mut command, full.into());
    command.spawn().unwrap().wait_with_output().unwrap()
}

/// Trace: FR-003-AC-5
/// `tc_014`: a result that cannot be written is a failure the binary can report,
/// not a panic, and the diagnostic still reaches stderr.
#[cfg(target_os = "linux")]
#[test]
fn tc_014_a_full_stdout_is_reported_and_does_not_panic() {
    let output = report_with_full(|command, full| {
        command.stdout(full);
    });
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        output.status.code(),
        Some(i32::from(Outcome::Internal.code())),
        "{stderr}"
    );
    assert_eq!(stderr, "warning: one finding was reported\n");
}

/// Trace: FR-003-AC-6
/// `tc_015`: a diagnostic that cannot be written does not panic either, and the
/// payload is complete.
#[cfg(target_os = "linux")]
#[test]
fn tc_015_a_full_stderr_is_reported_and_does_not_panic() {
    let output = report_with_full(|command, full| {
        command.stderr(full);
    });
    assert_eq!(
        output.status.code(),
        Some(i32::from(Outcome::Internal.code()))
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "{\"alpha\":{\"a\":1,\"b\":2},\"zeta\":1}\n"
    );
}
