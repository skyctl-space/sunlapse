# 6. One brightness for the whole session, never above 1

- Status: Accepted
- Date: 2026-12-22

## Context

ImPPG divides every floating-point image that has a value above 1 by that image's own maximum. SkyCtl's stacks go up to about 57000, so each frame was scaled by its own brightest pixel, and the sequence flickered.

## Decision

The `blinked` copy of each frame is multiplied by one factor, which brings the frame to the session's median level and the session's brightest parts just below 1. Values are then limited to 0..1.

## Alternatives considered

- **Even out the finished video:** the sharpening and the tone curve have by then acted on different inputs.
- **Change ImPPG's scaling:** would change the results of everybody's existing settings.

## Consequences

Calibrated frames of a full day had a mean level of 0.231 with a standard deviation of 0.006. Real slow changes in brightness are removed as well. The factor is kept in `session.json` and in the file's HISTORY.
