---
id: FR-021
title: "Check that a seeded fault is noticed"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-007"
    type: "implements"
---
# FR-021: Check that a seeded fault is noticed

## Description

When a consumer enables the default-off `evidence-kit` feature on a Unix system,
the crate SHALL provide a check that one named test of the running test
executable passes on the real program and fails on an altered one.

## Inputs

- The real program's path and the environment variable through which the test
  finds it
- The test's name, the reason its failure must state, and a POSIX shell script
  in which `$REAL` is the real program

## Outputs

- Success, or a text saying why the fault was not shown to be noticed

## Behavior

- The check SHALL first run the test against the real program and require a
  pass, so that a program that does not work cannot count as a noticed fault.
- The check SHALL then run the test against the script and require a failure
  whose report contains the stated reason.
- The check SHALL write the script in its own new temporary directory and remove
  that directory afterwards.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-021-AC-1 | `require_noticed` succeeds when the test passes on the program and fails, with the stated reason, on the altered one. | Test |
| FR-021-AC-2 | `require_noticed` fails when the altered program still passes, when the reason differs, and when the test fails on the unaltered program. | Test |

## Dependencies

- **Upstream**: a `/bin/sh` and `cat` and `chmod` on the machine.
- **Downstream**: each consuming tool's fault checks.
