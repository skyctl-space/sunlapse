# Installing SunLapse

You need SunLapse, and a day of stacks of the Sun, the Moon or a planet, from [SkyCtl](https://github.com/skyctl-space/skyctl) or any other stacking program. Everything else is inside.

You also need space: a day of 400 stacks takes about 10 GB, most of which can be freed when the video is good. An external drive is best.

## 1. Download and open it

Download the file for your computer from the [releases](https://github.com/skyctl-space/sunlapse/releases):

- **Mac with Apple silicon (M1 and later):** `SunLapse-…-Mac-Apple-silicon.dmg`
- **Windows 10 or 11:** `SunLapse-…-Windows.exe`

There is no installer for Macs with an Intel processor; 1.0 beta 1 was the last one. You can still [build it](#building-sunlapse-yourself) there.

Then open it. On a Mac, drag SunLapse to Applications, and open it from there. If it is opened from the disk image instead, it offers to copy itself to Applications: on the disk image it could not be updated. (1.0 beta 4 and earlier do not offer that. If one of them says that it cannot be updated because of a *read-only file system*, quit it, drag SunLapse from the disk image to Applications, and open that one.)

The installers are not signed with a paid developer certificate, so the system warns you the first time:

- **Mac:** open SunLapse once; macOS says that it could not check it. Go to System Settings, Privacy & Security, scroll down to the message about SunLapse, and press *Open Anyway*. macOS 13 and later work.
- **Windows:** in the blue window, press *More info*, then *Run anyway*.

If you want to be sure that the file is the one that was built here, compare its SHA-256 with `SHA256SUMS.txt` of the release. Or [build it yourself](#building-sunlapse-yourself).

The first time SunLapse looks for stacks, macOS asks whether it may read files on removable volumes. It has to.

> **On Windows, nobody has made a whole video yet.** SunLapse is built and its tests run there with every change. Please [tell](https://github.com/skyctl-space/sunlapse/issues) how it goes.

## 2. The first start

SunLapse opens with its settings and shows for each part what it found:

![The settings, with a check mark for each part that was found](images/settings.jpg)

- **Stacks:** every connected drive with a folder `skyctl` or `rustflare` is looked at. If yours are somewhere else, choose the folder that has `stacks` in it. If you do not use SkyCtl, leave this as it is, and [open the folder](guide.md#stacks-of-other-programs) with your stacks later.
- **Videos and working files:** choose a folder. SunLapse makes one folder for each day in it. It asks before it uses the computer's own disk.

Press *Done* and choose a day, or *Open a folder of stacks…*. [Your first timelapse](walkthrough.md) goes on from there. Later, the settings are behind the gear, or Cmd + , (Ctrl + , on Windows).

### How SkyCtl's stacks are laid out

SkyCtl does this by itself. If you copy its stacks to another drive, keep the folders:

```
skyctl/                                       the data folder
  stacks/2026-12-22/sun_ha/                   for each day, a target whose name begins with "sun"
    stack_burst_101206_Sun-9-12_b103.fits     the stacks: 16 bit or 32 bit float
  2026-12-22/sun_ha/
    burst_101206_Sun-9-12_b103.json           SkyCtl's notes about each burst; it also works without them
```

Test pictures and other targets in the same folder are ignored.

## Building SunLapse yourself

You need [Rust](https://rustup.rs) 1.94 or later. On a Mac also Apple's command line tools, on Windows the Visual Studio build tools (the Rust installer offers them).

```bash
git clone https://github.com/skyctl-space/sunlapse.git
cd sunlapse
cargo install tauri-cli --version "^2" --locked
cd crates/app
cargo tauri build
```

The app is then in `target/release/bundle`. It does not contain ffmpeg: install it (`brew install ffmpeg`), or name one in the settings. To build the installer with ffmpeg inside, as the releases are:

```bash
scripts/fetch-ffmpeg.sh aarch64-apple-darwin      # or x86_64-pc-windows-msvc
cd crates/app
cargo tauri build --config tauri.release.conf.json --bundles dmg      # on Windows: nsis
```

The command line program alone, which also works on Linux:

```bash
cargo install --git https://github.com/skyctl-space/sunlapse sunlapse
```

It has no installer. It reads the same settings as the app; without the app, write them [by hand](guide.md#settings).

## New versions

From 1.0 beta 1 on, SunLapse tells you when there is a new version, and installs it when you press *Update and restart*. Because it is not signed with a paid certificate, macOS may ask again afterwards whether it may read files on removable volumes. Version 0.1 cannot do this: download the new one once.

## If you used version 0.1

Your days, their settings and their videos stay as they are. The other programs that it needed are not used any more. Frames that you make again can differ from the old ones by less than you can see. A run now makes only the full video; the smaller `SunLapse DATE.mov` of earlier days stays, but is not brought up to date. [Export](guide.md#exporting-a-copy) a copy instead.

## Removing it

Delete the app (on Windows, uninstall it), and the settings: `~/.config/sunlapse` on a Mac, `%APPDATA%\sunlapse` on Windows. Your days stay in the folder that you chose.
