// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! TC-061: the seeded-fault check, with `/bin/echo` as the program.
#![cfg(unix)]
#![allow(
    clippy::expect_used,
    reason = "in a test, a panic is the failure report"
)]

use std::path::Path;
use std::process::Command;

use ix_cli_kit::evidence_kit::{SeededFault, require_noticed};
use ix_trace_rs::trace;

const VARIABLE: &str = "TC_061_PROGRAM";
const PROBE: &str = "the_program_repeats_its_argument";
const REASON: &str = "the program did not repeat the word";

/// The test the faults are seeded against.
#[test]
fn the_program_repeats_its_argument() {
    let program = std::env::var_os(VARIABLE).unwrap_or_else(|| "/bin/echo".into());
    let output = Command::new(program)
        .arg("word")
        .output()
        .expect("the program starts");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "word\n",
        "{REASON}"
    );
}

fn fault<'a>(program: &'a str, because: &'a str, script: &'a str) -> SeededFault<'a> {
    SeededFault {
        program: Path::new(program),
        program_variable: VARIABLE,
        test: PROBE,
        because,
        script,
    }
}

#[trace("FR-021-AC-1")]
#[test]
fn tc_061_a_noticed_fault_is_accepted() {
    require_noticed(&fault("/bin/echo", REASON, "\"$REAL\" altered"))
        .expect("the fault is noticed");
}

#[trace("FR-021-AC-2")]
#[test]
fn tc_061_an_unnoticed_fault_is_refused() {
    let cases = [
        (
            fault("/bin/echo", REASON, "exec \"$REAL\" \"$@\""),
            "did not fail on the faulted program",
        ),
        (
            fault("/bin/echo", "another reason", "exit 0"),
            "failed without stating",
        ),
        (
            fault("/bin/false", REASON, "exit 0"),
            "does not pass on the real program",
        ),
    ];
    for (seeded, expected) in cases {
        let error = require_noticed(&seeded).expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}
