# 9. Find the meridian flip in the pictures

- Status: Accepted
- Date: 2026-12-22

## Context

After a meridian flip the picture is upside down. The frames of one half of the day were turned by hand before alignment. SkyCtl does not always record the flip.

## Decision

The day is cut where the disc jumps or where there is a long gap. The last frames before each cut are compared with the first ones after it, as they are and turned by 180 degrees, and the better match decides. By default everything is brought to the orientation before the flip; `--orient after` does the opposite and `--rotate-after` sets the time by hand. Turning only reorders pixels.

## Alternatives considered

- **Compute the time from the Sun's position:** the mount flips when it is told to, often later.
- **Only use the recorder's notes:** missing for older sessions.

## Consequences

On 2026-12-22 the flip was found at 11:49, with a match of 0.90 turned against 0.17 as is. A blank disc without any detail could not be decided this way.
