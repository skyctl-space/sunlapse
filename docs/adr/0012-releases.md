# 12. Installers for Mac and Windows, unsigned, with ffmpeg inside

- Status: Accepted; ImPPG and PixInsight are not needed any more, see [0013](0013-own-sharpening-and-color.md); Linux came with [0041](0041-linux.md)
- Date: 2026-12-23

## Context

SunLapse could only be used by building it, on a Mac, with a settings file written by hand. Others should be able to install it.

## Decision

- A tag `v*` builds a disk image for Macs with Apple silicon and an installer for Windows on GitHub's machines, and puts them into a **draft** release with their checksums. Somebody looks at it and publishes it.
- The Mac apps have an ad-hoc signature and are not notarised. The installation guide tells how to open them.
- ffmpeg is inside, as a separate program with its licence beside it. `scripts/fetch-ffmpeg.sh` takes it from PyPI, by a fixed address and checksum. An ffmpeg named in the settings is used instead.
- ImPPG and PixInsight are not inside. The window tells what is missing and what to do.
- A development build has no ffmpeg inside and looks for an installed one.
- `sunlapse-stacks` is a copy of the parts of `skyctl-stack` that are needed, because that crate also has a server that only builds on Unix. A test on Mac and Linux compares both, so the reasons of ADR 0004 still hold.

## Alternatives considered

- **Sign and notarise:** needs a paid Apple account and a Windows certificate. It can be added to the workflow without other changes.
- **No signature at all on the Mac:** Apple silicon refuses to run it, and the message says that the app is damaged.
- **Let people install ffmpeg:** one more step before the first video, and the usual sources differ in what they support.
- **Bundle ImPPG:** the version that is needed is not released yet.

## Consequences

The first start needs one more step on both systems. The installers are about 30 MB each, most of it ffmpeg, and whoever publishes them also distributes ffmpeg under the GPL, so the notice about its source has to stay. The Windows version is only as good as its automatic tests until somebody has used it with ImPPG and PixInsight.
