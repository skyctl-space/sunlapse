# 1. Record architecture decisions

- Status: Accepted
- Date: 2026-12-22

## Context

The reasons behind a choice are lost sooner than the choice itself.

## Decision

Decisions that shape the project are kept in `docs/adr`, one short file each, in the form SkyCtl uses. An accepted record is not rewritten: a new one supersedes it, and both link to each other.

## Alternatives considered

- **Only commit messages:** hard to find later, and they say what changed rather than what was rejected.

## Consequences

Code comments can point to a record instead of repeating the reasons.
