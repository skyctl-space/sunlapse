# 32. Everything recorded on a date is a day of its own

- Status: Accepted
- Date: 2026-12-24
- Extends: [0020](0020-moon-planets-eclipses-and-color.md)

## Context

A date was one day in the list, and it was the Sun. On 24 December we recorded Jupiter in the night and the Sun in the morning, and only the Sun was there. The planet could be opened as a folder of pictures, by those who knew that. On the command line, `--target jupiter` opened the Sun if that date had been opened before, because both had the same folder.

## Decision

**Each target that SkyCtl recorded on a date is in the list by itself,** with what it shows and its times. The first word of its folder tells what it is: the Sun, the Moon or a planet. Folders with other names, such as darks and test pictures, are not listed, nor is a single stack of anything but the Sun. They can still be opened as a folder.

**The Sun is called like the date, as before,** with the camera that has the most stacks. Everything else has a name with what it shows: `2026-12-24 Jupiter`, and with the camera if there are two of a kind: `2026-12-22 Sun ASI533MC-Pro`. This is also the name of its folder, of its video, and what one types on the command line.

**What was opened keeps its name.** A session is found by the date and the folder of its stacks, not by the name we would give today. So nothing appears twice, also when the stacks are on another drive now or were opened as a folder of pictures.

`--target` opens the session of that target.

## Alternatives considered

- **One day with a choice of targets inside:** they share nothing but the date, not the look, the crop or the video.
- **The name of SkyCtl's folder as it is:** `sun_ha_Apollo-M-MINI-2_Lunt-3x-Celestron-Barlow` is long, and one looks for the Sun or Jupiter.

## Consequences

- Dates without the Sun are in the list now, too. On our recordings it has 19 days instead of 11.
- Short tests are in the list as well if they have the name of a target.
