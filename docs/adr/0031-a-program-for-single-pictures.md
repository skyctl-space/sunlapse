# 31. Pictures are opened with the program one likes, and FITS files begin at the bottom

- Status: Accepted
- Date: 2026-12-24
- Changes: [0025](0025-pictures-for-other-programs.md) in the order of the rows, and in opening only with PixInsight

## Context

*Open in PixInsight* is of no use to those who work with [Siril](https://siril.org) or something else. When we tried our files in Siril, two more things came out.

**It showed our FITS files upside down,** which is a mirrored Sun. They began with the top row and said so (`ROWORDER= 'TOP-DOWN'`). Siril takes the first row for the bottom one whatever the file says.

**It crashed when it was started with a file** (1.4.6 on a Mac), although its manual describes that. Opened through macOS, it works.

## Decision

**A setting names the program that a single picture is opened with.** Without it, it is PixInsight if that is there, or else Siril. Any other program can be chosen. The buttons have its name. If the chosen one is gone, none is opened instead.

**It is another setting than PixInsight for the color** ([0019](0019-pixinsight-for-those-who-have-it.md)). A process icon can only be run by PixInsight, and making one still begins there. So one can color with PixInsight and open pictures in Siril.

**FITS files for other programs begin with the bottom row and say so** (`ROWORDER= 'BOTTOM-UP'`). This is what most programs for FITS assume, and SkyCtl writes its stacks like that, too. TIFF, PNG and JPEG have no such question.

**On a Mac a picture is opened through the system,** never by starting the program with it.

## How it was checked

The same frame as FITS in both orders, and as TIFF:

| | from the top | from the bottom | TIFF |
|---|---|---|---|
| Siril 1.4.6 | upside down | right | right |
| PixInsight 1.9.6 | right | right | |

Siril opened a file through macOS both when it was running already and when it was not.

## Alternatives considered

- **Another order for each program:** a folder of files is often used in more than one.
- **The program that the system opens FITS files with:** many people have none, or a small viewer.

## Consequences

- FITS files that beta 6 exported are upside down in Siril. They have to be made again, or mirrored there from top to bottom.
- A program that takes the first row for the top one and does not look for the word now shows them upside down. We know of none in use.
- On Windows Siril is started with the file, as its manual says. This was not tried.
