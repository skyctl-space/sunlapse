# 19. PixInsight can color the frames, for those who have it

- Status: Accepted
- Date: 2026-12-23

Revises [0013](0013-own-sharpening-and-color.md), which left PixInsight out altogether, and takes up the way of running it from [0005](0005-own-pixinsight-instance.md).

## Context

Our color is three curves and local contrast. That is enough for most videos, and it follows the hand. PixInsight has a hundred processes more, and some people have made theirs over years. For them it was a loss that a process icon could only be imported as far as we have the same steps.

## Decision

*Color with* in the *Color* tab has three choices:

- **SunLapse**, as before, and where every new user begins. PixInsight is not needed for anything.
- **PixInsight:** a process icon gets the sharpened gray frame and makes the color. An icon made from the history of a gray frame fits here.
- **Both:** the icon gets the frame in our color.

**The icon belongs to the color settings.** The `.xpsm` file is copied beside them, under a name that comes from its content. So it has a version like every other change, a new day starts with it, and only what depends on it is made again. If you change the file later, choose it again.

**It is seen on one frame at a time.** PixInsight takes about ten seconds to start and two for a frame, which is too slow to follow a slider. The window therefore shows the frame as the icon will get it, says so, and has *Try on this frame*.

**An instance of our own** does the work, unattended, in a slot far from those of windows that were opened by hand. A PixInsight that is open is not touched. The frames are made while it works, a few ahead, as 16-bit files that are removed as soon as they are used.

***Open in PixInsight*** is the one thing that goes to the user's own window: it opens the frame there, to make the icon on. The steps for making one from the history are in the panel, because they are not easy to find in PixInsight.

## Alternatives considered

- **Importing more kinds of steps:** always behind, and never the same result.
- **A script of PixInsight instead of an icon:** more possibilities, but few people write one, and a script from somebody else can do anything to one's files.
- **The aligned frame, for sharpening there too:** possible later in the same way. Nobody asked for it, and the sharpening of the two did not differ visibly.

## Consequences

- A day of 380 frames takes about 15 minutes to color instead of one.
- Steps that need a mask or a second picture do not work, because the frame comes alone. An icon made on a gray frame often has *ConvertToRGBColor*, which fails on a color one, and the other way round; the message then says what to choose.
- It was tried on a Mac with PixInsight 1.9 and an icon of four steps. **It was not tried on Windows,** where only the starting of it is different.
