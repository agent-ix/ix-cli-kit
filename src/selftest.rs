// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Runs the self-tests that a tool ships against its installed program and
//! writes the run record and the tool evidence kit (FR-023).
//!
//! The tests are a configured part of the tool's own test suite. A release
//! ships one runner, a test executable, for each test target. The runner finds
//! the program through [`Tool::program_variable`]. Nothing here uses the
//! network, reads arguments or decides an exit status: the tool does.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ix_trace_rs::implements;

use crate::Outcome;
use crate::evidence_kit::{
    self, AnomalySet, CaseResult, DocumentSource, KitError, RunRecord, ShippedTest, Status, Tool,
    ValidationInputs,
};

mod process;
pub mod source;

/// How long one runner may take.
const CASE_TIMEOUT: Duration = Duration::from_secs(60);

/// What a tool ships for its self-test. [`source::embed`] writes the lists.
#[derive(Debug, Clone, Copy)]
pub struct SelfTest<'a> {
    /// What the kit states about the tool.
    pub tool: Tool<'a>,
    /// The tool's released version, which its runners must match.
    pub version: &'a str,
    /// The target triple the program and its runners were built for.
    pub target: &'a str,
    /// Where a user gets the runner archive of this version and target.
    pub runner_url: &'a str,
    /// The shipped tests, in the order in which they run.
    pub cases: &'a [ShippedTest<'a>],
    /// The claimed functions, as [`evidence_kit::parse_functions`] reads them.
    pub functions: &'a str,
    /// The statement of each criterion that a shipped test traces.
    pub statements: &'a [(&'a str, &'a str)],
    /// The path and the text of each validation document.
    pub validation: &'a [(&'a str, &'a str)],
    /// The path and the text of each known-defect document.
    pub anomalies: &'a [(&'a str, &'a str)],
}

/// What a user asked for.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// The directory that relative paths start from.
    pub directory: PathBuf,
    /// Where the runners are kept, as [`SelfTest::cache`] gives it.
    pub cache: PathBuf,
    /// The ids of the tests to run. Empty for every shipped test.
    pub cases: Vec<String>,
    /// The file for the run record.
    pub out: PathBuf,
    /// The new file for the tool evidence kit.
    pub kit: Option<PathBuf>,
}

/// Why no run was made, or why one could not be kept.
#[derive(Debug, thiserror::Error)]
pub enum SelfTestError {
    /// The request does not fit this tool. No test was started.
    #[error("{0}")]
    Request(String),
    /// This system has no runners. No test was started.
    #[error("self-test runners are built for Linux only, not {0}")]
    Platform(String),
    /// The runners of this version are not installed. No test was started.
    #[error(
        "no self-test runner is installed for {program} {version} on {target}; no test was \
         started and no network request was made. Get {url} and extract it into {}",
        directory.display()
    )]
    NoRunner {
        /// The command of the tool.
        program: String,
        /// Its version.
        version: String,
        /// Its target.
        target: String,
        /// Where the archive is.
        url: String,
        /// Where the runners belong.
        directory: PathBuf,
    },
    /// The kit cannot be made. The run record is written.
    #[error("the run record is written and the tool evidence kit is not: {0}")]
    Kit(#[from] KitError),
    /// A file or a process failed.
    #[error("{what}: {source}")]
    Io {
        /// What was tried.
        what: String,
        /// The cause.
        source: std::io::Error,
    },
}

impl SelfTestError {
    fn io(what: impl Into<String>) -> impl FnOnce(std::io::Error) -> Self {
        let what = what.into();
        |source| Self::Io { what, source }
    }

    /// The outcome that a tool reports for it.
    #[must_use]
    pub fn outcome(&self) -> Outcome {
        match self {
            Self::Request(_) | Self::NoRunner { .. } => Outcome::Invalid,
            Self::Platform(_) => Outcome::Refused,
            Self::Kit(_) | Self::Io { .. } => Outcome::Internal,
        }
    }
}

/// The outcome of a run: [`Outcome::Partial`] when a test did not pass.
#[implements("FR-023-AC-4")]
#[must_use]
pub fn outcome(record: &RunRecord) -> Outcome {
    if (record.results.iter()).all(|result| result.status == Status::Pass) {
        Outcome::Ok
    } else {
        Outcome::Partial
    }
}

impl<'a> SelfTest<'a> {
    /// The names of the shipped tests, one for each line.
    #[implements("FR-023-AC-1")]
    #[must_use]
    pub fn list(&self) -> String {
        let mut names = String::new();
        for case in self.cases {
            names.push_str(case.id);
            names.push('\n');
        }
        names
    }

