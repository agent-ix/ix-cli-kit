---
id: FR-023
title: "Run the self-tests that a tool ships"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-007"
    type: "implements"
  - target: "ix://agent-ix/quoin/FR-236"
    type: "references"
---
# FR-023: Run the self-tests that a tool ships

## Description

When a consumer enables the default-off `selftest` feature, the crate SHALL run the
tests that the tool ships against its installed program, and SHALL write the run
record and the tool evidence kit, so that a tool needs only its tests, its function
list and its own arguments.

## Inputs

- What the tool ships: its shipped tests, claimed functions, criterion statements,
  validation and known-defect documents, version and target
- The installed program, the ids of the tests to run, a file for the record and
  optionally a new file for the kit
- The runners, one test executable for each test target, in
  `<cache>/<program>/selftest/v<version>/<target>/`

## Outputs

- The run record as a value and in its file, and the kit in its file
- An error with the exit outcome that fits it

## Behavior

- `<cache>` SHALL be the variable with the name of the tool's program variable and
  `_CACHE_DIR` in place of `_BINARY`, else `XDG_CACHE_HOME`, else `$HOME/.cache`.
- Before a test starts, the crate SHALL refuse an unknown id, a system other than
  Linux, a kit file that exists or is the record's own, and a runner that is missing
  or does not hold a selected test. It SHALL then write nothing. The message about a
  missing runner SHALL say where the archive is and where it belongs. The crate SHALL
  make no network request.
- Each test SHALL run on its own in an empty directory with an empty `HOME`, with the
  program variable and no other variable of the user, for at most 60 seconds. What it
  leaves running SHALL be stopped.
- A test SHALL have passed or failed only when its runner says so. A runner that is
  stopped at its time, that ends without a result or that does not start gives `error`.
- The record SHALL state the version that the program itself gives, and no local
  directory. It is written also when a test did not pass, and before the kit.
- The outcome of a run SHALL be `Partial` when a test did not pass, else `Ok`.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-023-AC-1 | The list gives the shipped tests, one for each line, in their order. | Test |
| FR-023-AC-2 | Selected ids run once each, in the shipped order. An unknown id is refused by name, and nothing is written. | Test |
| FR-023-AC-3 | A missing runner is refused with the archive and the directory, and a runner without the test by the name of the test. A kit file that exists, a link that leads nowhere, or the record's own file is refused. Each is refused before a test starts. | Test |
| FR-023-AC-4 | The record holds the version of the program, each result and every shipped test. A failed test gives `fail` and `Partial`, and a runner without a result gives `error`. The time is UTC. | Test |
| FR-023-AC-5 | The kit of a run states the results of that run. It is written when a test failed too, and a kit that cannot be rendered leaves the record. | Test |
| FR-023-AC-6 | A runner has an empty directory and `HOME`, and none of the user's variables. One over its time is stopped with the processes it started, and a process that left its group does not hold the run. | Test |

## Dependencies

- **Upstream**: [FR-019](./FR-019-self-test-run-record-type.md),
  [FR-020](./FR-020-render-a-tool-evidence-kit.md),
  [FR-024](./FR-024-embed-the-self-test-list.md), and `/bin/kill` on the machine.
- **Downstream**: each consuming tool's `selftest` command.
