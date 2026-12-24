# 22. Sharper planets: colors laid on each other, less noise, wavelets, and the color a planet has

- Status: Accepted
- Date: 2026-12-24
- Revises: [0020](0020-moon-planets-eclipses-and-color.md), which left the colors where the air put them and guessed the white balance of planets

## Context

A stack of 40 frames of Jupiter, with the shadow of a moon on it, came out soft, with an orange rim on one side and a blue one on the other. The usual programs for planets answer this with steps that SunLapse did not have. On this stack each was tried with what was there before:

- Red lay 2.0 pixels and blue 2.7 pixels beside green.
- Deconvolution with the usual settings (sigma 1.6) did next to nothing: the blur was about 4.5 pixels wide. With that sigma it works, but more than about 30 iterations drew fine lines beside the belts that are not on Jupiter.
- The white balance brought green to the middle of red and blue, which is no planet's color.

## Decision

**Three crates of their own,** `color-align`, `stack-denoise` and `wavelet-layers`, which know nothing about files or this project. They were written from the published methods, as ADR 0013 asks.

**Red and blue are laid on green.** Each frame's shift is measured in the stack itself, by least squares (Lucas and Kanade 1981), while the two colors may differ in brightness. It is applied together with the frame's own move in the alignment, so that nothing is resampled twice. A color that does not show what green shows, as blue behind an H-alpha filter, stays where it is. A switch in *Frames* leaves the colors as recorded.

**Noise is taken out before anything is sharpened,** with non-local means (Buades, Coll and Morel 2005). The brightness decides which places are alike, for all three colors together. The strength of the noise is measured in each picture.

**Wavelet layers come after the deconvolution.** Six layers of the à trous transform, for details from 1 to 32 pixels, each with a strength and a noise limit. *Protect the edge* keeps what is darker than the darkest sky nearby, and most of what is brighter than the brightest place nearby, from appearing at the edge of a disc.

**A planet gets the color it has.** Its name is looked for in the header, the folders and the file names. The white balance then gives the whole disc the planet's published reflectivity in red, green and blue (Mallama, Krobusek and Pavlov 2017, table 7). It is raised to 1 / 2.2, because the values of a stack are shown on the screen as they are. The light of the sky is taken off each color first, so the sky is black.

**A new day of a planet begins with these,** and the widths follow the size of the planet in the picture. It takes over the adjustments of an earlier day only if the planet there was about as large.

## How it was checked

- After the move, less than a hundredth of a pixel was left between the colors of the Jupiter stack. On 94 stacks of Saturn the shift grew steadily from 0.4 to 0.7 pixels while the planet went down, as it should.
- The white balance from Jupiter's published color and the one from Saturn's agree within 0.5 % in red and 7 % in blue against green, on two nights.
- Noise of three known strengths was added to a clean version of the Jupiter stack, and the sharpened result compared with the one without noise. Non-local means made the difference 7 to 20 % smaller. The noise limit of the layers mostly made it larger: it also takes detail. So the limit is low from the start. The clean version came from the same denoiser, which favors it.

## Alternatives considered

- **Wavelets alone.** Belts and the shadow get dark and wide before they get sharp. A deconvolution as wide as the blur does more for the edges, and then the layers need half the strength.
- **Moving the colors by the height of the planet.** The formula needs the place, the time, the filters and how the camera is turned. The picture has the answer.
- **White balance from the Sun or a star.** Better where there is one. Nobody records one for a timelapse.

## Consequences

- Days made before keep their adjustments and files. Their colors are measured when their pictures are read again.
- The Moon and the Sun in color also get their colors laid on each other. That was not tried on real stacks yet.
- **Not done yet:** taking the rotation out of planets, and averaging a frame with its neighbours after that. This is the next step for less noise: it would allow stronger layers.
