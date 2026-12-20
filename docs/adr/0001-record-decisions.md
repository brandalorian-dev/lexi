# ADR-0001: Record architectural decisions

Status: Accepted, 2026-12-19

## Context

Lexi is built by one developer working with Claude Code over many sessions. Decisions made in one session must be visible in the next, including why they were made, so they are neither forgotten nor quietly reversed.

## Decision

Architectural and scope decisions are recorded as numbered files in `docs/adr/`, listed in its README. Decisions taken by Claude are written with status Proposed and become Accepted when the owner agrees. The project plan's decision table (PROJECT_PLAN section 2) stays the summary; these records hold the reasoning.

## Consequences

- A change of direction needs a new record that supersedes the old one.
- Small implementation choices stay in milestone plans and code, not here.
