---
id: FR-020
title: "Render a tool evidence kit"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-007"
    type: "implements"
  - target: "ix://agent-ix/quoin/FR-297"
    type: "references"
---
# FR-020: Render a tool evidence kit

## Description

When a consumer enables the default-off `evidence-kit` feature, the crate SHALL
render one Markdown document for one tool release from its run record and its
function list. The crate reads no arguments and writes no file for this; the
consumer owns the command option and the kit's path.

## Inputs

- The tool's name, program, program variable, guide address, defect note and
  own limits
- The run record ([FR-019](./FR-019-self-test-run-record-type.md))
- The function list: each claimed function's intended use, wrong result, means
  of notice and tests, each test with what it checks, the part of each traced
  criterion it checks, and, for a fault check, what it alters
- The shipped tests with their traced criteria
- The statement of each traced criterion

## Outputs

- The kit text, or an error and no kit
- The wording findings of a text

## Behavior

- The crate SHALL refuse a function list with an unknown member.
- The crate SHALL refuse, naming the item, a shipped test under no function or
  under two, a listed test that is not shipped, a function without both an
  ordinary test and a fault check, criteria that differ from the test's own, a
  criterion with neither part stated, and a table text with a line break or an
  unescaped pipe.
- The crate SHALL refuse, when rendering, a requirement statement with a line
  break or an unescaped pipe.
- The kit SHALL report a function as `fail` when one of its tests failed or
  errored, else `pass` when it has tests and each passed, else `not run`.
- The kit SHALL report a fault check as `noticed` when it passed, `not noticed`
  when it failed and `not run` otherwise.
- The kit SHALL show a result beside a criterion only for the part that the test
  checks, and `not checked` where that part is empty.
- The kit SHALL take the intended-use text from the record's validation document
  named `IU-001-intended-use.md`, and SHALL NOT print other validation documents.
- The kit SHALL print the record's anomaly documents except `index.md`, below
  the defect note, and state that an empty set does not mean that none are known
  and that the supplier is to be asked.
- The kit SHALL carry one blank classification place each for IEC 61508,
  ISO 26262 (tool confidence level) and DO-330, described from free public
  sources with each source named.
- The kit SHALL state how to repeat the run and check the tests against a
  faulted tool, and SHALL state its limits.
- The crate SHALL provide a wording check that reports the words `certified`
  and `qualified` and a clause, table or annex number.
- The crate SHALL provide the statement of each asked criterion from the rows of
  the functional and non-functional requirement tables. The statement is the
  second cell of the row, up to its first unescaped pipe, whatever the number of
  columns.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-020-AC-1 | `check_functions` refuses, by name, each list fault that the Behavior states. | Test |
| FR-020-AC-2 | The function result follows the stated definition, also when only the fault check failed. | Test |
| FR-020-AC-3 | The kit states tool, version, system, architecture, time, record location and, per function, use, consequence, means of notice, each test with its result and each fault as `noticed`, `not noticed` or `not run`. | Test |
| FR-020-AC-4 | A result stands only beside the checked part of a criterion, and `not checked` stands where that part is empty. | Test |
| FR-020-AC-5 | The kit carries intended use, known defects (none, and one), repeat instructions, the three blank classification places with sources, and the limits; it is refused without an intended-use document; ratings are not printed. | Test |
| FR-020-AC-6 | For two tools with different names, neither kit names the other tool. | Test |
| FR-020-AC-7 | `wording_findings` reports the words `certified` and `qualified` and a clause, table or annex number, and reports nothing for a rendered kit. | Test |
| FR-020-AC-8 | `criterion_statements` returns the second cell of each id's row, also in a four-column constraint row, and refuses an id with no row or two rows; the kit is refused for a statement that would break a table. | Test |

## Dependencies

- **Upstream**: [FR-019](./FR-019-self-test-run-record-type.md); FR-297
  (referenced) is the first form of this document.
- **Downstream**: [FR-021](./FR-021-check-that-a-seeded-fault-is-noticed.md)
  provides the fault checks' helper.
