# 38. The slow filters work on several pixels at once

- Status: Accepted
- Date: 2026-12-25

## Context

Sharpening and taking out noise were most of the time that a video takes. The loops were plain Rust, which the compiler turned into vector instructions only in part. On Windows it may only use what every x86-64 processor has (SSE2, 4 values at once), though nearly all of the last ten years have AVX2 and FMA (8 values).

## Decision

**A small crate, `pixel-lanes`, runs a loop with the widest vectors there are:** NEON on ARM, AVX2 with FMA where the processor has them, otherwise SSE2. It asks the processor while the program runs, so one installer is right for all. A loop is written once. The unsafe code is in this crate alone.

**The filters go through a picture so that the data stays in the processor's cache:**

- The deconvolution makes all steps of an iteration row by row, and does not go through the whole picture for each.
- Taking out noise works on tiles, and looks at each pair of places once, for both.

| Time for one frame | Before | Now | |
|---|---|---|---|
| Sharpening, Surface with an i5-7200U (2017) | 552 ms | 181 ms | 3.1 × |
| Less grain, the same | 800 ms | 176 ms | 4.5 × |
| Wavelets, the same | 64 ms | 52 ms | 1.2 × |
| Sharpening, one thread of an M4 | 273 ms | 148 ms | 1.8 × |
| Less grain, the same | 291 ms | 176 ms | 1.7 × |

A real day of 443 frames of 1732 × 1355 pixels, from the sharpening to the video, takes 155 s instead of 348 on the M4. A part of that is [the encoder](0039-the-macs-own-encoder.md).

**The results are the same as before, to rounding.** With the same input, the deconvolution differs by at most 0.00002 of the full light, 0.00006 with wide kernels. The noise filter, told the same noise, is within 0.00001 of one that is calculated exactly.

In a finished day more than that can be seen in the numbers: up to 15 of 255 in single pixels, and 2 % of the values are not equal. This is not from the vectors. The noise is measured in the calmest tiles, and another last digit can choose another tile, which changes the noise by 0.02 %. A pixel that is like hardly any other near it then may or may not be averaged with one. The filter of beta 9 does the same, as often and as much, when only the last digit of its input is changed.

## Alternatives considered

- **Apple's Accelerate.** Its convolutions took 59 ms where these loops take less than 40, because every step goes through the whole picture. It would also be for the Mac only.
- **The graphics card:** see [ADR 0037](0037-only-what-is-on-the-screen.md).
- **An installer for new processors.** People would have to know which one they have.
- **`std::simd`** is not in stable Rust.

## Consequences

- `stack-sharpen`, `wavelet-layers` and `stack-denoise` need `pixel-lanes`, which needs nothing.
- Speed depends on what the compiler puts inline. The crate's documentation tells what to avoid.
- AVX2 was tested for its results on a Mac, which translates it, and for its speed on the Surface.
