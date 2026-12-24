---
id: FR-019
title: "Provide the self-test run record type"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-007"
    type: "implements"
  - target: "ix://agent-ix/quoin/FR-236"
    type: "references"
---
# FR-019: Provide the self-test run record type

## Description

When a consumer enables the default-off `evidence-kit` feature, the crate SHALL
provide one type for the self-test run record that FR-236 of the referenced
repository declares, so that a writer and a renderer share it.

## Inputs

- The JSON of one run record

## Outputs

- A `RunRecord` value, and its JSON

## Behavior

- The type SHALL carry the FR-236 members under their declared names and no
  other member.
- The type SHALL write a case status as `pass`, `fail`, `error` or
  `not-executed`.
- Reading a record SHALL refuse an unknown member.
- Reading a record without `expectedTests` SHALL give an empty list.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-019-AC-1 | A record written and read back is equal, and its JSON has exactly the FR-236 member names and status words. | Test |
| FR-019-AC-2 | Reading a record with an unknown member is refused, and reading one without `expectedTests` gives an empty list. | Test |

## Dependencies

- **Upstream**: FR-236 (referenced) declares the record.
- **Downstream**: [FR-020](./FR-020-render-a-tool-evidence-kit.md) renders it.
