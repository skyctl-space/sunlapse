# 8. ImPPG is run as a separate program; our own crates stay MIT

- Status: Accepted; ImPPG is not run any more, see [0013](0013-own-sharpening-and-colour.md)
- Date: 2026-12-22

## Context

ImPPG sharpens the frames well and its settings files are what users tune. It is licensed under the GPL, version 3. This project and its crates are MIT.

## Decision

ImPPG is started as its own process, with a script, through a `--run-script` option that was added to ImPPG for this. No ImPPG code is linked or copied.

Crates that do what a part of ImPPG does are written from the published methods, not translated from its source.

## Alternatives considered

- **Link ImPPG as a library:** the whole of SunLapse would become GPL.
- **Port ImPPG to Rust:** a translation is a derived work and would be GPL too; possible as a separate GPL crate if somebody wants it.

## Consequences

ImPPG has to be installed in a version that has `--run-script`. New crates can be used in SkyCtl and elsewhere without a licence question.
