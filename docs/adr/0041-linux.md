# 41. A Linux version, as an AppImage and as a .deb

- Status: Accepted
- Date: 2026-12-26

## Context

SunLapse was only given out for Mac and Windows. The crates were tested on Linux from the start, but the window was never built there. Many who stack pictures use Linux, and SkyCtl itself runs on it.

## Decision

**A release has two files for Linux, both for x86-64.**

- **An AppImage,** for any distribution. It is one file with everything inside, and it can replace itself with a new version.
- **A `.deb`,** for Ubuntu, Debian and Mint. It uses the system's WebKitGTK. That one gets security updates with the system and goes with the system's graphics driver, while the AppImage keeps the one of the day it was built. It also puts SunLapse among the programs, which an AppImage does not do by itself. It costs one more file in a release and nothing else, since both are made in the same step.

**They are built on Ubuntu 22.04,** the oldest that GitHub has. A program runs on systems that are not older than the one it was built on, so this reaches back to 2022, with Debian 12 and Mint 21. GitHub takes it away in April 2027. Then it is 24.04, in both workflows.

**ffmpeg is inside,** from the same package on PyPI as for the others. It lies in the app's own folder, `/usr/lib/SunLapse`, and not beside the program as on a Mac and on Windows: that would be `/usr/bin/ffmpeg`, which belongs to the package of the system, and the `.deb` could not be installed beside it.

**Both are updated by the app** (ADR 0017). `latest.json` names both, and the updater takes the kind that is installed. For the `.deb` the system asks for the password.

**Programs that SunLapse opens do not get the environment of the AppImage.** It points to the libraries inside, and the browser, a video player or Siril would load them in place of their own. They also do not begin in its folder, because then the AppImage could not be closed before them. A new version that starts itself gets the same.

**"Show in the file manager" asks the file manager over D-Bus** to mark the file, as Files, Dolphin, Nemo and others can. Where none answers, the folder is opened.

**A drive that is not connected is recognized by its place:** `/media/USER/NAME` and `/run/media/USER/NAME`, where the desktops mount them, and `/media/NAME` and `/mnt/NAME`. Otherwise SunLapse would fail with an error of the system, or fill the internal disk.

**A release cannot be made without the Linux files,** as it cannot without the others. By hand, the workflow can make the installers of one system only.

## Alternatives considered

- **Only the AppImage.** One file less, but people on the most used distributions would have the older web view and no entry in the menu.
- **Flatpak.** The usual way today, and the same everywhere. But it has to be kept in Flathub's own repository, updates come from there and not from the app, and the sandbox hides the drives, PixInsight and Siril unless it is opened wide. It can come later, when somebody asks.
- **An `.rpm`.** The AppImage works on Fedora. Nobody has asked, and nobody here can try it.
- **For ARM as well.** It builds and runs, but few edit pictures on such a computer. `scripts/fetch-ffmpeg.sh` knows it, for those who build it themselves. In a virtual computer on a Mac with Apple silicon, the ffmpeg from there ends when it makes H.264 (copies and the web page): the processor says that it knows SVE2, and does so only in a mode that x264 does not use.
- **Building in a container with an older system.** WebKitGTK 4.1, which Tauri needs, is not in older ones.

## Consequences

- The Linux files are larger than the others, because their ffmpeg has more in it and the AppImage has a web view.
- The window is drawn by WebKitGTK, which is close to Safari and not the same. The Linux job of CI builds the window, and the release workflow opens it once (ADR 0017), but nobody looks at it there.
- Building the AppImage loads linuxdeploy from GitHub, in the version that Tauri names, and its part that packs the file, in the newest one.
- For Debian, 1.0.0 is older than 1.0.0-beta.12. The app updates itself to it all the same, but whoever then installs 1.0 by hand over a beta has to allow that (`sudo apt install --allow-downgrades ./…`), or remove the beta first. The notes of 1.0 have to say so.
- It was tried on virtual computers only. Graphics cards, Wayland and trackpads were not.
