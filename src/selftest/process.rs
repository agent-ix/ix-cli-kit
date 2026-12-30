// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Runs one runner apart from the user's settings and files.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use ix_trace_rs::implements;

/// How long output is still read after the runner and its group are gone.
const DRAIN_GRACE: Duration = Duration::from_secs(2);

pub(super) struct Output {
    /// `None` when the runner was stopped at its time limit.
    pub(super) status: Option<ExitStatus>,
    pub(super) stdout: Vec<u8>,
    pub(super) stderr: Vec<u8>,
}

/// A new directory that only this user can open, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "selftest-{}-{}-{nanos}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A directory left behind does not change what the test showed.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Run `command` in an empty directory with an empty `HOME` and only the
/// environment named here, in a process group of its own. The group is stopped
/// when the command ends or outlives `timeout`.
#[implements("FR-023-AC-6")]
pub(super) fn isolated(
    mut command: Command,
    environment: &[(&str, &OsStr)],
    timeout: Duration,
) -> std::io::Result<Output> {
    let (work, home) = (Scratch::new()?, Scratch::new()?);
    let above = work.0.parent().unwrap_or_else(|| Path::new("/"));
    command
        .current_dir(&work.0)
        .env_clear()
        .env("GIT_CEILING_DIRECTORIES", above)
        .env("HOME", &home.0)
        .env("PATH", "/usr/bin:/bin")
        .env("TMPDIR", &work.0)
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().map(drain);
    let stderr = child.stderr.take().map(drain);

    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if started.elapsed() >= timeout {
            break None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    // What the runner left in its group would hold its output open.
    let stopped = Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stderr(Stdio::null())
        .status();
    if status.is_none() {
        if !stopped.is_ok_and(|kill| kill.success()) {
            child.kill()?;
        }
        child.wait()?;
    }
    let deadline = Instant::now() + DRAIN_GRACE;
    let collected =
        |pipe: Option<Drain>| pipe.map_or(Ok(Vec::new()), |pipe| pipe.collect(deadline));
    Ok(Output {
        status,
        stdout: collected(stdout)?,
        stderr: collected(stderr)?,
    })
}

/// A pipe that is read on a thread of its own.
struct Drain {
    bytes: Arc<Mutex<Vec<u8>>>,
    done: mpsc::Receiver<std::io::Result<()>>,
}

fn drain(mut pipe: impl Read + Send + 'static) -> Drain {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let (sender, done) = mpsc::channel();
    let sink = Arc::clone(&bytes);
    std::thread::spawn(move || {
        let mut chunk = [0_u8; 8192];
        let result = loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break Ok(()),
                Ok(read) => match (sink.lock(), chunk.get(..read)) {
                    (Ok(mut sink), Some(read)) => sink.extend_from_slice(read),
                    _ => break Err(std::io::Error::other("the output buffer is unusable")),
                },
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => break Err(error),
            }
        };
        // The receiver is gone once nobody waits any more.
        let _ = sender.send(result);
    });
    Drain { bytes, done }
}

impl Drain {
    /// What came until `deadline`. A process that left the group can hold the
    /// pipe open without end.
    fn collect(self, deadline: Instant) -> std::io::Result<Vec<u8>> {
        let wait = deadline.saturating_duration_since(Instant::now());
        let broken = || std::io::Error::other("the output reader stopped");
        match self.done.recv_timeout(wait) {
            Ok(result) => result?,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(broken()),
        }
        let mut bytes = self.bytes.lock().map_err(|_| broken())?;
        Ok(std::mem::take(&mut *bytes))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    fn shell(script: &str, timeout: Duration) -> std::io::Result<Output> {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        isolated(command, &[("GIVEN", OsStr::new("yes"))], timeout)
    }

    #[trace("FR-023-AC-6")]
    #[test]
    fn a_runner_sees_an_empty_home_and_only_the_named_environment() -> std::io::Result<()> {
        let script = "ls -A . \"$HOME\"; echo \"$GIVEN ${CARGO_MANIFEST_DIR:-unset} $PATH\"";
        let output = shell(script, Duration::from_secs(20))?;
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(text.ends_with("yes unset /usr/bin:/bin\n"), "{text}");
        let names = |line: &&str| !line.is_empty() && !line.ends_with(':');
        assert_eq!(text.lines().filter(names).count(), 1, "no file: {text}");
        Ok(())
    }

    #[trace("FR-023-AC-6")]
    #[test]
    fn a_runner_over_its_time_is_stopped_with_what_it_started() -> std::io::Result<()> {
        let started = Instant::now();
        let output = shell("sleep 30 & echo \"$!\"; wait", Duration::from_millis(400))?;
        assert!(started.elapsed() < Duration::from_secs(15));
        assert!(output.status.is_none());
        let child = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        assert_ne!(child, "");
        let state = format!("/proc/{child}/stat");
        let is_gone = || std::fs::read_to_string(&state).map_or(true, |stat| stat.contains(") Z "));
        while !is_gone() {
            assert!(started.elapsed() < Duration::from_secs(20), "it still runs");
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    #[trace("FR-023-AC-6")]
    #[test]
    fn output_held_open_by_a_process_that_left_does_not_hold_the_run() -> std::io::Result<()> {
        let started = Instant::now();
        let output = shell("setsid sleep 12 & echo said", Duration::from_secs(5))?;
        assert!(started.elapsed() < Duration::from_secs(9));
        assert_eq!(output.stdout, b"said\n");
        Ok(())
    }
}
