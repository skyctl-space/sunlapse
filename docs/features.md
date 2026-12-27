# What SunLapse can do

Every feature, and where you find it. *Frames → All settings for frames* means: go to the station *Frames*, and open *All settings for frames* at the bottom of the panel on the right.

## For each kind of picture

SunLapse guesses from the names of your files what they show. If it is wrong, change *Pictures of* in *Frames → All settings for frames*.

| | Sun | Moon | Planets |
|---|---|---|---|
| Aligned on | its edge; in an eclipse, the part of it that is left | the bright part of its edge | the outline, with rings or a phase |
| Only a part of it in the picture | yes | yes | no, the whole planet |
| A bad frame is found by comparing it with | the whole day; in an eclipse, the frames around it | the frames around it, so a lunar eclipse stays in | the whole night |
| Turned after the meridian flip | yes | yes | yes |
| Field rotation turned back | yes, with the whole disc in the picture | no | no |
| Colors that the air pulled apart | laid on each other | laid on each other | laid on each other |
| White balance by itself | gray | gray | the planet's published color |
| Averaged with the pictures before and after | no, you want to see what changes | no | yes; for Jupiter and Mars with their rotation taken out |
| Several exposures in one frame | disc and prominences | two or more, also in an eclipse | not tried |
| Faint parts on their own | *Outside the disc*, *Prominences* | *Lift the dark* | *Lift the dark* |
| Looks to start with | H-alpha orange, red, gold, calcium blue, gray | natural, softer, crisper, more color | natural, softer, crisper, more color |
| Stacks from SER videos (Mac, Linux) | yes | yes | yes |
| Measuring | yes | yes | no |
| Earth for scale | yes | no | no |
| Video, copies, files for other programs | yes | yes | yes |

The looks are for monochrome pictures of the Sun. In color, the Sun has the same ones as the Moon and the planets. *More color* is only there for pictures in color.

**How well tried is it?** The Sun has been used the most, by far. Planets were tried on Jupiter and Saturn, the Moon on one evening, an eclipse of the Sun on the one of 14 October 2023. Eclipses of the Moon and the field rotation were only tried on artificial pictures.

## Your pictures

| Feature | Where | Since |
|---|---|---|
| Days that SkyCtl recorded, found by themselves on every connected drive | the list of days | 0.1 |
| A folder of FITS, TIFF or PNG stacks from any other program | *Open a folder of pictures or videos…* | beta 2 |
| Single raw frames of a color camera get their colors | by itself, if the header names the pattern | beta 8 |
| A folder of SER videos: look first, then stack only what you keep | *Open a folder of pictures or videos…* | beta 5 |
| Order by the time in the file or in its name, by name, or by the date | *Frames → All settings for frames → Sorted by* | beta 2 |
| Several exposures put together to one frame | by itself, for recordings of SkyCtl | beta 5 |
| Frames of different sizes in one day | by itself; *Take back* uses the small ones, too | beta 5 |
| Copies of SkyCtl's data on another drive | *Settings → Add a folder…* | beta 5 |
| Pictures that came in since | *Take them in*, or open the day again | 0.1 |
| Remove a day; your recordings stay | the bin beside it in the list | beta 14 |

