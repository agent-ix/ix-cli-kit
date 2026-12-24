// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! The tool evidence kit (FR-019 to FR-021): one document for a tool release,
//! built from the run record of a self-test run and the tool's function list.
//! It reads no arguments and writes no kit file; the tool does both.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;

mod functions;
mod record;
#[cfg(unix)]
mod seeded_fault;
mod statements;

pub use functions::{Check, Coverage, Function, ShippedTest, check_functions, parse_functions};
pub use record::{AnomalySet, CaseResult, DocumentSource, RunRecord, Status, ValidationInputs};
#[cfg(unix)]
pub use seeded_fault::{SeededFault, require_noticed};
pub use statements::criterion_statements;

/// The classification places. Each class description names its free public
/// source; every entry is left to the customer's assessor.
const CLASSIFICATION: &str = include_str!("evidence_kit/classification.md");

/// The file name of the intended-use document.
const INTENDED_USE: &str = "IU-001-intended-use.md";

/// Why there is no kit, function list or statement table.
#[derive(Debug, thiserror::Error)]
pub enum KitError {
    /// The function list cannot be read.
    #[error("read the function list: {0}")]
    FunctionList(serde_json::Error),
    /// A shipped test is under no function.
    #[error("shipped test {0} is under no function")]
    Unlisted(String),
    /// A test is listed twice.
    #[error("test {0} is listed twice")]
    ListedTwice(String),
    /// A listed test is not shipped.
    #[error("listed test {0} is not shipped")]
    NotShipped(String),
    /// A function lacks an ordinary test or a fault check.
    #[error("function {0} needs an ordinary test and a fault check")]
    IncompleteFunction(String),
    /// The stated criteria differ from the test's own.
    #[error("the criteria stated for test {0} are not the ones it traces")]
    Criteria(String),
    /// A criterion with neither part stated.
    #[error("test {test} states no part of criterion {criterion}")]
    NoPart {
        /// The test.
        test: String,
        /// The criterion.
        criterion: String,
    },
    /// Text that would break a table.
    #[error("table text {0:?} holds a line break or an unescaped pipe")]
    TableText(String),
    /// The record has no intended-use document.
    #[error("the run record holds no {INTENDED_USE}")]
    NoIntendedUse,
    /// A criterion with no requirement row or no statement.
    #[error("no requirement row for criterion {0}")]
    NoStatement(String),
    /// A criterion with two requirement rows.
    #[error("criterion {0} has two requirement rows")]
    TwoRows(String),
    /// A requirement file cannot be read.
    #[error("read {}: {source}", path.display())]
    Read {
        /// The path.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
}

/// What a tool states about itself.
#[derive(Debug, Clone, Copy)]
pub struct Tool<'a> {
    /// The tool's name.
    pub name: &'a str,
    /// The command that starts it.
    pub program: &'a str,
    /// The environment variable through which its tests find it.
    pub program_variable: &'a str,
    /// Where the tool's self-test guide for this release is.
    pub guide_url: &'a str,
    /// What the tool says about its known-defect records.
    pub defect_note: &'a str,
    /// The tool's own limits, such as its platforms.
    pub limits: &'a [&'a str],
}

/// The result of each case by test id.
type Statuses<'a> = BTreeMap<&'a str, Status>;

/// `fail` when a test failed or errored, else `pass` when there is a test and
/// every test passed, else `not run`.
#[implements("FR-020-AC-2")]
fn verdict(function: &Function, statuses: &Statuses) -> &'static str {
    let mut complete = !function.tests.is_empty();
    for test in &function.tests {
        match statuses.get(test.name.as_str()) {
            Some(Status::Pass) => {}
            Some(Status::Fail | Status::Error) => return "fail",
            Some(Status::NotExecuted) | None => complete = false,
        }
    }
    if complete { "pass" } else { "not run" }
}

fn result(statuses: &Statuses, test: &str) -> &'static str {
    match statuses.get(test) {
        Some(Status::Pass) => "pass",
        Some(Status::Fail) => "fail",
        Some(Status::Error) => "error",
        Some(Status::NotExecuted) | None => "not run",
    }
}

/// Text from the record, kept inside one table cell.
fn cell(text: &str) -> String {
    text.replace(['\n', '\r'], " ").replace('|', "\\|")
}

/// An embedded document without its front matter, with each link reduced to
/// its text and each heading moved two levels down.
fn embedded_body(document: &str) -> String {
    let body = document
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or(document, |(_, body)| body);
    let mut plain = String::new();
    let mut rest = body.trim();
    while let Some((before, after)) = rest.split_once('[') {
        let link = after
            .split_once("](")
            .and_then(|(label, tail)| tail.split_once(')').map(|(_, tail)| (label, tail)));
        plain.push_str(before);
        if let Some((label, tail)) = link {
            plain.push_str(label);
            rest = tail;
        } else {
            plain.push('[');
            rest = after;
        }
    }
    plain.push_str(rest);
    plain
        .lines()
        .map(|line| {
            if line.starts_with('#') {
                format!("##{line}\n")
            } else {
                format!("{line}\n")
            }
        })
        .collect()
}

