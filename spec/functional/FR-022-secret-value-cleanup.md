---
id: FR-022
title: "Overwrite owned secret buffers on drop"
type: FR
relationships:
  - target: "ix://agent-ix/ix-cli-kit/US-006"
    type: "satisfies"
---
# FR-022: Overwrite owned secret buffers on drop

## Description

When a `SecretValue` is dropped, the `secrets` module SHALL overwrite the full
capacity of its current string buffer before deallocation, using writes that
the compiler preserves.

## Behavior

Each clone owns an independent buffer with the same cleanup guarantee. Cleanup
applies when Rust runs the destructor, including during panic unwinding.
Leaked values and process termination that skips destructors are outside the
guarantee. Callers remain responsible for copies outside `SecretValue`, including
the original borrowed input, environment variables, backend copies, and copies
made from `expose_secret()`. Buffers released before the value took ownership are
outside its lifetime.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-022-AC-1 | Every `SecretValue`, including each clone, owns a string whose full current allocation is overwritten with compiler-preserved writes on drop before the allocation is freed. | Inspection |
| FR-022-AC-2 | A value constructed from an owned or borrowed UTF-8 string compares by content, borrows the same content through `expose_secret()`, and renders a redacted `Debug` value. After dropping the original, its clone still exposes the same content. | Test |

## Dependencies

- [US-006](../usecase/US-006-use-local-credentials.md) defines use of local credentials.
- [NFR-004](../non-functional/NFR-004-secret-nondisclosure.md) governs diagnostic and serialization redaction.
