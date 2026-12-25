---
id: FR-023
title: "Package a released binary as an ix module"
type: FR
relationships:
  - target: "ix://agent-ix/ix-module/FR-001"
    type: "depends_on"
  - target: "ix://agent-ix/ix-cli/spec/functional/catalog/FR-084"
    type: "depends_on"
---
# FR-023: Package a released binary as an ix module

## Description

When a consumer enables the default-off `module-archive` feature, the crate SHALL
write the module artifact of one platform from released files, and the catalog
entry that proposes the release. Each CLI that ships as an `ix` module uses this
one writer.

## Behavior

- The manifest SHALL be the `ModuleManifest` type of `ix-module`. The caller sets
  its `version` to the release version.
- The archive SHALL be an uncompressed ustar file with `ix-module.toml` and the
  given files, in path order, with zero times and owners, so that equal inputs
  give equal bytes.
- The crate SHALL refuse a manifest whose command entrypoint is not one of the
  given executable files.
- The catalog entry SHALL name one `sha256:` digest and location per platform,
  the given dependency requirements unchanged, and one command contribution per
  command root of the manifest.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-023-AC-1 | Two writes of equal inputs give equal bytes and digest, and the archived manifest carries the release version. | Test |
| FR-023-AC-2 | A manifest whose entrypoint is missing or not executable is refused and no archive is written. | Test |
| FR-023-AC-3 | The catalog entry holds the per-platform digests, the dependencies unchanged and each command root. | Test |

## Dependencies

- **Upstream**: `ix-module` FR-001 (the manifest contract), `ix-cli` FR-084 (the catalog entry)
- **Downstream**: each CLI that ships as an `ix` module
