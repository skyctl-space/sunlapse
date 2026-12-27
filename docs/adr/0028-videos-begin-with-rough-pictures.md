# 28. A day from videos begins with rough pictures

- Status: Accepted
- Date: 2026-12-24
- Extends: [0023](0023-stacks-from-videos.md), whose order of the work it changes
- Changed by: [0042](0042-kind-to-smaller-computers.md): three videos are tried, not five

## Context

A folder of videos was stacked as a whole before anything could be seen: half an hour for 100 videos, also for those with clouds and for the ones recorded while focusing. Whether the settings were right was seen after that, and other settings meant another half hour.

## Decision

**When a folder of videos is opened, every video gets a rough picture** from a few of its frames, in a fraction of a second each. With them it is a day like any other: one can play it, leave out frames and choose a look.

**How to stack is chosen on one of the videos,** at the station *Stacks*. Trying a way takes some seconds, and its result is seen at once with the look of the day. On request, SunLapse finds out the best way on five of the videos. It begins with the sharpest 20 percent in patches, which was right or nearly so on every night we have.

**The run stacks only the videos that are kept,** as its first step. What was tried is used and not made twice.

**A rough picture is replaced by the stack in one go at the end.** If the run is stopped, the day is as it was, and the stacks that were made are waiting for the next run.

**A frame of which there is only a stack of the recorder** takes part with that.

**The folder of the stacks** is in the sessions, never beside the videos. Those are only read. Days that were stacked with earlier versions stay as they are; stacking them again opens a new day of this kind.

## Alternatives considered

- **The best single frame of each video:** its noise hides how the day will look, and finding it takes longer than the rough picture.
- **Stacking in the background while one looks:** the settings are not chosen yet, and the clouds would be stacked as well.

## Consequences

- A rough picture is softer and has more noise. Sharpening has to be judged on a video that was stacked for trying; the window says which of them one sees.
- The order of the frames by sharpness is worked out anew after stacking. Rough pictures are compared only with rough ones.
- Still only on a Mac, as in 0023.
