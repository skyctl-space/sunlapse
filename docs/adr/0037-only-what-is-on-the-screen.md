# 37. While one looks closer, only what is on the screen is adjusted

- Status: Accepted
- Date: 2026-12-25
- Extends: [0014](0014-adjust-live-and-first.md) and [0026](0026-look-first.md)

## Context

While a slider moves, the window shows a small picture, which follows the hand. Someone who looks closer does so to judge fine detail, and the small picture has none: it became blurred until the slider was let go.

All steps for a whole frame of 1732 × 1355 pixels take about 0.15 s on a Mac with an M4. That is too slow to follow a hand, and larger frames take longer.

## Decision

**While one looks closer, only what is on the screen is made,** with every pixel. The rest of the picture follows when the hand is still.

| On an M4 | Time for a picture |
|---|---|
| The whole frame | 145 ms |
| Every pixel, 984 × 680 on the screen | 51 ms |
| Twice as close, 492 × 340 | 22 ms |

**It looks as it will in the whole picture:**

- 64 pixels around it are made with it, or more with wide unsharp masks, because they have an effect on what is seen.
- The light around the disc and the noise are measured in the whole picture.
- It starts with a block of the JPEG, so both lose the same and the grain does not flicker.

The difference in a real frame is 0.2 of 255 on average. In single pixels it is up to 18, mostly from the JPEG at the edge of the part. Wavelets measure the noise in the part alone, and differ a little more.

**Where it does not help, the small picture is used as before:** when one sees the whole picture, when levels are normalized, which depends on the darkest and the brightest pixel of all, and on a computer that needs more than a quarter of a second for the part.

**The draft waits while an adjustment moves.** It would take the processor away, and another one is wanted afterwards anyway.

**Added on 2026-12-26: nor does the rest of the picture stand in the way.** On a Surface the next adjustment became slow while the rest was still being made for the one before. Now:

- The rest is made after 0.9 s without a change, or at once when one moves the picture or looks from further away.
- When an adjustment moves again, a whole picture that is still being made is given up after the step it is at.
- A new part waits for the frame that is in use, and does not read it from the disk again.

| One adjustment of the part, with two threads of an M4 | Before | Now |
|---|---|---|
| Nothing else is made | 80 ms | 80 ms |
| While a whole picture is made | 302 ms | 132 ms |
| While three are made | 326 to 489 ms | 128 ms |

## Alternatives considered

- **The graphics card.** We tried the slowest step, the deconvolution, with Metal on the same Mac. It took 25 to 51 ms for a whole frame instead of 84. That is two to three times as fast, but for one step of several. It would need every step a second time, a way without it, and tests on many cards, and the results would differ slightly from those of the processor. The part on the screen gains more and needs none of that. It can be looked at again if making the whole video becomes what people wait for.
- **An area that one draws, as in ImPPG.** It is one more thing to do, and what one wants to see is on the screen already. The code takes any area, so it can be added.

## Consequences

- The closer one looks, the quicker it is.
- The part is made from the frame that is there with every pixel. Until that has arrived, the small picture is shown.
