# 17. The app updates itself when it is told to

- Status: Accepted
- Date: 2026-12-23

## Context

Whoever has SunLapse learns of a new version only by looking at GitHub, and has to go through the system's warnings again after each download.

## Decision

**Tauri's updater** looks for a new version when the app starts and once a day, and can be switched off. It only asks. Loading and installing begin when the user presses the button, and never while a video is being made.

**The versions are the releases on GitHub.** The app reads `latest.json` of the latest release, which the release workflow writes. A release that is marked as a pre-release is not found this way, so the betas of 1.0 are published as normal releases: each of them is better than 0.1. Once 1.0 is out, a later beta can be a pre-release, for those who look for it.

**Every update is signed** with a key of our own, and the app refuses one that is not. The key is a secret of the repository, and with the person who makes the releases. This is not the paid certificate of Apple or Microsoft, and does not replace it.

**On a Mac, SunLapse does not work from its disk image** (added on 2026-12-23). Somebody opened it there and used it, and then no update could be installed, because nothing can be written on a disk image. macOS has no way to make people drag an application first. So when its disk is read-only, SunLapse shows only a small window, which offers to copy it to Applications and open it there. The mark of a download is taken off the copy, as the Finder does when one drags it; otherwise macOS would run the copy from a hidden, read-only place too.

**Test versions are for those who want them** (added on 2026-12-23). A release goes through three steps: a draft, which only the makers see; a pre-release, which is offered to those who switched on *Also test versions*; and a normal release, for all. The step is changed on GitHub, and the files stay the same. With the switch on, the app reads the list of releases from GitHub and takes the highest number that has a `latest.json`. The signature is checked as always. The switch is off at first. Drafts cannot be offered to anybody: GitHub shows them only to people who may write to the repository.

**The release workflow checks what it made** (added on 2026-12-27). An app that does not open, or an update whose signature does not fit the key in the app, would reach everybody who presses the button, and such an app cannot repair itself. So GitHub starts each finished app once, unpacked or installed from the very files of the release: the window has to show its list of days, and the ffmpeg inside has to start. The app is told to do so by `SUNLAPSE_TRY`, writes what it found into that file, and ends. The signatures are checked with OpenSSL, and not with the program that made them. Without both there is no draft.

## Alternatives considered

- **Installing without asking:** it would close the window in the middle of an evening's work.
- **Only telling, with a link to the page:** the download brings the system's warnings back every time.
- **A server of our own:** one more thing to run and to pay.

## Consequences

If the key is lost, nobody who has the app can be updated any more; they have to download the next version by hand. If it leaks, somebody who also gets into the releases could send out an update.

GitHub sees the address of every computer that asks.
