---
id: FR-007
title: "Bake the source revision and working-tree state into the build"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-003"
    type: "implements"
---
# FR-007: Bake the source revision and working-tree state into the build

## Description

The crate SHALL make a checkout's revision and working-tree state, read at build time,
available to the built binary, reporting `unknown` rather than a guess when the
directory is not a checkout.

Provenance is load-bearing because measurements are cited by version: reviews in
`agent-ix/filament-ide-rs` cite numbers from a binary whose self-reported version was
wrong.

## Inputs

- A repository directory.
- A key prefix for the emitted values.

## Outputs

- `SourceIdentity { revision, state }` with `short()` and `short_revision()`.
- `source_identity(repo) -> SourceIdentity`.
- `git_describe(repo)`, `is_clean_tag(describe)`.
- `build::emit_source_provenance(prefix, repo)`, `build::emit_value(key, value)`.

## Behavior

- The crate SHALL take the revision from `git rev-parse HEAD`, accepting it only when it
  is 40 hexadecimal characters.
- The crate SHALL take the working-tree state from `git status --porcelain
  --untracked-files=normal` over the whole checkout, reporting `clean` for empty output
  and `dirty` otherwise.
- The `.cargo-ok` file at the top of the checkout SHALL NOT count as a change, because
  `cargo install --git` adds it to the checkout it builds.
- The crate SHALL ignore `GIT_DIR` and `GIT_WORK_TREE`, so that the answer describes the
  given directory.
- If the directory is not a checkout, or git cannot be run, then the crate SHALL report
  the state `unknown` and SHALL NOT substitute a plausible value.
- The crate SHALL abbreviate a revision to its first 8 characters for display.
- The crate SHALL make the build script run on every build, so that a build directory
  shared between checkouts cannot keep the provenance of another one.

## Constraints

| ID | Constraint | Type | Validation |
|----|------------|------|------------|
| FR-007-CON-1 | The spellings `clean`, `dirty` and `unknown` SHALL round-trip, because they are baked into a binary by one build and parsed by another. | Interface | Test |
| FR-007-CON-2 | A failure to determine provenance SHALL NOT fail the build. | Reliability | Inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-007-AC-1 | Every `SourceState` round-trips through its baked spelling, and an unrecognised spelling becomes `Unknown`. | Test |
| FR-007-AC-2 | A directory that is not a git checkout yields state `Unknown` and no revision. | Test |
| FR-007-AC-3 | `short_revision` yields the first 8 characters of a 40-character revision. | Test |
| FR-007-AC-4 | A checkout whose only untracked file is `.cargo-ok` is `clean`. A modified tracked file and another untracked file each make it `dirty`, also when a subdirectory is given. | Test |
| FR-007-AC-5 | Two checkouts whose build scripts share one build directory are each stamped with their own revision. | Test |

## Dependencies

- **Upstream**: [US-003](../usecase/US-003-trust-the-reported-version.md)
- **Downstream**: [FR-008](./FR-008-version-agreement.md)