    /// Run the requested tests against `program`, then write the record and,
    /// when it is asked for, the kit.
    ///
    /// # Errors
    ///
    /// A request, a platform or an installation that no test can start with, a
    /// file that cannot be written, or a kit that cannot be rendered. A test
    /// that fails is a result and no error.
    #[implements("FR-023-AC-2", "FR-023-AC-3", "FR-023-AC-5")]
    pub fn run(&self, program: &Path, request: &Request) -> Result<RunRecord, SelfTestError> {
        let selected = self.selected(&request.cases)?;
        if std::env::consts::OS != "linux" {
            return Err(SelfTestError::Platform(std::env::consts::OS.to_owned()));
        }
        let out = request.directory.join(&request.out);
        let kit = request.kit.as_ref().map(|kit| request.directory.join(kit));
        if let Some(kit) = &kit {
            // A link that leads nowhere is also something that is there.
            if *kit == out || std::fs::symlink_metadata(kit).is_ok() {
                return Err(SelfTestError::Request(format!(
                    "the kit {} exists or names the run record; name a new file",
                    kit.display()
                )));
            }
        }
        let runners = self.runners(&request.directory.join(&request.cache));
        self.require_runners(&selected, &runners)?;
        let version = stated_version(program)?;

        let results = (selected.iter())
            .map(|case| run_case(case, &runners, program, self.tool.program_variable))
            .collect();
        let documents = |documents: &[(&str, &str)]| {
            (documents.iter())
                .map(|(path, raw)| DocumentSource {
                    path: format!("{}/{path}", self.tool.program),
                    raw: (*raw).to_owned(),
                })
                .collect()
        };
        let record = RunRecord {
            schema_version: 1,
            tool: self.tool.program.to_owned(),
            os: std::env::consts::OS.to_owned(),
            architecture: std::env::consts::ARCH.to_owned(),
            suite: "SELFTEST".to_owned(),
            timestamp: timestamp(SystemTime::now()),
            results,
            expected_tests: self.cases.iter().map(|case| case.id.to_owned()).collect(),
            // The record can be published, so it names no local directory.
            retained_location: out
                .file_name()
                .map_or_default(|name| name.to_string_lossy().into_owned()),
            validation_inputs: ValidationInputs {
                provided: true,
                documents: documents(self.validation),
            },
            anomaly_set: AnomalySet {
                provided: true,
                producer_version: version.clone(),
                documents: documents(self.anomalies),
            },
            tool_version: version,
        };
        write_record(&out, &record)?;
        if let Some(kit) = kit {
            let text = self.kit(&record)?;
            create(&kit)
                .and_then(|mut file| file.write_all(text.as_bytes()))
                .map_err(SelfTestError::io(format!(
                    "the run record is written and the tool evidence kit {} is not",
                    kit.display()
                )))?;
        }
        Ok(record)
    }

    /// The tool evidence kit of one run.
    ///
    /// # Errors
    ///
    /// As [`evidence_kit::render`].
    #[implements("FR-023-AC-5")]
    pub fn kit(&self, record: &RunRecord) -> Result<String, KitError> {
        let statements = (self.statements.iter())
            .map(|(id, statement)| ((*id).to_owned(), (*statement).to_owned()))
            .collect::<BTreeMap<_, _>>();
        let functions = evidence_kit::parse_functions(self.functions)?;
        evidence_kit::render(&self.tool, record, &functions, self.cases, &statements)
    }

    #[implements("FR-023-AC-2")]
    fn selected(&self, wanted: &[String]) -> Result<Vec<&'a ShippedTest<'a>>, SelfTestError> {
        let shipped = |id: &&String| self.cases.iter().any(|case| case.id == id.as_str());
        if let Some(id) = wanted.iter().find(|id| !shipped(id)) {
            return Err(SelfTestError::Request(format!("unknown self-test {id}")));
        }
        Ok((self.cases.iter())
            .filter(|case| wanted.is_empty() || wanted.iter().any(|id| id == case.id))
            .collect())
    }

    /// Where runners are kept, by the environment that `variable` reads: the
    /// tool's own `_CACHE_DIR` variable, `XDG_CACHE_HOME`, or `.cache` in `HOME`.
    ///
    /// # Errors
    ///
    /// None of them is set.
    #[implements("FR-023-AC-3")]
    pub fn cache(
        &self,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Result<PathBuf, SelfTestError> {
        let set = |name: &str| variable(name).filter(|value| !value.is_empty());
        let own = self.tool.program_variable;
        let own = format!("{}_CACHE_DIR", own.strip_suffix("_BINARY").unwrap_or(own));
        set(&own)
            .or_else(|| set("XDG_CACHE_HOME"))
            .map(PathBuf::from)
            .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".cache")))
            .ok_or_else(|| {
                SelfTestError::Request(format!("set HOME or {own}, where the runners are"))
            })
    }

    /// Where the runners of this version and target are installed.
    fn runners(&self, cache: &Path) -> PathBuf {
        cache
            .join(self.tool.program)
            .join("selftest")
            .join(format!("v{}", self.version))
            .join(self.target)
    }

    /// Require, before a test starts, that each runner is there and holds its
    /// tests.
    #[implements("FR-023-AC-3")]
    fn require_runners(
        &self,
        selected: &[&ShippedTest],
        directory: &Path,
    ) -> Result<(), SelfTestError> {
        let mut held = BTreeMap::<&str, BTreeSet<String>>::new();
        for case in selected {
            let runner = directory.join(case.target);
            if !runner.is_file() {
                return Err(SelfTestError::NoRunner {
                    program: self.tool.program.to_owned(),
                    version: self.version.to_owned(),
                    target: self.target.to_owned(),
                    url: self.runner_url.to_owned(),
                    directory: directory.to_owned(),
                });
            }
            if !held.contains_key(case.target) {
                held.insert(case.target, held_tests(&runner)?);
            }
            if !held
                .get(case.target)
                .is_some_and(|ids| ids.contains(case.id))
            {
                return Err(SelfTestError::Request(format!(
                    "the self-test runner {} does not hold the test {}",
                    runner.display(),
                    case.id
                )));
            }
        }
        Ok(())
    }
}

