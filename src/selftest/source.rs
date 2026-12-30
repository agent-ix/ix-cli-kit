// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! For a tool's build script: read the list of shipped tests against the test
//! sources and embed it, with the texts that the kit prints (FR-024).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;

use crate::evidence_kit::criterion_statements;

/// Where a tool keeps what it ships.
#[derive(Debug, Clone, Copy)]
pub struct Layout<'a> {
    /// The list of shipped tests, one `<target> <test>` for each line.
    pub list: &'a Path,
    /// The directory of the test targets, `<target>.rs`.
    pub tests: &'a Path,
    /// The specification, with its requirement tables.
    pub spec: &'a Path,
    /// The directory of the validation documents, below `spec`.
    pub validation: &'a str,
    /// The directory of the known-defect documents, below `spec`. It can be
    /// missing.
    pub anomalies: &'a str,
}

/// One shipped test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedTest {
    /// Its test target.
    pub target: String,
    /// Its function name.
    pub id: String,
    /// The acceptance criteria that it traces.
    pub criteria: Vec<String>,
}

/// Write `selftest.rs` in `out`, with the constants `SELFTEST_CASES`,
/// `SELFTEST_STATEMENTS`, `SELFTEST_VALIDATION` and `SELFTEST_ANOMALIES`, and
/// state what the build depends on.
///
/// # Errors
///
/// What [`listed_tests`] refuses, a criterion without a statement, or a file
/// that cannot be read or written.
#[implements("FR-024-AC-2")]
pub fn embed(layout: &Layout, out: &Path) -> Result<(), String> {
    let read = |path: &Path| {
        println!("cargo:rerun-if-changed={}", path.display());
        std::fs::read_to_string(path).map_err(|error| format!("read {}: {error}", path.display()))
    };
    let tests = listed_tests(&read(layout.list)?, |target| {
        read(&layout.tests.join(format!("{target}.rs")))
    })?;
    let mut text =
        String::from("const SELFTEST_CASES: &[ix_cli_kit::evidence_kit::ShippedTest] = &[\n");
    for test in &tests {
        let _ = writeln!(
            text,
            "    ix_cli_kit::evidence_kit::ShippedTest {{ target: {:?}, id: {:?}, criteria: &{:?} }},",
            test.target, test.id, test.criteria
        );
    }
    text.push_str("];\n");
    for directory in ["functional", "non-functional", "nonfunctional"] {
        let directory = layout.spec.join(directory);
        if directory.exists() {
            println!("cargo:rerun-if-changed={}", directory.display());
        }
    }
    let criteria = tests.into_iter().flat_map(|test| test.criteria).collect();
    let statements =
        criterion_statements(layout.spec, &criteria).map_err(|error| error.to_string())?;
    table(&mut text, "SELFTEST_STATEMENTS", statements);
    for (name, directory) in [
        ("SELFTEST_VALIDATION", layout.validation),
        ("SELFTEST_ANOMALIES", layout.anomalies),
    ] {
        table(&mut text, name, documents(layout.spec, directory, &read)?);
    }
    let out = out.join("selftest.rs");
    std::fs::write(&out, text).map_err(|error| format!("write {}: {error}", out.display()))
}

fn table(out: &mut String, name: &str, rows: impl IntoIterator<Item = (String, String)>) {
    let _ = writeln!(out, "const {name}: &[(&str, &str)] = &[");
    for (key, text) in rows {
        let _ = writeln!(out, "    ({key:?}, {text:?}),");
    }
    out.push_str("];\n");
}

/// The Markdown files of one directory, by their path below the repository.
fn documents(
    spec: &Path,
    directory: &str,
    read: &impl Fn(&Path) -> Result<String, String>,
) -> Result<Vec<(String, String)>, String> {
    let full = spec.join(directory);
    println!("cargo:rerun-if-changed={}", full.display());
    if !full.exists() {
        return Ok(Vec::new());
    }
    let entries =
        std::fs::read_dir(&full).map_err(|error| format!("read {}: {error}", full.display()))?;
    let mut paths = entries
        .map(|entry| {
            entry
                .map(|entry| entry.path())
                .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<PathBuf>, _>>()?;
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "md"));
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            Ok((format!("spec/{directory}/{name}"), read(path)?))
        })
        .collect()
}

/// Read `<target> <test>` lines against the source of each target.
///
/// # Errors
///
/// A line of another form, a test that is missing, that traces no acceptance
/// criterion or something else, that is ignored, that is listed twice, and an
/// empty list.
#[implements("FR-024-AC-1")]
pub fn listed_tests(
    list: &str,
    source: impl Fn(&str) -> Result<String, String>,
) -> Result<Vec<ListedTest>, String> {
    let mut names = BTreeSet::new();
    let mut tests = Vec::new();
    for line in list.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (target, id) = line
            .split_once(' ')
            .ok_or_else(|| format!("self-test line {line:?} is not `<target> <test>`"))?;
        let untraced = || format!("no traced test {id} in {target}");
        let attributes = test_attributes(&source(target)?, id).ok_or_else(untraced)?;
        if attributes.contains("#[ignore") {
            return Err(format!("self-test {id} in {target} is ignored"));
        }
        let criteria = traced_criteria(&attributes);
        if criteria.is_empty() {
            return Err(untraced());
        }
        if let Some(other) = criteria.iter().find(|id| !id.contains("-AC-")) {
            return Err(format!(
                "self-test {id} traces {other}, which is no acceptance criterion"
            ));
        }
        if !names.insert(id.to_owned()) {
            return Err(format!("self-test {id} is listed twice"));
        }
        tests.push(ListedTest {
            target: target.to_owned(),
            id: id.to_owned(),
            criteria,
        });
    }
    if tests.is_empty() {
        return Err("the self-test list names no test".to_owned());
    }
    Ok(tests)
}

/// The attributes above the `#[test]` function `name` at the top level of
/// `source`, without comments.
fn test_attributes(source: &str, name: &str) -> Option<String> {
    let lines = source.lines().collect::<Vec<_>>();
    let signature = format!("fn {name}(");
    let at = lines.iter().position(|line| line.starts_with(&signature))?;
    let before = lines.get(..at)?;
    let ends_an_item = |line: &&str| {
        let line = line.trim();
        !line.starts_with("//") && (line.is_empty() || line.ends_with(['}', ';']))
    };
    let start = before
        .iter()
        .rposition(ends_an_item)
        .map_or(0, |end| end + 1);
    let attributes = (before.get(start..)?.iter())
        .filter(|line| !line.trim_start().starts_with("//"))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    attributes.contains("#[test]").then_some(attributes)
}

/// The ids that the `#[trace(...)]` attributes name.
fn traced_criteria(attributes: &str) -> Vec<String> {
    (attributes.split("#[trace(").skip(1))
        .filter_map(|rest| rest.split_once(")]"))
        .flat_map(|(ids, _)| ids.split(','))
        .map(|id| id.trim().trim_matches('"').to_owned())
        .filter(|id| !id.is_empty())
        .collect()
}
