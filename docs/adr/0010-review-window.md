# 10. The review is a crate of its own, with a Tauri window around it

- Status: Accepted
- Date: 2026-12-22

## Context

A draft video is made without questions ([0002](0002-automate-then-review.md)), so the wrong decisions have to be quick to find and to reverse. The command line can do it, but nobody can see a smudge there.

## Decision

`sunlapse-review` holds everything the window shows and does, as calls with JSON in and out and small JPEG pictures. `sunlapse-app` is a Tauri window around it and adds only the file dialog and opening the video. The interface is plain HTML, CSS and JavaScript in `crates/review/ui`, without a build step.

The draft is played from the single pictures, not from the video: the frame on the screen is then the frame that a key leaves out, and leaving it out shows at once.

## Alternatives considered

- **A native Mac interface (SwiftUI):** a second language and no way to use it elsewhere.
- **egui:** all Rust, but text, lists and keyboard use are better in a web view, and SkyCtl's interface is a web page too.
- **React and Vite, as in SkyCtl:** more tools than one window needs. To be looked at again if it grows.

## Consequences

The same interface runs in a browser with `cargo run --release -p sunlapse-review --example serve`, which is how it is worked on and tested. The previews are kept in the session's `.previews` folder (30 MB a day for each kind of picture looked at) and are removed by freeing disk space.

While a video is being made, everything but freeing disk space is possible. The run has the state it began with, and what is changed meanwhile goes into the next video ([0011](0011-looks-have-versions.md)).
