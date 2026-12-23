# 5. PixInsight runs in an instance of our own

- Status: Superseded by [0013](0013-own-sharpening-and-colour.md)
- Date: 2026-12-22

## Context

The final look is made in PixInsight and saved as a process icon. PixInsight has no batch mode without its window, and process icons are not available to a script given with `-r` at start.

## Decision

sunlapse starts its own instance in a high application slot (201 to 215) with the icon file, sends it a script with `-x`, follows the script's log and ends the instance with `--terminate`.

If PixInsight is not installed, or no icon file was given, a built-in colouring is used so that there is still a video.

## Alternatives considered

- **Use the PixInsight that is already open:** it may be in the middle of other work, and would be blocked for minutes.
- **Turn the process container into script source:** a second copy of the look, which has to be exported again after every change.

## Consequences

A PixInsight that is open is not disturbed. Each run has to wait for an instance to start. PixInsight keeps separate settings for every slot, so ours has the default ones: the script states everything that matters, such as the order of the rows, by itself.

The icons are loaded by PixInsight's own event loop, which stands still while a script runs. A script that finds no icons therefore ends at once and is sent again.
