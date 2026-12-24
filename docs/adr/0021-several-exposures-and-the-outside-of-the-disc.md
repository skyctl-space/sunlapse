# 21. Several exposures for one frame, and the outside of the disc

- Status: Accepted
- Date: 2026-12-23

## Context

Prominences are many times fainter than the Sun's disc, and the part of the Moon in the Earth's shadow is hundreds of times fainter than the part outside. One exposure shows one or the other. SkyCtl can record such a scene in rounds: *+ Prominence* takes the disc and then the prominences with a longer exposure, *HDR lanes* takes up to several exposures of anything. Each round gives one stack for each exposure.

There are two problems, and they are separate. The faint parts need **light**, which the long exposure has. And they need **their own adjustments**: what sharpens the disc makes noise of a prominence, and a brightness that shows a prominence burns out the disc. The second is also true for a day with one exposure.

A pair of 8 December 2026 (disc, and prominences with 8 times the exposure) was the trial. The long exposure halved the noise of the sky. Most of what one sees came from the separate adjustments.

## Decision

**A round is one frame.** The stack with the shortest exposure stands for the round: it is measured, graded, aligned and named, and it has the detail of the disc. The longer ones are added to it when the frames are prepared, before the alignment. Everything after that, from discarding to the export, works as for any other day.

**The exposures are added as linear light.** For each longer one:

1. Its shift is searched on blurred pictures, down to a quarter of a pixel, because the telescope moves between the exposures of a round.
2. How many times brighter it is comes from the pictures themselves, where both have light and neither is overexposed. When the two do not look alike there, the exposure times are used.
3. It counts more the more light it has, and nothing where it comes near its limit, or where SkyCtl painted the disc black. The change goes over several pixels, so there is no seam.

A round that lacks an exposure is a frame all the same. The shifts and factors are written into the prepared file as `HISTORY`.

**The outside of the disc has its own adjustments** (Sun only): brightness, how much the faint parts are lightened, how much of the glow around the disc is taken off, deconvolution and one unsharp mask. The disc's place is known from the alignment. The disc fades out over its own edge and the outside comes up under it. This is a switch, *Outside the disc*: on for a day with a longer exposure, off for the others until it is wanted. *Show* brings only the disc or only the outside to the screen while one adjusts; the video always has both.

**For the Moon and everything else there is no such border.** A shadow has a soft one. There *Lift the dark* brightens the dark parts before the tone curve, for the whole picture.

## Alternatives considered

- **Two sessions, blended at the end.** Two alignments that must agree to a pixel, and every discarded frame twice.
- **Blending the finished pictures** with a mask, as one does by hand. The sharpening would then work on overexposed discs and leave marks at their edges, and the brightness would jump at the mask.
- **Exposure times alone for the factor.** Right to a few percent only when the sky does not change; a thin cloud makes a ring at the limb.

## Consequences

- The recordings have to come from SkyCtl: its folders and `session.json` tell which stacks belong together.
- A frame with the shortest exposure missing is left out, because nothing else has the disc.
- Totality of the Sun still cannot be aligned, because there is no edge of the Sun (ADR 0020).
- The trial for the Moon used three exposures that were derived from one real stack. An eclipse, or a Moon recorded with *HDR lanes*, has not been tried yet.
- With that trial came a fix for a Moon that is much larger than the picture. In front of its glow, noise was taken for an edge, and no frame of 17 December was usable. Now all are. A short piece of the edge still says little about the place along it: in the trial, frames were up to about 3 pixels off.
