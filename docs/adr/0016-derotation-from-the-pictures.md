# 16. The turning of the field is measured in the pictures

- Status: Accepted
- Date: 2026-12-23

## Context

At an alt-azimuth mount the camera keeps its side up while the sky turns behind it. Over a day the Sun turns in the picture, by more than 100 degrees around midsummer at middle latitudes. Aligning on the limb does not see this.

The angle follows from the place, the time and the way the camera sits. The stacks do not say where they were taken or what mount was used, and cameras are turned by hand.

## Decision

**The angle is measured,** by comparing the discs with each other. It needs nothing from the user, and covers every reason for turning.

**Discs are compared as spheres.** The Sun turns too, by half a degree an hour around its own axis. In flat pictures this is confused with a turning of the field when the features are on one side. Both are fitted together: turning around the line of sight is the field's, turning around an axis in the picture is the Sun's.

**Frames are compared across the day,** not only with their neighbors, so that small errors do not add up. The angles are then smoothed, without the frames that do not fit.

**It is done by itself when the whole disc is in the picture and the field turned by a degree or more.** It can be switched off, or on for less. Days that show only a part of the disc are left alone, and their files stay valid (since [ADR 0033](0033-the-field-is-measured-on-parts-of-the-disc.md) they are measured too, but not turned back).

**Aligning and turning are one resampling,** from the stack to the aligned picture, around the disc's middle. The picture is a square around the disc. The first frame keeps its position.

## Alternatives considered

- **Calculating it from the place and the time:** exact when both are right, and wrong by a lot when one is not. It would need a setting that most people do not need. It can still be added, to bring north to the top.
- **Features of the limb only:** prominences are few, and not every filter shows them.

## Consequences

There was no recording from such a mount to try it on. `cargo run --release -p sunlapse-core --example altaz` makes a day of artificial stacks with known angles: rotation of the Sun, features that change, seeing, wandering, a cloud. On that day the field turns by 113 degrees and the worst error is 0.14 degrees. **How well it does on real recordings is not known yet.**

A white-light day with a few spots on one side is measured less well (0.3 degrees in the tests), and a day without any features not at all; it is then left as recorded.

When the whole disc is visible, the guess from the picture whether the stacking tiles left a band is not used: the Sun's own structure moving over that place looked the same. SkyCtl's own measurement of the band still counts.
