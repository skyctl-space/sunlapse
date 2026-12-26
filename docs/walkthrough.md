# Your first timelapse

From a day of stacks to a video you can send to somebody, in about ten minutes. You look at everything first, on a small draft. The slow work comes at the end, in one go.

You need SunLapse ([install it](install.md)) and a day of stacks: from [SkyCtl](https://github.com/skyctl-space/skyctl), or a folder of FITS, TIFF or PNG files from any other program. On a Mac and on Linux, a folder of SER videos will do, too.

## 1. Open the day

Connect the drive and open SunLapse. The days that SkyCtl recorded are in the list, each target by itself: the Sun in the morning and Jupiter in the night are two. For all others, press **Open a folder of pictures or videos…**.

SunLapse tells where the videos and working files will go. A day of 400 pictures takes about 10 GB, so choose a folder on an external drive if you have one.

Press **Open**. Your stacks are only read, never changed.

## 2. Leave out what disturbs you

After some seconds the day plays: a small draft of it, aligned and in color. It gets finer while you watch.

![Frames: a frame of the Sun with a prominence, the path with its stations above, what was left out on the right, and the day as a time line below](images/frames.jpg)

Dark, cloudy and patchy frames are already out, and the frames after the meridian flip are the same way up as the others. **Frames** lists them with the reason. If one was left out by mistake, take it back.

If something else disturbs you, press Space to stop, find the frame with the arrow keys, and press `X`.

The line at the top always says what to do now, and the bright button at its right end leads on. *Back*, at the left end, leads back, and nothing is lost by it. If you wonder what a button is for, press **Show me**.

Press **Next: Look**.

## 3. Choose a look

![Look: pictures of the day in several colors to start with, and the sliders below them](images/look.jpg)

1. Click on the small picture that you like best.
2. Move the sliders. *Prominences* brings up what is outside the disc, *Detail* makes the structure crisper.
3. Double-click the picture to see every pixel, and again to see the whole.
4. Press `S` to see the sharpest, a typical and the poorest frame. If your look is right on all three, it is right for the day.

Cmd + Z (Ctrl + Z on Windows and Linux) takes back one change at a time. If you know your way around deconvolution and curves, all of it is in **All settings for the look**.

## 4. Do you want copies?

The full video is always made. If you also want one for your phone or for a post, or a GIF for a message, tick it in **Video**.

![Video: a tall frame over the picture shows the part that goes into the copy for a phone, with a logo in its corner](images/video.jpg)

Drag the bright frame to the part you want, and drag its corners to zoom. You can add your logo: a PNG with a transparent background is best.

*Speed* sets how fast the day goes by. Press play to see it.

## 5. Make the video

Press **Make the video**, the yellow button. 400 frames take about three minutes on a recent Mac. It asks nothing more, and you can go on looking around, or have a coffee.

## 6. Finished

![Finished: the video with buttons to show and play it, and what one can do from here](images/finished.jpg)

**Show in Finder** takes you to the files.

You can still change everything: leave out another frame, or try another look. Nothing is made until you press **Update the video**, and then only what your change needs.

## How large was that prominence?

Press **Measure**, or `M`. Tick **Earth for scale** and drag the Earth beside the prominence. Then choose *Height* and click on its top.

![Measuring: the Earth beside a prominence, whose height is 161 300 km](images/measure.jpg)

The video itself never shows this. *Take it with you* puts it on a copy or on a single picture.

## The next day

SunLapse remembers your look as *As last time*. So it is often only: open the day, watch it once, *Make the video*.

The [guide](guide.md) has everything else: all keys, what each setting does, planets, days from videos, pictures for PixInsight or Siril, the command line, and how to free the disk space again.