#[implements("FR-023-AC-4")]
fn write_record(out: &Path, record: &RunRecord) -> Result<(), SelfTestError> {
    let what = || SelfTestError::io(format!("write the run record {}", out.display()));
    let mut bytes = serde_json::to_vec_pretty(record).map_err(|error| what()(error.into()))?;
    bytes.push(b'\n');
    make_parent(out)
        .and_then(|()| std::fs::write(out, bytes))
        .map_err(what())
}

fn make_parent(path: &Path) -> std::io::Result<()> {
    path.parent().map_or(Ok(()), std::fs::create_dir_all)
}

fn create(path: &Path) -> std::io::Result<std::fs::File> {
    make_parent(path)?;
    std::fs::File::create_new(path)
}

fn held_tests(runner: &Path) -> Result<BTreeSet<String>, SelfTestError> {
    let what = || SelfTestError::io(format!("list the tests of {}", runner.display()));
    let mut command = Command::new(runner);
    command.args(["--list", "--format", "terse"]);
    let output = process::isolated(command, &[], CASE_TIMEOUT).map_err(what())?;
    if !output.status.is_some_and(|status| status.success()) {
        return Err(what()(std::io::Error::other("it gave no list")));
    }
    Ok((String::from_utf8_lossy(&output.stdout).lines())
        .filter_map(|line| line.strip_suffix(": test"))
        .map(str::to_owned)
        .collect())
}

/// The version that the program itself states, without its own name.
#[implements("FR-023-AC-4")]
fn stated_version(program: &Path) -> Result<String, SelfTestError> {
    let what = || SelfTestError::io(format!("ask {} for its version", program.display()));
    let output = Command::new(program)
        .arg("--version")
        .output()
        .map_err(what())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().next().unwrap_or_default().trim();
    if !output.status.success() || line.is_empty() {
        return Err(what()(std::io::Error::other("it stated none")));
    }
    let named = line.split_once(' ').filter(|(_, version)| {
        version
            .trim_start_matches('v')
            .starts_with(|c: char| c.is_ascii_digit())
    });
    Ok(named.map_or(line, |(_, version)| version).to_owned())
}

/// Run one test. Only a runner that says so has passed or failed it.
#[implements("FR-023-AC-4", "FR-023-AC-6")]
fn run_case(case: &ShippedTest, runners: &Path, program: &Path, variable: &str) -> CaseResult {
    let mut command = Command::new(runners.join(case.target));
    command.args(["--exact", case.id, "--test-threads=1"]);
    let environment = [(variable, program.as_os_str())];
    let (status, detail, stderr) = match process::isolated(command, &environment, CASE_TIMEOUT) {
        Err(error) => (Status::Error, error.to_string(), String::new()),
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let (status, detail) = match output.status {
                None => (
                    Status::Error,
                    format!("no result after {} seconds", CASE_TIMEOUT.as_secs()),
                ),
                Some(status)
                    if status.success() && stdout.contains("test result: ok. 1 passed;") =>
                {
                    (Status::Pass, String::new())
                }
                Some(status) if !status.success() && stdout.contains(" 1 failed;") => {
                    (Status::Fail, stdout)
                }
                Some(status) => (
                    Status::Error,
                    format!("the runner gave no result of the test ({status}): {stdout}"),
                ),
            };
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            (status, detail, stderr)
        }
    };
    CaseResult {
        id: case.id.to_owned(),
        status,
        criteria: case.criteria.iter().map(|id| (*id).to_owned()).collect(),
        detail,
        stderr,
    }
}

/// `at` as an RFC 3339 time in UTC, to the second.
fn timestamp(at: SystemTime) -> String {
    let seconds = at
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Years begin on March 1 here, so that a leap day is the last of its year.
    let shifted = days + 719_468;
    let (era, day) = (shifted / 146_097, shifted % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!(
        "{:04}-{month:02}-{date:02}T{:02}:{:02}:{:02}Z",
        era * 400 + year + next,
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[trace("FR-023-AC-4")]
    #[test]
    fn the_run_time_is_the_utc_time() {
        for (seconds, expected) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_399, "2000-02-28T23:59:59Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (951_868_800, "2000-03-01T00:00:00Z"),
            (1_798_675_200, "2026-12-31T00:00:00Z"),
            (4_107_542_400, "2100-03-01T00:00:00Z"),
        ] {
            assert_eq!(
                timestamp(UNIX_EPOCH + Duration::from_secs(seconds)),
                expected
            );
        }
    }
}
