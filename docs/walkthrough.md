# Your first timelapse

From a day of stacks to a video you can send to somebody, in about twenty minutes. The app has a short tour of its window as well: *Help*, *Show me around*.

You need SunLapse ([install it](install.md)) and a day of stacks: from [SkyCtl](https://github.com/skyctl-space/skyctl), or a folder of FITS, TIFF or PNG files from any other program.

## 1. Choose the day

Connect the drive and open SunLapse. The first time, it asks where the videos and working files should go. Choose a folder with room for about 10 GB a day.

Then choose the day. If your stacks are not from SkyCtl, press **Open a folder of stacks…** and choose the folder they are in; [more about that](guide.md#stacks-of-other-programs). The stacks are read, which can take a few minutes from a slow drive. Nothing is made yet, and your stacks are never changed.

When it is done, SunLapse has already decided a few things: dark, cloudy and patchy frames are out, and the frames after the meridian flip are the same way up as the others. If you have an alt-azimuth mount and the whole Sun in the picture, the turning over the day is taken back too.

## 2. Sharpen one frame

The day opens on one of its sharpest frames. Go to **Sharpening**.

![The Sharpening tab: the frame split by a line, sliders for the deconvolution, and the tone curve](images/look.jpg)

1. Zoom in: pinch, or double-click the picture to see every pixel.
2. Move *Sigma* and *Iterations* until fine structure is crisp but not wormy. The frame follows as you go.
3. Shape the *Tone curve*. A curve that falls on the right shows the disc inverted, with bright filaments, as here.
4. Press `S` to go to the next sharp frame, and look at a poor one too. What looks right on both is right for the day.

Cmd + Z (Ctrl + Z on Windows) takes back one change at a time.

## 3. Give it a color

Go to **Color**. *Start from…* has a few colors to begin with. Then drag the curves for red, green and blue, or leave them.

![The Color tab: the finished frame, and the curves for red, green and blue](images/color.jpg)

*Local contrast* brings out faint structure. A little is usually enough.

## 4. Make the video

Press **Make video**. 400 frames take about five minutes on a recent Mac. You can go on looking around meanwhile.

## 5. Throw out what you do not like

Press Space to play the day. When something looks wrong, press `X` to stop, find the frame with the arrow keys, and press `X` again to leave it out.

![The Frames tab: the finished video of the day, with the frames to check listed on the right](images/review.jpg)

**Frames** lists what was left out and what you should check, with the reason. `N` jumps to the next one. If a frame was left out by mistake, take it back.

Then press **Update video**. Only what your changes need is made again, so leaving out a few frames takes seconds.

This is your timelapse, with every pixel. *Video*, *Show in Finder* takes you to the file.

## 6. Export a copy, if you want one

For a phone, a web page or a television, go to **Export**.

![The Export tab: a tall frame over the picture shows the part that is exported, with a logo in its corner](images/export.jpg)

1. Choose the size, such as *Upright, for a phone*.
2. Drag the bright frame to the part you want. Drag its corners, or pinch, to zoom.
3. Choose the speed, and press play to see it. Slower lets one follow a prominence, faster suits a long day.
4. Add your logo if you like: a PNG with a transparent background is best. Drag it to its place, and drag its blue dot to change its size.
5. Press **Export…** and say where the file goes.

The full video stays as it is. You can export as many copies as you want.

At the top of **Export** you can also choose **Pictures** or **One still**, to go on with the pictures in PixInsight or another program. [The guide](guide.md#pictures-for-pixinsight-and-other-programs) tells what you get.

## The next day

SunLapse remembers where you were. A new day starts with the settings of the last one, so it is often only: choose the day, look at a frame, *Make video*.

The [guide](guide.md) has everything else: all keys, what each setting does, the command line, and how to free the disk space again.
