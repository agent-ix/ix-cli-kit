---
id: FR-018
title: "Detect a CLI install channel and dispatch a requested self-update"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-004"
    type: "supports"
---
# FR-018: Detect a CLI install channel and dispatch a requested self-update

## Description

When a consumer enables the default-off `self-update` feature, the crate SHALL
classify the running executable's install channel and return a report or dispatch
the matching package manager. A copy that `ix` installed as a module is left to
`ix`. The consumer supplies package names, repository
and release URLs, and the spelling of its own update command.

## Inputs

- `SelfUpdateConfig`: npm package, Cargo git repository, releases page, and
  update-command spelling, each supplied by the consumer.
- `SelfUpdateOpts`: check-only selection and optional npm registry override.
- The running executable path, or an explicitly supplied path/source for pure
  classification and tests.

## Outputs

- `SelfUpdateReport`: detected `InstallSource`, `Action`, and ordered summary
  messages for the consumer to render.
- `SelfUpdateError`: typed current-executable, spawn, or package-manager failure.

## Behavior

- The crate SHALL classify whole path components. The consecutive components
  `module-lifecycle`, `v1`, `content` and 64 lowercase hexadecimal digits are
  the content store of `ix` and indicate `ix`. Otherwise `node_modules`
  indicates npm, `.cargo` indicates Cargo, and any other path is Unknown. `ix`
  wins over the other two, and npm wins over Cargo.
- For an `ix` source, in check and normal mode, the crate SHALL report that
  `ix update` upgrades the copy, without starting a program or changing a file.
  `ix` admits a module by the digest of its files, so a self-replaced copy would
  no longer pass that check.
- For an Unknown source, the crate SHALL return manual npm, Cargo and release
  instructions without starting either package manager, including in a normal
  update run.
- For npm, a check SHALL query the published version.
- For npm, an update SHALL invoke `npm install -g <package>@latest`.
- A scoped npm registry override SHALL use the scope-specific npm flag.
- For Cargo, a check SHALL report branch tracking without inventing a latest
  version.
- For Cargo, an update SHALL invoke `cargo install --git <repo> --locked --force`,
  so that the build uses the dependency versions recorded in the repository.
- For a Cargo update, the crate SHALL start Cargo in the directory of the running
  executable and with only the absolute `PATH` entries. The caller's directory can
  hold a toolchain file that selects another `cargo`.
- The crate SHALL report package-manager launch and nonzero exit failures as
  typed errors.
- The crate SHALL return messages rather than write them to a stream.
- The crate SHALL use the consumer-supplied identities in reports.
- The crate SHALL omit another CLI's identity from a consumer's report.

## Constraints

| ID | Constraint | Type | Validation |
|----|------------|------|------------|
| FR-018-CON-1 | `self-update` SHALL be off by default and add no runtime dependency; the marker-only `ix-trace-rs` proc macro runs at compile time only. | Feature boundary | Inspection |
| FR-018-CON-2 | The crate SHALL leave output rendering and CLI argument parsing to the consumer. | Responsibility | Inspection |
| FR-018-CON-3 | Local and manual CI gates SHALL exercise all features. | Verification | Inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-018-AC-1 | Component-based detection distinguishes npm, Cargo, and Unknown paths, ignores lookalike names, and selects npm when both components occur. | Test |
| FR-018-AC-2 | A compiled consumer in an Unknown location exits successfully in both check and normal mode, prints manual instructions, and invokes no package manager. | Test |
| FR-018-AC-3 | A scoped npm package receives a scope-specific registry argument, an unscoped package receives the plain registry pair, and no override adds no registry argument. | Test |
| FR-018-AC-4 | A Cargo check reports branch tracking with no latest version and names the configured repository and update command. | Test |
| FR-018-AC-5 | Reports created from a second consumer's config contain that consumer's identities and no first-consumer identity. | Test |
| FR-018-AC-6 | A missing package-manager executable produces a typed spawn error naming the attempted action and program. | Test |
| FR-018-AC-7 | A Cargo update invokes Cargo once with the configured repository, `--locked` and `--force`. The manual Cargo instruction also contains `--locked`. | Test |
| FR-018-AC-8 | A Cargo update started in a project directory runs in the directory of the consumer's executable and does not use a `cargo` from a relative `PATH` entry. | Test |
| FR-018-AC-9 | A path under the `ix` content store is classified as `ix`, also below `.cargo` or `node_modules`; a lookalike path without the whole component sequence is not. | Test |
| FR-018-AC-10 | For an `ix` source, check and normal mode name `ix update`, return the manual action and start no package manager. | Test |

## Dependencies

- **Upstream**: [FR-003](./FR-003-stream-discipline.md) keeps result rendering
  in the consumer.
- **Downstream**: the consuming CLI's own update command and distribution
  coordinates.
