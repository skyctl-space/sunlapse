# 23. Stacks can be made from the videos again

- Status: Accepted
- Date: 2026-12-24
- Changed by: [0042](0042-kind-to-smaller-computers.md): three videos are tried, not five

## Context

SkyCtl can stack while it records, but on the small computer at the telescope there is no time to try settings, and what is not kept is gone. If the videos are saved, the stacks can be made later, on a faster computer, with the settings that suit the night. The question is then which: how many frames to keep, and whether to align the whole picture or many small patches.

## Decision

**A folder of stacks is used as it is; a folder with only videos is stacked first,** in the window and with `run --folder`. `sunlapse stack` does this step alone. A day whose videos are known can be stacked again with other settings, which makes another day, so that the two can be compared. The stacks go into their own folder beside the sessions, one for each setting. The videos are only read.

**Bursts without a video keep SkyCtl's stack.** While there is no time or no room to save videos, SkyCtl keeps only its stacks. These fill the gaps, so the day is whole.

**The stacker is SkyCtl's,** as a Git dependency at a release tag, with the dark and the flat that SkyCtl named for each video, if they fit exactly. If not, a dark is looked for in SkyCtl's library, because darks are often taken after the last video. It has to be from the same camera, settings and part of the sensor, and to have at least as many frames as the stack: with a dark of 20 frames at gain 401, a stack of 320 frames of Jupiter got more noise, not less.

**The settings are tried on five videos, spread over the day.** The even and the odd frames of each are stacked apart. The two stacks show the same planet with different noise. So what they have in common, for each size of details, is signal, and the rest is noise (Fourier ring correlation: Saxton and Baumeister 1982; van Heel and Schatz 2005). From this comes how much the stack tells about the picture, in bits. Blur and noise both make it smaller, which is right, because the later sharpening makes noise stronger where the details are weak.

**The middle one of the five videos counts,** not their mean. In a video of clouds the halves share only the pattern of the camera, and that once counted twice as much as three real videos of the Sun.

**The fewest frames are taken that still have three quarters of what the best setting has.** More frames always tell a little more, but they are softer, and only a sharpening much stronger than usual brings it out. This was seen on Jupiter, on 24 December: with the same sharpening, stacks of 10 % looked crisper than stacks of 80 %. The latter only caught up with a wider and longer deconvolution and layers half as strong again, and then looked no better. The first version of this rule took 80 %.

All settings are listed, and `--keep` and `--patches` choose by hand.

## Alternatives considered

- **The sharpness of the stack, or the detail that its two halves share:** highest with very few frames, whatever the noise. By the second one, 5 or 10 % would have been taken for each of four Saturn videos.
- **The least noise:** always all of the frames.
- **A rule of thumb** ("keep 10 %"). What it and others have of the best, on real videos, with the whole picture aligned:

| Videos | 10 % | 20 % | 40 % | 80 % | Taken |
|---|---|---|---|---|---|
| Saturn, 30 November | 66 % | 78 % | 93 % | 98 % | 20 % |
| Saturn, 7 December | 73 % | 85 % | 96 % | 100 % | 20 % |
| the Sun, 15 December | 56 % | 68 % | 84 % | 100 % | 20 % in patches (76 %) |
| the Moon, 17 December | 41 % | 56 % | 67 % | 89 % | 40 % in patches (86 %) |
| Jupiter, 24 December | 49 % | 63 % | 78 % | 97 % | 20 % in patches (79 %) |

## Consequences

- With a mild sharpening, the differences are hardly seen: stacks of the same video with 10 % and 90 % looked almost the same. They count when more sharpening is wanted.
- A pattern of the camera that is the same in all frames counts as signal, if the picture did not move over the sensor. On Jupiter, the empty sky showed none.
- It does not work on Windows yet: the stacker shares memory with the recorder, which is written for Mac and Linux. SkyCtl would have to split that off.
- What was tried is written beside the stacks (`sunlapse.json`), so nothing is tried twice, and the window can tell what the other settings would lose.
