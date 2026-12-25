# 27. A look to start with, and five sliders over it

- Status: Accepted
- Date: 2026-12-24
- Extends: [0013](0013-own-sharpening-and-color.md) and [0014](0014-adjust-live-and-first.md)

## Context

*Sharpening* and *Color* have dozens of numbers. Somebody who knows deconvolution wants all of them. Everybody else wants the picture crisper, less grainy, brighter, or the prominences stronger, and does not know which number that is.

## Decision

**One begins with a look, chosen from pictures of the own day.** For a gray Sun: as last time, H-alpha orange, red, gold, calcium blue, gray. For planets and pictures in color: as last time, natural, softer, crisper, more color. If a process icon of PixInsight is known, there is one with it.

**Five sliders change it:** detail, grain, brightness, prominences, and how strong the color is. In their middle they give back the look exactly as it was. They change the ordinary adjustments and add nothing that those do not have, so a video, an exported settings file and the command line need to know nothing about them.

**A slider that would do nothing on a day is not shown:** no prominences without an edge of the Sun, no brightness and color when only PixInsight makes the color.

**All single numbers are behind *All settings*.** When one of them was changed, the look is called *Own settings*, and the sliders start again from their middle with it as their base. They never take away what somebody set by hand.

**The day remembers the look and the sliders,** and the finished numbers. If both do not go together any more, for example after the settings were changed on the command line, the numbers count.

**Every look that a video was made with can be used again.** This replaces the list of numbered versions in the window; the versions are still there and on the command line.

## Alternatives considered

- **Sliders that are saved instead of the numbers:** when we change what a slider does, old days would change with it.
- **An automatic look for each day:** what is right is a matter of taste, and the last day is the better guess.
- **Separate windows for beginners and experts:** one would have to know which of them one is.

## Consequences

- *Detail* on the Sun with a very sharp base can go too far. This is limited, but one still has to look.
- What a slider does is a judgement of ours, tried on the Sun and on Jupiter. It can be changed without harm to finished days.
