# Installing SunLapse

You need four things:

| | What for | Needed? |
|---|---|---|
| Stacks recorded by [SkyCtl](https://github.com/skyctl-space/skyctl) | the pictures | yes |
| SunLapse | everything on this page | yes |
| [ImPPG](https://github.com/GreatAttractor/imppg) with `--run-script` | sharpens the frames | yes |
| [PixInsight](https://pixinsight.com) (paid, with a trial) | the final colours, with your own process | for your own look; without it the videos get a built-in orange |

ffmpeg makes the video files. It is inside the installers.

And space: a day of 400 stacks takes about 10 GB, most of which can be freed when the video is good. An external drive is best.

## 1. SunLapse

Download the file for your computer from the [releases](https://github.com/skyctl-space/sunlapse/releases):

- **Mac with Apple silicon (M1 and later):** `SunLapse-…-Mac-Apple-silicon.dmg`
- **Mac with an Intel processor:** `SunLapse-…-Mac-Intel.dmg`
- **Windows 10 or 11:** `SunLapse-…-Windows.exe`

Then open it. On a Mac, drag SunLapse to Applications.

The installers are not signed with a paid developer certificate, so the system warns you the first time:

- **Mac:** open SunLapse once; macOS says that it could not check it. Go to System Settings, Privacy & Security, scroll down to the message about SunLapse, and press *Open Anyway*. macOS 13 and later work.
- **Windows:** in the blue window, press *More info*, then *Run anyway*.

If you want to be sure that the file is the one that was built here, compare its SHA-256 with `SHA256SUMS.txt` of the release. Or [build it yourself](#building-sunlapse-yourself).

The first time SunLapse looks for stacks, macOS asks whether it may read files on removable volumes. It has to.

> **On Windows, SunLapse has not been used with a real ImPPG or PixInsight yet.** It is built and its tests run there with every change, but nobody has made a whole video. Please [tell](https://github.com/skyctl-space/sunlapse/issues) how it goes.

## 2. ImPPG

SunLapse runs ImPPG without its window, with the option `--run-script`. **Released versions up to 2.1.0 do not have it yet**, so ImPPG has to be built for now. The option is waiting in [pull request 66](https://github.com/GreatAttractor/imppg/pull/66). Once a release has it, use that release and skip this part.

### Mac

You need Apple's command line tools (`xcode-select --install`) and [Homebrew](https://brew.sh). In the Terminal:

```bash
brew install boost cfitsio cmake freeimage glew mesa pkg-config wxwidgets libomp lua

git clone https://github.com/GreatAttractor/imppg.git
cd imppg
# --run-script (66), and right numbers where the comma is the decimal sign (67)
git pull --no-rebase --no-commit origin pull/66/head pull/67/head

mkdir build && cd build
cmake -G "Unix Makefiles" -DCMAKE_BUILD_TYPE=Release ..
make -j8
```

Drag `ImPPG.app` from the `build` folder to Applications; SunLapse finds it there. It uses the libraries from Homebrew, so keep those installed.

If `git pull` says *Already up to date*, both have become part of ImPPG in the meantime, and that is fine.

### Windows

Install [MSYS2](https://www.msys2.org), open its *MinGW64* shell, and follow [ImPPG's instructions for Windows](https://github.com/GreatAttractor/imppg#122-building-under-ms-windows), with the `git pull` line above after `git clone`. Then choose `imppg.exe` in SunLapse's settings.

## 3. PixInsight

Install it as usual; SunLapse finds it in its usual place. SunLapse starts a PixInsight of its own while it colours the frames and closes it again. One that you have open is not touched.

Your look is a process icon that you save to a file. The [guide](guide.md#your-own-look) tells how.

## 4. The first start

SunLapse opens with its settings and shows for each part what it found:

![The settings, with a check mark for each part that was found](images/settings.jpg)

- **Stacks:** every connected drive with a folder `skyctl` or `rustflare` is looked at. If yours are somewhere else, choose the folder that has `stacks` in it.
- **Videos and working files:** choose a folder. SunLapse makes one folder for each day in it. It asks before it uses the computer's own disk.
- **ImPPG** and **PixInsight:** choose them if they were not found.

Press *Done* and choose a day. Later, the settings are behind the gear, or Cmd + , (Ctrl + , on Windows).

### How the stacks have to be laid out

SkyCtl does this by itself. If you copy stacks to another drive, keep the folders:

```
skyctl/                                       the data folder
  stacks/2026-12-22/sun_ha/                   for each day, a target whose name begins with "sun"
    stack_burst_101206_Sun-9-12_b103.fits     the stacks: monochrome, 16 bit or 32 bit float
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
scripts/fetch-ffmpeg.sh aarch64-apple-darwin      # or x86_64-apple-darwin, x86_64-pc-windows-msvc
cd crates/app
cargo tauri build --config tauri.release.conf.json --bundles dmg      # on Windows: nsis
```

The command line program alone, which also works on Linux:

```bash
cargo install --git https://github.com/skyctl-space/sunlapse sunlapse
```

It has no installer. It reads the same settings as the app; without the app, write them [by hand](guide.md#settings).

## Removing it

Delete the app (on Windows, uninstall it), and the settings: `~/.config/sunlapse` on a Mac, `%APPDATA%\sunlapse` on Windows. Your days stay in the folder that you chose.
