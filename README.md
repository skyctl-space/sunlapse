# sunlapse

From a day of solar stacks to a timelapse, with one command.

```
sunlapse run 2026-12-22
```

It takes the stacks that [SkyCtl](https://github.com/skyctl-space/skyctl) recorded and

1. leaves out the cloudy and dark frames, and turns the ones taken after the meridian flip,
2. aligns the frames on the solar limb and crops them to the part they share,
3. sharpens them with [ImPPG](https://github.com/GreatAttractor/imppg),
4. gives them their final look with your PixInsight process icon, or a built-in orange,
5. and makes the video.

Nothing asks for approval on the way. You look at the draft, in the review window or in any player, discard what you do not like, and run it again: only what depends on the change is redone. Your stacks are only read.

- **[Guide](docs/guide.md):** installing, settings, reviewing a session, freeing disk space
- **[Decisions](docs/adr/README.md):** why it works this way

## Status

Early. It is made for macOS and has been used with one telescope and one camera. `sunlapse` is a working name.

## Crates

| Crate | What it does |
|---|---|
| [`limb-align`](crates/align) | Finds the solar limb and places the disc to a fraction of a pixel; no dependencies |
| [`sunlapse-core`](crates/core) | The session: verdicts, orientation, crop, what is out of date |
| [`sunlapse-tools`](crates/tools) | Runs ImPPG, PixInsight and ffmpeg |
| [`sunlapse`](crates/cli) | The command line |
| [`sunlapse-review`](crates/review) | What the review window shows and does, and its interface |
| [`sunlapse-app`](crates/app) | The window (Tauri) |

## Licence

[MIT](LICENSE). ImPPG (GPL-3), PixInsight and ffmpeg are separate programs that sunlapse starts; they are not included.
