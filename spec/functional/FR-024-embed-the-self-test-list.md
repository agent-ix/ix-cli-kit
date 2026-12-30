---
id: FR-024
title: "Read and embed a tool's self-test list in its build"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-007"
    type: "implements"
---
# FR-024: Read and embed a tool's self-test list in its build

## Description

When a consumer enables the default-off `selftest` feature for its build script, the
crate SHALL read the tool's list of shipped tests against the test sources and SHALL
write the Rust constants that [FR-023](./FR-023-run-the-shipped-self-tests.md) needs.

## Inputs

- A list with one `<target> <test>` for each line, with `#` for a comment
- The directory of the test targets and the specification of the tool

## Outputs

- `selftest.rs` with the shipped tests, the statement of each criterion they trace,
  and the validation and known-defect documents

## Behavior

- The build SHALL stop when a listed test is missing, ignored, listed twice, or traces
  no acceptance criterion or something else, and when the list names no test.
- The build SHALL stop when a traced criterion has no row or two rows in the
  requirement tables.
- A directory without known-defect documents SHALL give an empty list.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-024-AC-1 | A list gives each test with the criteria that its `trace` attributes name. A missing, untraced, ignored or repeated test, a traced id that is no acceptance criterion, a line of another form and an empty list are refused by name. | Test |
| FR-024-AC-2 | The written file holds the tests, the statements and the documents with their paths below the repository, and compiles into the types of FR-023. | Test |

## Dependencies

- **Upstream**: [FR-020](./FR-020-render-a-tool-evidence-kit.md) for the statements.
- **Downstream**: each consuming tool's build script.
