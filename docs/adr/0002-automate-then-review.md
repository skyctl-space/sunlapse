# 2. Automate everything, then review

- Status: Accepted; in the window a new day waits for its adjustments first, see [0014](0014-adjust-live-and-first.md)
- Date: 2026-12-22

## Context

A session is about 400 stacks and used to need a person at six points. Most of those points need no judgement on most days, but each one stops the work until somebody is there.

## Decision

`sunlapse run` goes from the stacks to a video without asking anything. Where there is a choice it takes a default and writes the reason in `session.json`.

- Every decision can be changed afterwards, and only the stages that depend on it are done again.
- A discarded frame is marked, not deleted. A person's verdict is never replaced by an automatic one.
- The source stacks are only read. `drop` moves only files that sunlapse made, and moves them to the Trash.

## Alternatives considered

- **Ask for approval after each stage:** the time goes into waiting, not into looking.
- **Only suggest bad frames:** the draft would then always contain the clouds.

## Consequences

There is always a draft to look at, and it may contain wrong decisions. The automatic verdicts therefore have to be visible (`status`) and quick to reverse (`restore`).

Compared with a session of 9 December that a person had culled by hand (539 stacks): 31 of the 38 frames set aside as patchy were discarded, and 1 of the 454 kept ones.
