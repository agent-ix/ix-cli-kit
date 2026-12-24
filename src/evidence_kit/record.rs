// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! The self-test run record (FR-019). Its members are fixed by the record
//! requirement a writer implements; none is added here.

use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};

/// One retained self-test run.
#[implements("FR-019-AC-1", "FR-019-AC-2")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RunRecord {
    /// The record's schema version.
    pub schema_version: u32,
    /// The tool's name.
    pub tool: String,
    /// The version the tool stated during the run.
    pub tool_version: String,
    /// The operating system.
    pub os: String,
    /// The processor architecture.
    pub architecture: String,
    /// The suite's name.
    pub suite: String,
    /// The run time.
    pub timestamp: String,
    /// The result of each case that was selected.
    pub results: Vec<CaseResult>,
    /// Every test the producing program ships.
    #[serde(default)]
    pub expected_tests: Vec<String>,
    /// Where the record is kept.
    pub retained_location: String,
    /// The validation documents the program embeds.
    pub validation_inputs: ValidationInputs,
    /// The known-defect documents the program embeds.
    pub anomaly_set: AnomalySet,
}

/// The result of one case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseResult {
    /// The test's id.
    pub id: String,
    /// What the case showed.
    pub status: Status,
    /// The criteria the test traces.
    pub criteria: Vec<String>,
    /// Why the case failed, errored or did not run.
    pub detail: String,
    /// What the case wrote to standard error.
    #[serde(default)]
    pub stderr: String,
}

/// What a case showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// The test passed.
    Pass,
    /// The test failed.
    Fail,
    /// The test could not be run to an end.
    Error,
    /// The test was not run.
    NotExecuted,
}

/// The embedded validation documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationInputs {
    /// Whether the program embeds a set.
    pub provided: bool,
    /// The set's documents.
    pub documents: Vec<DocumentSource>,
}

/// The embedded known-defect documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AnomalySet {
    /// Whether the program embeds a set.
    pub provided: bool,
    /// The version of the program that embeds it.
    pub producer_version: String,
    /// The set's documents.
    pub documents: Vec<DocumentSource>,
}

/// One embedded document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentSource {
    /// The path beneath the document directory.
    pub path: String,
    /// The document's text.
    pub raw: String,
}
