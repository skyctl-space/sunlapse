# 26. Look at the whole day first, then make it with one start

- Status: Accepted
- Date: 2026-12-24
- Supersedes: [0002](0002-automate-then-review.md) for the window, and the part of [0014](0014-adjust-live-and-first.md) about a new day

## Context

"Automate everything, then review" gave a video after five minutes and more, and only then one saw what was wrong with it. With [0014](0014-adjust-live-and-first.md) a new day waited for its adjustments, but it showed one frame, uncropped and without its neighbors in time. Whether a cloud passes, whether the crop is right and how the day looks when it moves was still only known after the slow part. Several exposures, videos to be stacked and pictures for other programs have made the slow part slower since.

People who tried the window also did not know what to do next: it had tabs for everything and an order for nothing.

## Decision

**First one looks at a draft of the whole day, then one starts the work.** Everything that is a matter of judgement can be judged on the draft: which frames stay, the crop, the look, and which copies are wanted. What is slow comes after it, in one piece, and needs nobody.

**The draft is a small picture of every frame,** aligned, averaged and cropped as the video will be, with the adjustments in use. It is about 640 pixels wide, is made in memory and leaves nothing on the disk. Every 8th frame comes first, then those between them, so the day plays roughly after a second or two and gets finer while one looks. A change of the look begins again, near the frame on the screen. The last four sets stay in memory, so going back is immediate.

**One frame can always be seen with every pixel.** It is made from the stacks in the same place, so the small and the large picture lie on each other. It goes before the draft.

**The place of every frame is worked out before a file is aligned** (`Canvas`), from the same numbers that the alignment uses. While frames are left out, the draft keeps its cut and the window draws what the remaining ones share. A picture that jumps with every click cannot be compared.

**The window is one path with stations:** *Stacks* (only for videos), *Frames*, *Look*, *Video*, *Finished*. A line says what comes next and has the button for it. None of the stations has to be visited, none has to be confirmed, and one can go back to each at any time.

**One button makes everything that is missing,** and says before how long that takes and what is made again. The times are those measured the last time on this computer.

**The command line keeps making a day at once,** as [0002](0002-automate-then-review.md) says. A script cannot look at a draft.

## How it was checked

24 December, 454 rounds with two exposures, on an M-series Mac: the day was read and judged after 7 seconds, its draft complete after 48, or 82 while the Mac had other work. The run, with a copy for a phone, took 3 minutes and 24 seconds. The draft, the large picture and the finished file of a frame lie on each other, also after the meridian flip.

## Alternatives considered

- **Asking for approval after each step:** the waiting is spread over the day, and one approves things that were never in doubt.
- **A small video as the draft,** made by the same stages with small files: it needs the whole way for every change of the look, and one cannot leave out a frame while it is made.
- **Keeping the draft on the disk:** another thing that can be out of date, for the few seconds that it saves.
- **Only some frames in the draft:** the bad frame is always between them.

## Consequences

- A draft shows no fine detail. Sharpening has to be judged on the single frame.
- The small stacks of a day are kept in memory while it is open.
- What is in the draft and in the video has to be the same. Both use the same functions for the place of a frame, its neighbors and the adjustments.
