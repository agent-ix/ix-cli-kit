// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! A fault check (FR-021): a script runs the real program and alters one thing,
//! and a named test of the running test executable must notice.

use std::ffi::OsString;
use std::io::Write as _;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

use ix_trace_rs::implements;

/// One seeded fault and the test that must notice it.
#[derive(Debug, Clone, Copy)]
pub struct SeededFault<'a> {
    /// The real program.
    pub program: &'a Path,
    /// The environment variable through which the test finds the program.
    pub program_variable: &'a str,
    /// The test of this executable that must fail.
    pub test: &'a str,
    /// Text the failure report must hold, so that a broken script does not
    /// count.
    pub because: &'a str,
    /// A POSIX shell script in which `$REAL` is the real program.
    pub script: &'a str,
}

/// A directory removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "seeded-fault-{}-{}-{nanos}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory left behind does not change what the check showed.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `text` as one single-quoted shell word.
fn quoted(text: &[u8]) -> OsString {
    let mut word = vec![b'\''];
    for &byte in text {
        if byte == b'\'' {
            word.extend_from_slice(b"'\\''");
        } else {
            word.push(byte);
        }
    }
    word.push(b'\'');
    OsString::from_vec(word)
}

/// Write the faulted tool through a child shell, so that this process never
/// holds it open for writing while another test forks.
fn write_script(tool: &Path, fault: &SeededFault) -> std::io::Result<()> {
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(tool)
        .stdin(Stdio::piped())
        .spawn()?;
    let written = writer.stdin.take().map_or(Ok(()), |mut stdin| {
        stdin.write_all(b"#!/bin/sh\nREAL=")?;
        stdin.write_all(quoted(fault.program.as_os_str().as_bytes()).as_bytes())?;
        writeln!(stdin, "\n{}", fault.script)
    });
    let status = writer.wait()?;
    written?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("the shell did not write the script"))
    }
}

/// Run the named test against `program` and give whether it passed or failed,
/// with its report. A test that did not run is neither.
fn run(fault: &SeededFault, program: &Path) -> Result<(Option<bool>, String), String> {
    let executable = std::env::current_exe().map_err(|e| format!("find this executable: {e}"))?;
    let output = Command::new(executable)
        .args(["--exact", fault.test])
        .env(fault.program_variable, program)
        .output()
        .map_err(|e| format!("start {}: {e}", fault.test))?;
    let report = String::from_utf8_lossy(&output.stdout).into_owned();
    let line = |verdict: &str| report.contains(&format!("test {} ... {verdict}", fault.test));
    let passed = if output.status.success() && line("ok") {
        Some(true)
    } else if !output.status.success() && line("FAILED") {
        Some(false)
    } else {
        None
    };
    Ok((passed, report))
}

/// Require that the test passes on the real program and fails, stating the
/// reason, on the altered one.
///
/// # Errors
///
/// Why the fault was not shown to be noticed.
#[implements("FR-021-AC-1", "FR-021-AC-2")]
pub fn require_noticed(fault: &SeededFault) -> Result<(), String> {
    let test = fault.test;
    let (passed, report) = run(fault, fault.program)?;
    if passed != Some(true) {
        return Err(format!(
            "{test} does not pass on the real program: {report}"
        ));
    }
    let scratch = Scratch::new().map_err(|e| format!("make a temporary directory: {e}"))?;
    let tool = scratch.0.join("faulted");
    write_script(&tool, fault).map_err(|e| format!("write the faulted program: {e}"))?;
    let (passed, report) = run(fault, &tool)?;
    if passed != Some(false) {
        return Err(format!(
            "{test} did not fail on the faulted program: {report}"
        ));
    }
    if !report.contains(fault.because) {
        return Err(format!(
            "{test} failed without stating {:?}: {report}",
            fault.because
        ));
    }
    Ok(())
}
