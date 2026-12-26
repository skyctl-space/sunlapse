# Installing SunLapse

You need SunLapse, and a day of stacks of the Sun, the Moon or a planet, from [SkyCtl](https://github.com/skyctl-space/skyctl) or any other stacking program. Everything else is inside.

You also need space: a day of 400 stacks takes about 10 GB, most of which can be freed when the video is good. An external drive is best.

## 1. Download and open it

Download the file for your computer from the [releases](https://github.com/skyctl-space/sunlapse/releases):

- **Mac with Apple silicon (M1 and later):** `SunLapse-…-Mac-Apple-silicon.dmg`
- **Windows 10 or 11:** `SunLapse-…-Windows.exe`
- **Ubuntu, Debian and Linux Mint:** `SunLapse-…-Linux.deb`
- **Any other Linux:** `SunLapse-…-Linux.AppImage`

There is no installer for Macs with an Intel processor; 1.0 beta 1 was the last one. You can still [build it](#building-sunlapse-yourself) there.

Then open it. On a Mac, drag SunLapse to Applications, and open it from there. If it is opened from the disk image instead, it offers to copy itself to Applications: on the disk image it could not be updated. (1.0 beta 4 and earlier do not offer that. If one of them says that it cannot be updated because of a *read-only file system*, quit it, drag SunLapse from the disk image to Applications, and open that one.)

**On Linux** you need a computer with an Intel or AMD processor (x86-64), and a system from 2022 or later: Ubuntu 22.04, Debian 12, Linux Mint 21, Fedora 36, or newer ones.

- **The `.deb`:** open it with a double click and press *Install*, or type `sudo apt install ./SunLapse-…-Linux.deb` in its folder. SunLapse is then among your programs.
- **The AppImage:** it is one file that needs no installation. Put it where it can stay, for instance in a folder `Applications` in your home folder. Allow it to run: in its *Properties*, switch on *Executable as Program*, or type `chmod +x SunLapse-…-Linux.AppImage`. Then open it with a double click.

If both work on your computer, take the `.deb`: it uses the system's own web view, which is kept up to date with the system.

The installers are not signed with a paid developer certificate, so a Mac or Windows warns you the first time:

- **Mac:** open SunLapse once; macOS says that it could not check it. Go to System Settings, Privacy & Security, scroll down to the message about SunLapse, and press *Open Anyway*. macOS 13 and later work.
- **Windows:** in the blue window, press *More info*, then *Run anyway*.

If you want to be sure that the file is the one that was built here, compare its SHA-256 with `SHA256SUMS.txt` of the release. Or [build it yourself](#building-sunlapse-yourself).

The first time SunLapse looks for stacks, macOS asks whether it may read files on removable volumes. It has to.

## 2. The first start

SunLapse opens with the list of days. If the drive that SkyCtl records on is connected, its days are there already. For stacks of other programs, press *Open a folder of pictures or videos…*.

The page also tells **where the videos and working files will go,** and how much space is free there. A day of 400 pictures takes about 10 GB, so an external drive is better than the computer's own disk. SunLapse makes one folder for each day in it.

[Your first timelapse](walkthrough.md) goes on from there. Nothing else has to be set. If you want to change something later, press *Settings* at the top right, or Cmd + , (Ctrl + , on Windows and Linux):

![The settings, with a check mark for each part that was found](images/settings.jpg)

Every connected drive with a folder `skyctl` or `rustflare` is looked at. If your SkyCtl data are somewhere else, choose the folder that has `stacks` in it.

### How SkyCtl's stacks are laid out

SkyCtl does this by itself. If you copy its stacks to another drive, keep the folders:

```
skyctl/                                       the data folder
  stacks/2026-12-22/sun_ha/                   for each day, what was recorded: sun, moon, jupiter …
    stack_burst_101206_Sun-9-12_b103.fits     the stacks: 16 bit or 32 bit float
  2026-12-22/sun_ha/
    burst_101206_Sun-9-12_b103.json           SkyCtl's notes about each burst; it also works without them
```

Every target is a day of its own in the list. Folders with other names, such as darks, are ignored, and so are test pictures.

## Building SunLapse yourself

You need [Rust](https://rustup.rs) 1.94 or later. On a Mac also Apple's command line tools, on Windows the Visual Studio build tools (the Rust installer offers them). On Ubuntu and Debian, `scripts/linux-packages.sh` installs the packages that are needed; elsewhere, install [what Tauri needs](https://v2.tauri.app/start/prerequisites/#linux).

```bash
git clone https://github.com/skyctl-space/sunlapse.git
cd sunlapse
cargo install tauri-cli --version "^2" --locked
cd crates/app
cargo tauri build
```

The app is then in `target/release/bundle`. It does not contain ffmpeg: install it (`brew install ffmpeg` or `sudo apt install ffmpeg`), or name one in the settings. To build the installer with ffmpeg inside, as the releases are:

```bash
scripts/fetch-ffmpeg.sh aarch64-apple-darwin      # or x86_64-pc-windows-msvc
cd crates/app
cargo tauri build --config tauri.release.conf.json --bundles dmg      # on Windows: nsis
```

On Linux, where the installers have a few settings more:

```bash
scripts/fetch-ffmpeg.sh x86_64-unknown-linux-gnu      # or aarch64-unknown-linux-gnu, for which there is no installer
cd crates/app
cargo tauri build --config tauri.release.conf.json --config tauri.release.linux.conf.json --bundles deb,appimage
```

The command line program alone:

```bash
cargo install --git https://github.com/skyctl-space/sunlapse sunlapse
```

It has no installer. It reads the same settings as the app; without the app, write them [by hand](guide.md#settings).

## New versions

From 1.0 beta 1 on, SunLapse tells you when there is a new version, and installs it when you press *Update and restart*. Because it is not signed with a paid certificate, macOS may ask again afterwards whether it may read files on removable volumes. Version 0.1 cannot do this: download the new one once.

On Linux, the system asks for your password when SunLapse was installed from the `.deb`. An AppImage replaces its own file, so it must be where you may write.

## If you used version 0.1

Your days, their settings and their videos stay as they are. The other programs that it needed are not used any more. Frames that you make again can differ from the old ones by less than you can see. A run now makes only the full video; the smaller `SunLapse DATE.mov` of earlier days stays, but is not brought up to date. [Export](guide.md#video-and-copies) a copy instead.

## Removing it

Delete the app (on Windows, uninstall it; on Linux delete the AppImage, or type `sudo apt remove sun-lapse`), and the settings: `~/.config/sunlapse` on a Mac and on Linux, `%APPDATA%\sunlapse` on Windows. Your days stay in the folder that you chose.