/// One claimed function. A result stands only beside what a test checks.
#[implements("FR-020-AC-3", "FR-020-AC-4", "FR-020-AC-8")]
fn function_section(
    out: &mut String,
    function: &Function,
    statuses: &Statuses,
    statements: &BTreeMap<String, String>,
) -> Result<(), KitError> {
    let _ = write!(
        out,
        "\n### {}\n\n- Intended use: {}\n- What a wrong result could cause: {}\n\
         - How it would be noticed: {}\n\n\
         | Test | What it checks | Result |\n| --- | --- | --- |\n",
        function.name, function.intended_use, function.wrong_result, function.noticed,
    );
    for test in function.tests.iter().filter(|test| test.fault.is_none()) {
        let shown = result(statuses, &test.name);
        let _ = writeln!(out, "| `{}` | {} | {shown} |", test.name, test.checks);
    }
    out.push_str(
        "\n| Fault check | What is altered | What it checks | Fault |\n\
         | --- | --- | --- | --- |\n",
    );
    for test in &function.tests {
        let Some(fault) = &test.fault else { continue };
        let outcome = match statuses.get(test.name.as_str()) {
            Some(Status::Pass) => "noticed",
            Some(Status::Fail) => "not noticed",
            Some(Status::Error | Status::NotExecuted) | None => "not run",
        };
        let _ = writeln!(
            out,
            "| `{}` | {fault} | {} | {outcome} |",
            test.name, test.checks
        );
    }
    out.push_str(
        "\n| Criterion | Requirement statement | Part checked | Result of that part | \
         Part not checked | Test |\n| --- | --- | --- | --- | --- | --- |\n",
    );
    for test in &function.tests {
        for criterion in &test.criteria {
            let statement = statements
                .get(&criterion.id)
                .ok_or_else(|| KitError::NoStatement(criterion.id.clone()))?;
            if functions::breaks_a_table(statement) {
                return Err(KitError::TableText(statement.clone()));
            }
            let (checked, shown) = if criterion.checked.is_empty() {
                ("none", "not checked")
            } else {
                (criterion.checked.as_str(), result(statuses, &test.name))
            };
            let unchecked = if criterion.not_checked.is_empty() {
                "none"
            } else {
                &criterion.not_checked
            };
            let _ = writeln!(
                out,
                "| {} | {statement} | {checked} | {shown} | {unchecked} | `{}` |",
                criterion.id, test.name
            );
        }
    }
    Ok(())
}

#[implements("FR-020-AC-5")]
fn known_defects(out: &mut String, tool: &Tool, record: &RunRecord) {
    let _ = write!(
        out,
        "\n## Known defects\n\n{}\n\n\
         The records below are only those the program embeds, and an empty set does not \
         mean that none are known. Open defects may affect the functions above: ask the \
         supplier for the defects open at version {}.\n\n",
        tool.defect_note, record.tool_version
    );
    let mut defects = record
        .anomaly_set
        .documents
        .iter()
        .filter(|document| {
            Path::new(&document.path)
                .file_name()
                .is_none_or(|name| name != "index.md")
        })
        .peekable();
    if defects.peek().is_none() {
        out.push_str("This program embeds no known-defect record.\n");
    }
    for defect in defects {
        let _ = write!(
            out,
            "### {}\n\n~~~markdown\n{}\n~~~\n\n",
            defect.path,
            defect.raw.trim_end()
        );
    }
}

#[implements("FR-020-AC-5")]
fn repeat_instructions(
    out: &mut String,
    tool: &Tool,
    version: &str,
    functions: &[Function],
    shipped: &[ShippedTest],
) {
    let Tool {
        name,
        program,
        program_variable,
        guide_url,
        ..
    } = tool;
    let _ = write!(
        out,
        "\n## Repeat the tests\n\n\
         1. Install {name} {version} and its self-test runner as {guide_url} describes.\n\
         2. In an empty directory run `{program} selftest --run --out selftest.json --kit kit.md`. \
         It exits non-zero when a test fails or errors.\n\
         3. Check that the tests fail against a faulted tool. Set `runners` to the directory the \
         runner was extracted to. Every test below must be reported as `FAILED`. Then change \
         `exit 1` to `exit 0`, run the commands again and expect the same.\n\n\
         ```sh\n\
         printf '#!/bin/sh\\nexit 1\\n' > faulted && chmod +x faulted\n"
    );
    let mut targets = BTreeMap::<&str, Vec<&str>>::new();
    for check in functions.iter().flat_map(|function| &function.tests) {
        if let Some(test) = shipped.iter().find(|test| test.id == check.name) {
            targets.entry(test.target).or_default().push(test.id);
        }
    }
    for (target, names) in targets {
        let _ = writeln!(
            out,
            "HOME=\"$(mktemp -d)\" {program_variable}=\"$PWD/faulted\" \"$runners/{target}\" --exact {}",
            names.join(" ")
        );
    }
    out.push_str("```\n");
}

