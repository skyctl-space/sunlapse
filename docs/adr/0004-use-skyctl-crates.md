# 4. Read and grade stacks with SkyCtl's own crates

- Status: Accepted; amended by [0012](0012-releases.md): the stack code is a copy that is compared with SkyCtl's
- Date: 2026-12-22

## Context

The stacks come from SkyCtl, which already measures their sharpness, noise and patchiness, grades a folder and finds the solar limb.

## Decision

`skyctl-core`, `skyctl-stack` and `skyctl-tracking` are Git dependencies at a release tag.

## Alternatives considered

- **Copy the code:** the two programs would soon disagree on what a bad stack is.
- **Put SunLapse inside the SkyCtl repository:** it runs on another machine, at another time, and would lengthen the checks of every SkyCtl change.
- **Publish the crates on crates.io first:** possible later; a tag is enough now.

## Consequences

The grades are the ones SkyCtl shows. A newer SkyCtl version is taken by changing the tag. sunlapse cannot be published on crates.io while it has Git dependencies; `limb-align` has none and can.
