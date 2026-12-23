# 13. Sharpen and colour with crates of our own

- Status: Accepted
- Date: 2026-12-23

Supersedes [0005](0005-own-pixinsight-instance.md), and of [0008](0008-imppg-as-a-separate-program.md) the part about running ImPPG. Its rule about the licence stays.

## Context

Making a video needed ImPPG in a version that has to be built by hand, and PixInsight, which is paid, for any colour but one. Both had to be started for every change, so seeing one took from a few seconds to half a minute, and most of the work in the code was about talking to them.

What is used of them is small: a deconvolution, unsharp masks and a tone curve; two local contrasts and three curves.

## Decision

Three crates do this now:

- `stack-sharpen`: Lucy-Richardson deconvolution and unsharp masks, also with another amount for the dark part. It knows nothing about files or this project.
- `tone-curves`: curves, histograms and local contrast (contrast-limited histogram equalisation in a round neighbourhood). The same.
- `sunlapse-develop`: the settings of both, how they are saved, and the picture they make. It keeps the result of every step, so a changed curve does not wait for the deconvolution.

**The settings mean the same as in ImPPG and PixInsight.** Files of both are read, and what cannot be taken over is told. So a look that somebody has found stays theirs.

The crates are written from the published methods, ImPPG's manual, and by comparing results: small test pictures went through ImPPG, finished frames of both programs were at hand, and the formulas were fitted to them. ImPPG's source was not read for it.

## Alternatives considered

- **A crate that is a translation of ImPPG:** it would be GPL ([0008](0008-imppg-as-a-separate-program.md)).
- **Keeping both programs as an option:** two ways to get almost the same picture, and all the code that starts them.
- **Calculating on the graphics processor:** a curve takes 50 ms and a deconvolution 200 ms for a frame of 2.3 megapixels, which follows the hand.

## Consequences

SunLapse needs nothing else to be installed.

Measured on five frames of 2026-12-22 (1660 x 1405 pixels) with the settings of that day, as the difference in levels of 255:

| | Mean | Largest, of 99.9 % |
|---|---|---|
| Sharpening, against ImPPG | 0.03 | 0.7 |
| Colour, against PixInsight, green | 0.68 | 4 |

Red and blue differ by 1.6 on average, because PixInsight saved its JPEG files with half the colour resolution. Sharpening takes 0.4 to 0.7 seconds for a frame instead of 1.8, colour 0.15 to 0.3 instead of 2.3.

Two things are not the same on purpose. The outermost pixels are treated as if the edge went on. *Prevent ringing* leaves fully white pixels out of the deconvolution, which avoided the dark rims better in a test with a made-up picture.

Other processes of PixInsight are not there. Whoever needs them can use the aligned or sharpened files.
