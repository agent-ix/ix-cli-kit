---
id: US-007
title: "Assess a tool from one document"
type: US
relationships:
  - target: "ix://agent-ix/ix-cli-kit/StR-001"
    type: "traces_to"
---
# US-007: Assess a tool from one document

## Story

**As a** customer who must show why a tool may be relied on
**I want** one document per tool release that states what the tool's own tests
showed on my machine
**So that** my assessor can decide about the tool from recorded facts.

## Context

Several Rust tools ship tests that run against the installed program. Each needs
the same document from the same run record. The customer's assessor makes every
classification and acceptance decision.

## Acceptance Examples (Illustrative)

### US-007-EX-1: Read the result

- **Given** a completed self-test run
- **When** the customer opens the document
- **Then** each claimed function shows `pass`, `fail` or `not run` with its tests

### US-007-EX-2: See a fault noticed

- **Given** a shipped fault check
- **When** it runs
- **Then** the document states whether the fault was noticed

## Dependencies (Contextual)

Upstream: [StR-001](../stakeholder/StR-001-one-cli-contract-across-rust-tools.md).
Downstream: FR-019 to FR-021, FR-023 and FR-024.
