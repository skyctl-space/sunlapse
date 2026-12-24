# 23. Stacks can be made from the videos again

- Status: Accepted
- Date: 2026-12-24

## Context

SkyCtl can stack while it records, but on the small computer at the telescope there is no time to try settings, and what is not kept is gone. If the videos are saved, the stacks can be made later, on a faster computer, with the settings that suit the night. The question is then which: how many frames to keep, and whether to align the whole picture or many small patches.

## Decision

**A folder of stacks is used as it is; a folder with only videos is stacked first.** `sunlapse stack` does this step alone, also for a day that has stacks and should get better ones. The stacks go into their own folder beside the sessions, one for each setting. The videos are only read.

**The stacker is SkyCtl's,** as a Git dependency at a release tag, with the dark and the flat that SkyCtl chose for each video. The two programs then make the same stacks.

**The settings are tried on five videos, spread over the day.** The even and the odd frames of each are stacked apart. The two stacks show the same planet with different noise. So what they have in common, for each size of details, is signal, and the rest is noise (Fourier ring correlation: Saxton and Baumeister 1982; van Heel and Schatz 2005). From this comes how much the stack tells about the picture, in bits. Blur and noise both make it smaller, which is right, because the later sharpening makes noise stronger where the details are weak.

**Of the settings within 3 % of the best, the one with the fewest frames is taken.** All of them are listed, and `--keep` and `--patches` choose by hand.

## Alternatives considered

- **The sharpness of the stack, or the detail that its two halves share:** highest with very few frames, whatever the noise. By the second one, 5 or 10 % would have been taken for each of four Saturn videos.
- **The least noise:** always all of the frames.
- **A rule of thumb** ("keep 10 %"): on the Saturn videos of 30 November this has about two thirds of what 60 % has.

## Consequences

- With a mild sharpening, the differences are hardly seen: stacks of the same video with 10 % and 90 % looked almost the same. They count when more sharpening is wanted.
- A pattern of the camera that is the same in all frames counts as signal, if the planet did not move over the sensor. Darks help.
- It does not work on Windows yet: the stacker shares memory with the recorder, which is written for Mac and Linux. SkyCtl would have to split that off.
- The app does not have it yet, only the command line.