fn limits(out: &mut String, tool: &Tool) {
    let name = tool.name;
    let _ = write!(
        out,
        "\n## Limits\n\n\
         - Nothing here is a certification or a qualification of {name}, and no authority or \
         assessor has accepted this document.\n\
         - Only the functions and criteria listed above are checked. The other commands, \
         options and requirements of {name} are not.\n\
         - A pass shows that the listed tests passed on this machine with their own inputs. It \
         does not show that {name} is correct on your inputs.\n\
         - No person independent of the tests' authors has verified this kit.\n\
         - Each fault check covers one named fault. It does not show that every wrong answer \
         is detected.\n\
         - No structural coverage of {name} by these tests is reported.\n"
    );
    for limit in tool.limits {
        let _ = writeln!(out, "- {limit}");
    }
}

/// Render the kit for one run record.
///
/// # Errors
///
/// A function list that fails [`check_functions`], a record without the
/// intended-use document, or a traced criterion without a statement. There is
/// then no kit.
#[implements("FR-020-AC-3", "FR-020-AC-5", "FR-020-AC-6")]
pub fn render(
    tool: &Tool,
    record: &RunRecord,
    functions: &[Function],
    shipped: &[ShippedTest],
    statements: &BTreeMap<String, String>,
) -> Result<String, KitError> {
    check_functions(functions, shipped)?;
    let intended_use = record
        .validation_inputs
        .documents
        .iter()
        .find(|document| {
            Path::new(&document.path)
                .file_name()
                .is_some_and(|name| name == INTENDED_USE)
        })
        .ok_or(KitError::NoIntendedUse)?;
    let statuses = record
        .results
        .iter()
        .map(|result| (result.id.as_str(), result.status))
        .collect::<Statuses>();
    let mut out = String::new();
    let _ = write!(
        out,
        "# {} {} tool evidence kit\n\n\
         This document reports what the checks shipped with this release showed on one machine. \
         It is an input to the customer's own assessment of the tool.\n\n\
         | Fact | Value |\n| --- | --- |\n\
         | Tool | {} |\n| Version | {} |\n| Operating system | {} |\n\
         | Architecture | {} |\n| Run time | {} |\n| Run record | {} |\n\n\
         ## Result by function\n\n\
         `pass` means that the tests listed for the function passed. It says nothing about \
         the parts of a criterion that the function's tables mark as not checked.\n\n\
         | Function | Result |\n| --- | --- |\n",
        tool.name,
        record.tool_version,
        cell(&record.tool),
        cell(&record.tool_version),
        cell(&record.os),
        cell(&record.architecture),
        cell(&record.timestamp),
        cell(&record.retained_location),
    );
    for function in functions {
        let shown = verdict(function, &statuses);
        let _ = writeln!(out, "| {} | {shown} |", function.name);
    }
    out.push_str("\n## Intended use\n\n");
    out.push_str(&embedded_body(&intended_use.raw));
    out.push_str("\n## Claimed functions\n");
    for function in functions {
        function_section(&mut out, function, &statuses, statements)?;
    }
    known_defects(&mut out, tool, record);
    repeat_instructions(&mut out, tool, &record.tool_version, functions, shipped);
    out.push('\n');
    out.push_str(&CLASSIFICATION.replace("{tool}", tool.name));
    limits(&mut out, tool);
    Ok(out)
}

/// The number that `word` gives a clause, table or annex, if it is one: digits
/// first, or a single capital letter.
fn is_part_number(word: &str) -> bool {
    let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    let first = word
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("");
    first.starts_with(|c: char| c.is_ascii_digit())
        || (first.len() == 1 && first.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// What a kit must not say: the words `certified` and `qualified`, and the
/// number of a clause, table or annex.
#[implements("FR-020-AC-7")]
#[must_use]
pub fn wording_findings(kit: &str) -> Vec<String> {
    let words = kit.split_whitespace().collect::<Vec<_>>();
    let mut findings = Vec::new();
    for (index, word) in words.iter().enumerate() {
        let lower = word.to_lowercase();
        if lower.contains("certified") || lower.contains("qualified") || lower.contains('\u{a7}') {
            findings.push((*word).to_owned());
        }
        let name = lower.trim_matches(|c: char| !c.is_alphanumeric());
        let numbered = matches!(
            name,
            "clause"
                | "clauses"
                | "subclause"
                | "subclauses"
                | "sub-clause"
                | "sub-clauses"
                | "table"
                | "tables"
                | "annex"
                | "annexes"
        );
        if let Some(next) = words.get(index + 1)
            && numbered
            && is_part_number(next)
        {
            findings.push(format!("{word} {next}"));
        }
    }
    findings
}
