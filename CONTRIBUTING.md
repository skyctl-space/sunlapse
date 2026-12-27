# Working on SunLapse

## Set up

You need Rust 1.94 or later. On Ubuntu and Debian, `scripts/linux-packages.sh` installs what the window needs besides (WebKitGTK and the libraries around it). How to build the app is in [docs/install.md](docs/install.md#building-sunlapse-yourself).

```bash
git clone https://github.com/skyctl-space/sunlapse.git
cd sunlapse
cargo test                                                  # everything but the window; Mac, Linux and Windows
cargo clippy --workspace --all-targets -- -D warnings       # with the window
cargo fmt --all
```

CI runs the same on every push that changes more than text, with one job for each system. A newer push replaces the run before it. The tests need no telescope and no ffmpeg. The Linux job runs on the Ubuntu that the installers are built on.

A Rust build takes several gigabytes. To keep it off the internal disk, set `CARGO_TARGET_DIR`, and `CARGO_HOME` and `TMPDIR` if you like, to folders on another one.

## The window

The interface is plain HTML, CSS and JavaScript in `crates/review/ui`, with nothing to build. To work on it in a browser:

```bash
cargo run --release -p sunlapse-review --example serve      # then open http://127.0.0.1:4174
```

Reload the page to see a change to those files. It works with your real days, so point it at a copy of one:

```bash
SUNLAPSE_CONFIG=/path/to/test-config.toml PORT=4175 cargo run --release -p sunlapse-review --example serve
```

Opening other programs and choosing files only work in the app: `cargo tauri dev` in `crates/app`.

## Where things are

The table in the [README](README.md#inside) has the crates. The [decisions](docs/adr/README.md) tell why it is built this way; add one when you decide something that the code alone does not explain.

`stack-sharpen`, `wavelet-layers`, `stack-denoise`, `color-align`, `planet-turn` and `tone-curves` do what parts of ImPPG and other programs do, and are MIT. Write them from published methods and by comparing results, never from ImPPG's source, which is GPL (ADR 0008). `cargo run --release -p sunlapse-develop --example compare` compares them with files that such programs made.

`disc-measure` does what LuSol-3D does and more, and is written from published astronomy, never from LuSol's program, pictures or texts (ADR 0030).

`disc-roll` was made without a real recording from an alt-azimuth mount. This makes a day of artificial stacks, with the true angles in `truth.csv`:

```bash
cargo run --release -p sunlapse-core --example altaz -- /path/to/folder
sunlapse run 2026-06-21 --source /path/to/folder
```

`crates/stacks` is copied from SkyCtl. Change it there first; a test compares the two.

## On Linux

What an app may expect from a Mac or from Windows, it cannot expect here, so [ADR 0041](docs/adr/0041-linux.md) has what was decided. Two things are easy to forget: a program that SunLapse starts goes through `process::command` or `process::outside`, or in the AppImage it gets our libraries instead of its own; and WebKitGTK is not Safari, so look at a change to the window there, too. Without a Linux computer, a virtual one with `xvfb` is enough to see the window.

## Making a release

1. Set `version` in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, write `docs/release-notes.md`, and push.
2. When CI has passed: `git tag v1.0.0 && git push origin v1.0.0`.
3. The workflow *Release* builds the installers, starts each finished app once, checks the signatures of the updates, and makes a draft. If one app does not open its window, or a signature does not fit the key in the app, there is no draft. Look at the draft, then publish it on GitHub, as the latest release and not as a pre-release: the app looks for new versions there ([ADR 0017](docs/adr/0017-updates.md)).
4. Build the manual for this version: `scripts/manual.py 1.0.0 /path/to/skyctl.space`, and push that repository. It needs the Python package `markdown`. The text comes from `docs/`; a new feature gets a line in [docs/features.md](docs/features.md) and the version one in [docs/changes.md](docs/changes.md).

GitHub sometimes has no Mac free for hours. The Mac installers can then be built on a Mac (see [docs/install.md](docs/install.md#building-sunlapse-yourself)) and added to a draft made by hand.

The updates are signed with a key that is a secret of the repository (`TAURI_SIGNING_PRIVATE_KEY`). **Without that key nobody who has SunLapse gets an update any more,** so whoever makes releases keeps a copy of it and its password in a safe place.

To make the installers without a release, start the workflow by hand; they are attached to its run for a week. It can make those of one system only (`gh workflow run release.yml -f system=Linux`), which does not wait for a Mac. It is the only place where installers are made, so do this after a change to how the app is packed.
