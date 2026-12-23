# 7. Align on the limb with one radius for the whole session

- Status: Accepted; ImPPG's alignment is no longer an option, see [0013](0013-own-sharpening-and-colour.md)
- Date: 2026-12-22

## Context

Only a part of the disc is in the picture. On a short arc, the radius and the distance to the centre can hardly be told apart, so a circle fitted to each frame by itself moves with the noise.

ImPPG's limb alignment was used first. On 385 frames of 2026-12-22 it jumped by up to 11 pixels between neighbouring frames.

## Decision

A crate of our own, `limb-align`, finds the limb in every frame to a fraction of a pixel. The session's median radius is then imposed on every frame, and only the centre is fitted. The frames are moved with Lanczos resampling and cut to the part they all share.

It is an original implementation (see [0008](0008-imppg-as-a-separate-program.md)) and has no dependencies. ImPPG's alignment is still available with `aligner = "imppg"`.

## Alternatives considered

- **ImPPG's alignment, smoothed afterwards:** its result is a set of already cropped files.
- **Correlation of the surface:** precise from frame to frame, but the Sun rotates; the surface moved by more than 60 pixels in this session, and the disc would drift with it.

## Consequences

Measured on the same day, as the change between neighbouring frames in pixels:

| | ImPPG | limb-align |
|---|---|---|
| Limb centre, standard deviation over the day (x / y) | 3.06 / 1.79 | 0.35 / 0.42 |
| Surface detail, largest jump (x / y) | 11.7 / 8.8 | 3.8 / 2.9 |
| Surface detail, median (x / y) | 0.60 / 0.45 | 0.47 / 0.37 |
| Common picture | 1592 x 1285 | 1660 x 1405 |

A frame whose limb is not found cannot be aligned and is discarded. This is measured on one day with one telescope.
