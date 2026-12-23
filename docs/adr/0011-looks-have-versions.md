# 11. Settings are loaded on request, kept as versions, and tried on one frame

- Status: Superseded by [0014](0014-adjust-live-and-first.md), except for the keys and the runs
- Date: 2026-12-22

## Context

The sharpening is tuned in ImPPG and the colour in PixInsight ([0005](0005-own-pixinsight-instance.md), [0008](0008-imppg-as-a-separate-program.md)), and both save to a file of the user's. Until now a session had one copy of each file. Changing it made the whole day stale: seeing the effect took the time of a run (10 minutes or more), the pictures of the video were deleted when that run began, and there was no way back to the settings of before. It was also not visible which of the pictures on the screen had which settings.

## Decision

**A settings file is loaded when the user says so.** The window watches the file and tells that it has changed. *Reload* loads it. Every content that was loaded is kept as a numbered version in the session's `looks` folder; nothing there is ever changed or removed. PixInsight's icon is a part of the version, and the built-in colour is number 0.

**New settings are tried on one frame.** This takes a few seconds. The results go to `.tries`, in a folder named by a key: the fingerprint of the alignment and of the settings. So going back to settings that were tried on a frame shows them at once. A run takes tried frames as they are.

**Each frame knows what its files were made with.** The session records the key of every sharpened and coloured file, and the keys that the video has. A run makes only what does not have the wanted key, writes beside the old file and replaces it when the new one is complete. That gives several things at once: a run can be stopped and goes on later, the pictures of the video stay until their successors are there, and the window can tell for each step of a frame whether it is as in the video, new, or old.

**A run works on what was decided when it began.** The window can change the session meanwhile. Both write `session.json`, each only its own part, one after the other.

## Alternatives considered

- **Loading a changed file by itself:** ImPPG's file is saved several times while tuning, and each time a try would start. The user asked for an explicit reload.
- **Editing ImPPG's numbers in the window:** two places that write the same file, and without ImPPG's live preview. The window only shows the numbers.
- **Trying by itself on every frame that is looked at:** it would start ImPPG with every step through the day. A button does it for the frame on the screen.
- **Keeping the pictures of every version for the whole day:** 2 GB for each. Only the tried frames are kept.

## Consequences

After a run that was stopped, `calibrated` and `processed` hold frames of two versions; the keys tell which. `.tries` and `looks` are small. *Free* removes `.tries` with the aligned pictures, because it is of no use without them; the versions stay. A session made earlier gets its present settings as version 1 when it is opened.
