# 42. Days from videos on smaller computers

- Status: Accepted
- Date: 2026-12-27
- Extends: [0023](0023-stacks-from-videos.md) and [0028](0028-videos-begin-with-rough-pictures.md)

## Context

The first report from Linux ([issue 1](https://github.com/skyctl-space/sunlapse/issues/1)) came from a notebook with four cores and six videos of 2 to 3 GB. What takes seconds on our Mac took minutes there: finding the best way of stacking took an hour, and every video somebody stopped at kept all cores busy, also after moving on. The first estimate was 20 seconds for something that took over two minutes. A good video was left out because of its rough picture. A day could not be removed, and after the videos were cut again under other names the day could not be read again.

## Decision

**A trial stack ends when nobody looks at that video any more.** SkyCtl's stacker has no switch for that, but it takes its frames from us: once a stack is not wanted, it gets an error instead of the next frame. Trials use two thirds of the cores. *Stack each video I stop at* can be turned off; then *Stack this video* does it for one.

**The frames of a video are ranked once.** Finding the sharpest frames is most of the work of a stack, and the twelve ways need only two rankings: one for the whole picture and one for patches. After that the stacker gets only the frames that it would choose from, with its shares adapted so that it takes the same ones.

**Only the part with the planet is compared,** 384 to 1024 pixels wide, and it is looked for in nine frames of the video, not only in the first.

**Three videos are tried, not five.** The middle one counts, as before. On the five nights in the table of 0023, three videos led to the same way each time, with the same shares.

**The stacker may use half of the free memory** for small copies of the frames, from 1 to 12 GB. It goes over the frames several times, and with its usual 1 GB, those of a long video were read from the disk each time.

**The first estimate comes from the rough pictures of this day,** on this computer and this drive: how long they took, times how many more frames the videos have. After the first real stack, that one counts.

**A rough picture leaves a video out only when it is dark.** Whether it is dim or patchy is often different in the stack of all frames, so such a video stays in and is marked. It can be left out before or after it is stacked.

**The folder of the videos can be read again.** New videos get a rough picture. Rough pictures whose video is gone are removed, because they can never be stacked. A real stack stays also without its video, because many people delete the videos afterwards; the window offers to leave these out, in case the same recording is there with another name.

**A day can be removed from the list.** Its folder goes to the Trash, and so do its stacks, if SunLapse made them. Pictures and videos that somebody recorded are never among it: if they are in one of these folders, SunLapse refuses.

## Alternatives considered

- **Stopping the stacker by ending its process:** it runs in ours, and as a second program it would have to be started, watched and shipped.
- **Accepting a single video and making one picture of it:** SunLapse aligns, evens out and averages over many frames, and all of its steps are about that. It says now that it needs two.
- **Fewer ways instead of fewer videos:** the ones in between show how sure the choice is.

## Consequences

- On our Mac, with ten cores, the twelve ways took 25 seconds for videos of Saturn and three and a half minutes for 1 GB videos of Jupiter. How much faster it is on a computer with four cores and less memory is not measured.
- Two videos of clouds among the three could decide. So the window tries only videos that are kept: leave the bad ones out first. The command line does not know them, and takes any.
