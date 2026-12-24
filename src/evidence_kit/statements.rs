// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! The statement of each traced criterion, read from the requirement tables
//! (FR-020). A tool calls this from its build script.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ix_trace_rs::implements;

use super::KitError;

/// The statement of each id in `ids`, from the `| <id> | <statement> | ... |`
/// rows of the files under `spec/functional` and `spec/non-functional`. A
/// build script that calls this states its own `rerun-if-changed` paths.
///
/// # Errors
///
/// A directory or file that cannot be read, or an id with no row or with two.
#[implements("FR-020-AC-8")]
pub fn criterion_statements(
    spec: &Path,
    ids: &BTreeSet<String>,
) -> Result<BTreeMap<String, String>, KitError> {
    let mut statements = BTreeMap::new();
    for directory in ["functional", "non-functional"] {
        let directory = spec.join(directory);
        if !directory.exists() {
            continue;
        }
        let read = |path: &Path, source| KitError::Read {
            path: path.to_path_buf(),
            source,
        };
        for entry in std::fs::read_dir(&directory).map_err(|e| read(&directory, e))? {
            let path = entry.map_err(|e| read(&directory, e))?.path();
            if path.extension().is_none_or(|extension| extension != "md") {
                continue;
            }
            for line in std::fs::read_to_string(&path)
                .map_err(|e| read(&path, e))?
                .lines()
            {
                let Some((id, rest)) = line
                    .strip_prefix("| ")
                    .and_then(|row| row.split_once(" | "))
                else {
                    continue;
                };
                let Some((statement, _)) = rest.rsplit_once(" | ") else {
                    continue;
                };
                if ids.contains(id)
                    && statements
                        .insert(id.to_owned(), statement.trim().to_owned())
                        .is_some()
                {
                    return Err(KitError::TwoRows(id.to_owned()));
                }
            }
        }
    }
    match ids.iter().find(|id| !statements.contains_key(*id)) {
        Some(id) => Err(KitError::NoStatement(id.clone())),
        None => Ok(statements),
    }
}
