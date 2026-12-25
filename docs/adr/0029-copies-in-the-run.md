# 29. Copies and files are made in the same run as the video

- Status: Accepted
- Date: 2026-12-24
- Extends: [0015](0015-full-video-and-export.md) and [0025](0025-pictures-for-other-programs.md)

## Context

A copy for a phone could be made only when the video was finished. One had to wait, come back, choose, and wait again. After a frame was left out, all this had to be done once more by hand, and nothing said that a copy was old.

In 0015 we rejected copies in every run, because they would be files that nobody asked for. That holds for copies made with the last choices, not for those that somebody adds to a day.

## Decision

**What is wanted of a day is chosen before the start, on the draft:** as many copies of the video as one likes, each with its size, part, speed and logo, and the pictures as files.

**They belong to the day.** They are in its folder, are made by the same button after the video, and count as out of date when the video or their own choices changed. Then the next run makes them again, in their old place.

**Only those that are out of date are made.** A copy that was taken out and is wanted again in the same way finds its file, if nothing changed meanwhile.

**Taking a copy out of the list deletes nothing.** Its file stays and belongs to nobody. When a folder of pictures is made again, the old one goes to the Trash, and only after the new one is complete: somebody may have put something into it.

**What is wanted is noted in a file of its own** (`extras.json`), not in the session. The window changes it while a run is working on the day.

**Saving somewhere else stays,** as in 0015 and 0025: such a file does not belong to the day, and SunLapse does not follow it.

**One still needs no video any more.** It is made with the adjustments in use, from the stacks if nothing is aligned. This changes 0025, where every picture was one of the video. For one picture that somebody looks at while saving it, what is on the screen is what they want.

## Alternatives considered

- **The same copies for every new day by themselves:** files that nobody asked for. Their choices are offered again, with one click.
- **Making copies from the pictures instead of the video:** no difference was seen, see 0015.

## Consequences

- A day with copies takes longer. The window says how much of it they are.
- A folder of pictures takes gigabytes and is made again when the look changes. This is told before.
