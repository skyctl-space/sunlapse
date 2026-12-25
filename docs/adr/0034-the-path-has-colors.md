# 34. The path has colors, and the window can explain itself

- Status: Accepted
- Date: 2026-12-24

## Context

The window of [0026](0026-look-first.md) was easier to use than the one before it. Still, those who saw it for the first time asked for a manual: there are many buttons, and nothing tells which of them lead on, which lead back, and which are only for looking.

Until now nothing in the window had a color, so that the color of the pictures can be judged.

## Decision

**Each station has a color,** the same everywhere: on the path, in the line below it, on the buttons and in the help. A button has the color of the station it leads to. The panel and the surroundings of the picture stay neutral.

**The way on and the way back are always in the same place.** The line below the path has *Back* at its left end, what to do now in the middle, and one bright button at its right end. That button leads to the next station; at the end of the path, and whenever something is not in the video yet, it makes the video. So there is one bright button and not two. What will be made is listed only there. *Make it now* is for those who need no more decisions.

**"Show me" explains the station on the screen:** notes that point at the buttons themselves, numbered in the order one uses them. It opens by itself the first time somebody comes to a station, closes with any click, and comes back with the button or `H`.

**Help begins with the way to the video in four pictures.** The first start shows them, too.

*Help in the window* in the settings switches the line and the notes off. Then the button that makes the video is in the path, as before.

## Alternatives considered

- **A manual in the browser only:** it is there, but one has to leave the window and find the button again.
- **A tour that goes from note to note:** one has to click through it before one can begin, and it cannot be read at a glance.
- **Color on everything:** then nothing stands out, and the color of the picture cannot be judged.

## Consequences

- A new button that matters needs a line in `tour.js`. The notes find their buttons on the screen, so a note whose button is not there is left out.
- The colors are never the only sign: each station has its number and its name.