[Which files work](guide.md#stacks-of-other-programs) · [Several exposures](guide.md#several-exposures)

## Stacking videos

On a Mac and on Linux. The station *Stacks* is there for days from videos.

| Feature | Where | Since |
|---|---|---|
| A rough picture of every video in seconds | by itself | beta 7 |
| How many of a video's pictures are put together | *Stacks* | beta 5 |
| The whole picture, or small patches that are aligned on their own | *Stacks → All 12 ways* | beta 5 |
| The best way for your night, measured | *Stacks → All 12 ways → Find out which is best* | beta 5 |
| A trial stack of the video on the screen | *Stacks → Stack each video I stop at*, or *Stack this video* on the picture | beta 7 |
| The same videos stacked in another way, as a second day | *Frames → All settings for frames → Stack the videos again…* | beta 5 |
| A dark from SkyCtl's folder | by itself, if one fits exactly | beta 5 |

[Stacks from videos](guide.md#stacks-from-videos) · [How it works](how-it-works.md#stacking-videos)

## Choosing frames

| Feature | Where | Since |
|---|---|---|
| Dark, dim and patchy frames are left out, each with its reason | *Frames* | 0.1 |
| Soft and grainy frames are marked, for you to decide | *Frames*; `N` goes to the next one | 0.1 |
| Leave out a frame, or a stretch of time | `X`; drag with Shift on the line of the day | 0.1 |
| See how sharp every frame is | the line of the day | 0.1 |
| Frames left out because the mount was bumped, and the picture that this gains | *Frames*; *Align again for … more picture* | 0.1 |
| Sharpest, typical and poorest frame | `S`, or *Look → Check it on* | beta 7 |
| Find faint tiles and smudges | `C`, or the menu at the top right of the picture | 0.1 |
| Undo | Cmd + Z, Ctrl + Z on Windows and Linux | 0.1 |

[Frames](guide.md#frames)

## Aligning and turning

These are done by themselves. *Frames → What SunLapse worked out* tells what was found.

| Feature | Where to change it | Since |
|---|---|---|
| Aligned to a fraction of a pixel, and cropped to what all frames share | *Frames → All settings for frames → Pictures of* | 0.1 |
| The meridian flip is found in the pictures | on the command line, `--orient` and `--rotate-after` | 0.1 |
| **Field rotation** of an alt-azimuth mount turned back | *Frames → All settings for frames → Let it turn, as recorded* or *Turn every frame back*. The button is there when the field turned by a degree or more and the whole disc is in the picture. On the command line, `--derotate` | beta 1 |
| **Rotation of Jupiter and Mars** taken out while averaging | *Frames → All settings for frames → Average with neighbors* | beta 5 |
| Red and blue laid on green | *Frames → All settings for frames → Leave them as recorded* or *Lay them on each other* | beta 5 |
| A small Sun or Moon in a large sky is framed | *Frames → All settings for frames → Use the whole pictures* | beta 8 |
| Even brightness through the day | by itself | 0.1 |

[Alt-azimuth mounts](guide.md#alt-azimuth-mounts) · [How it works](how-it-works.md#aligning)

## The look

Five sliders in *Look* change everything that most days need. The rest is in *Look → All settings for the look*.

| Feature | Where | Since |
|---|---|---|
| Looks to start with, shown on your own day | *Look → Start with a look* | beta 7 |
| Sliders: Prominences, Detail, Less grain, Brightness, Color | *Look* | beta 7 |
| Noise reduction | *Noise* | beta 5 |
| Deconvolution, without rings around white places | *Deconvolution* | beta 1 |
| Wavelets in six sizes, each with a strength and a noise limit | *Wavelets* | beta 5 |
| Unsharp masks, one after the other, each also with another amount in the dark | *Unsharp masks* | beta 1 |
| Tone curve | *Tone curve* | beta 1 |
| Sharpening and brightness of their own for the prominences and the sky | *Outside the disc* | beta 5 |
| Shadows of an eclipse or of the Moon | *Tone curve → Lift the dark* | beta 5 |
| White balance, black sky, saturation | *White balance*, *Black sky*, *Saturation* | beta 3 |
| Curves for red, green, blue, all three, and the saturation | *Color curves* | beta 1 |
| Local contrast, in several sizes | *Local contrast* | beta 1 |
| A process icon of PixInsight makes the color, or goes on from it | *Color it with your own PixInsight process…* | beta 3 |
| Settings files: save them, take them over, also from ImPPG | *Show the file*, *Import…* | beta 1 |
| Compare with the video, side by side with a line to drag | *Old*, *Split*, *New* on the picture; hold `B` | 0.1 |
| The look of an earlier video | *Look → Earlier looks* | 0.1 |
| Every pixel while you adjust, only where you look | *Closer*, `Z`, or a double click | beta 9 |

[Look](guide.md#look) · [How it works](how-it-works.md#sharpening)

## Video and copies

| Feature | Where | Since |
|---|---|---|
| The full video: every frame, every pixel, HEVC with 10 bits | *Make the video* | 0.1 |
| How fast the day goes by, 1 to 60 frames a second | *Video → Speed*, and one of its own for each copy | beta 4 |
| Copies for a phone (1080 × 1920), a post (1080 × 1350), square (1080 × 1080), wide (1920 × 1080), 4K (3840 × 2160), or any size | *Video → Make copies, too* | beta 1 |
| Choose the part of the picture, and zoom | drag the bright frame on the picture | beta 1 |
| Your logo, with any size, place and opacity | *My logo on it* | beta 1 |
| A GIF that fits the megabytes you allow | *Video → GIF* | beta 9 |
| A web page with a line of the day to drag through, for your own site | *Video → Web page* | beta 13 |
| Its times as recorded, in UTC, in any time zone, or in the visitor's | *Web page → Times* | beta 13 |
| Everything in one run, and later only what changed | *Update the video* | beta 7 |

[Video and copies](guide.md#video-and-copies)

## Files for other programs

| Feature | Where | Since |
|---|---|---|
| All frames as files: aligned and linear, sharpened, or finished | *Video → All … frames as files* | beta 6 |
| FITS with 32 bits and all headers, or TIFF with 16 bits; finished ones also PNG or JPEG | the same | beta 6 |
| One frame, opened in PixInsight, Siril or a program of your choice | *Frame to …* on the picture; no video is needed | beta 7 |
| Which program that is | *Settings → Open pictures with* | beta 7 |

[Pictures for PixInsight and other programs](guide.md#pictures-for-pixinsight-and-other-programs)

## Measuring

For the Sun and the Moon: *Measure* on the picture, or `M`, in *Look* and *Finished*. All of it since beta 7.

| Feature | Where |
|---|---|
| The Earth for scale, alone, with the Moon, or with the Moon at its distance; only on the Sun | *Earth for scale* |
| Height of a prominence | *Height* |
| Length along the surface or straight across, and of a filament | *Distance*, *Path* |
| Area of a spot, in millionths of the visible half of the Sun and in Earths; on the Moon in km² | *Area* |
| Latitude and longitude, a grid, arrows to north and east | *Place*, *Grid*, *Arrows*, after *Set north…* |
| Circles of height, a scale bar, the time | *Heights*, *Scale*, *Time* |
| Cover the disc in black, as in a telescope for the corona | *More* |
| All of it on a copy, a finished picture or a single frame | *With the measurements* |

[Measuring](guide.md#measuring)

## Around it

| Feature | Where | Since |
|---|---|---|
| What to do now, and one button that leads on | the line under the path | beta 7 |
| What is what on the screen | *Show me*, or `H` | beta 7 |
| Give back the space of the working files | *Finished → Free … on the disk* | 0.1 |
| New versions, installed when you say so | the button *Get …* at the top; *Settings → New versions* | beta 1 |
| Test versions | *Settings → Also test versions* | beta 5 |
| English, Spanish and French | *Settings → Language*, or above the list of days | beta 14 |
| Everything without the window | [the command line](guide.md#on-the-command-line), `sunlapse --help` | 0.1 |
| Mac with Apple silicon, Windows 10 and 11, Linux | [Installing SunLapse](install.md) | Linux: beta 13 |
