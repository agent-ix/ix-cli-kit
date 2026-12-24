// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! The claimed functions of a tool and their tests (FR-020).

use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;
use serde::Deserialize;

use super::KitError;

/// One claimed function.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Function {
    /// The function's name.
    pub name: String,
    /// What it is used for.
    #[serde(rename = "use")]
    pub intended_use: String,
    /// What a wrong result could cause.
    pub wrong_result: String,
    /// How a wrong result would be noticed.
    pub noticed: String,
    /// The function's shipped tests, fault checks included.
    pub tests: Vec<Check>,
}

/// One shipped test as a function lists it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// The test's id.
    pub name: String,
    /// What the test checks.
    pub checks: String,
    /// How much of each traced criterion that is.
    pub criteria: Vec<Coverage>,
    /// For a fault check, what is altered.
    #[serde(default)]
    pub fault: Option<String>,
}

/// The part of one criterion a test checks and the part it does not. An empty
/// part is none.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Coverage {
    /// The criterion's id.
    pub id: String,
    /// The part the test checks.
    pub checked: String,
    /// The part it does not check.
    pub not_checked: String,
}

/// One test of the shipped list.
#[derive(Debug, Clone, Copy)]
pub struct ShippedTest<'a> {
    /// The runner executable that holds the test.
    pub target: &'a str,
    /// The test's id.
    pub id: &'a str,
    /// The criteria the test traces.
    pub criteria: &'a [&'a str],
}

/// Read a function list.
///
/// # Errors
///
/// [`KitError::FunctionList`] for text that is not a function list, an unknown
/// member included.
pub fn parse_functions(json: &str) -> Result<Vec<Function>, KitError> {
    serde_json::from_str(json).map_err(KitError::FunctionList)
}

/// Where the first pipe of `text` that no backslash escapes is.
pub(super) fn unescaped_pipe(text: &str) -> Option<usize> {
    let mut escaped = false;
    text.char_indices().find_map(|(at, c)| {
        let found = c == '|' && !escaped;
        escaped = c == '\\' && !escaped;
        found.then_some(at)
    })
}

/// Whether `text` would break the table row that holds it.
pub(super) fn breaks_a_table(text: &str) -> bool {
    text.contains(['\n', '\r']) || unescaped_pipe(text).is_some()
}

/// Check a function list against the shipped tests.
///
/// # Errors
///
/// The first fault found, naming the test, function or criterion.
#[implements("FR-020-AC-1")]
pub fn check_functions(functions: &[Function], shipped: &[ShippedTest]) -> Result<(), KitError> {
    let traced = shipped
        .iter()
        .map(|test| (test.id, test.criteria.iter().copied().collect()))
        .collect::<BTreeMap<&str, BTreeSet<&str>>>();
    let table_text = |text: &str| {
        if breaks_a_table(text) {
            Err(KitError::TableText(text.to_owned()))
        } else {
            Ok(())
        }
    };
    let mut listed = BTreeSet::new();
    for function in functions {
        table_text(&function.name)?;
        let faults = function.tests.iter().filter(|t| t.fault.is_some()).count();
        if faults == 0 || faults == function.tests.len() {
            return Err(KitError::IncompleteFunction(function.name.clone()));
        }
        for test in &function.tests {
            let name = test.name.as_str();
            let Some(own) = traced.get(name) else {
                return Err(KitError::NotShipped(name.to_owned()));
            };
            if !listed.insert(name) {
                return Err(KitError::ListedTwice(name.to_owned()));
            }
            table_text(name)?;
            table_text(&test.checks)?;
            if let Some(fault) = &test.fault {
                table_text(fault)?;
            }
            let stated = test.criteria.iter().map(|c| c.id.as_str()).collect();
            if *own != stated {
                return Err(KitError::Criteria(name.to_owned()));
            }
            for criterion in &test.criteria {
                if criterion.checked.is_empty() && criterion.not_checked.is_empty() {
                    return Err(KitError::NoPart {
                        test: name.to_owned(),
                        criterion: criterion.id.clone(),
                    });
                }
                table_text(&criterion.checked)?;
                table_text(&criterion.not_checked)?;
            }
        }
    }
    match shipped.iter().find(|test| !listed.contains(test.id)) {
        Some(test) => Err(KitError::Unlisted(test.id.to_owned())),
        None => Ok(()),
    }
}
