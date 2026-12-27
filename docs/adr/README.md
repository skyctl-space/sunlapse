# Architecture Decision Records

Decisions that shape sunlapse. Add one by copying [`template.md`](template.md) to the next number. An accepted record is not rewritten: supersede it with a new one and link both ways.

| # | Title | Status |
|---|-------|--------|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-automate-then-review.md) | Automate everything, then review | Accepted for the command line; superseded for the window by 0026 |
| [0003](0003-nothing-on-the-internal-disk.md) | Nothing on the internal disk | Accepted |
| [0004](0004-use-skyctl-crates.md) | Read and grade stacks with SkyCtl's own crates | Accepted |
| [0005](0005-own-pixinsight-instance.md) | PixInsight runs in an instance of our own | Superseded by 0013 |
| [0006](0006-even-brightness.md) | One brightness for the whole session, never above 1 | Accepted |
| [0007](0007-own-limb-alignment.md) | Align on the limb with one radius for the whole session | Accepted |
| [0008](0008-imppg-as-a-separate-program.md) | ImPPG is run as a separate program; our own crates stay MIT | Partly superseded by 0013 |
| [0009](0009-find-the-meridian-flip.md) | Find the meridian flip in the pictures | Accepted |
| [0010](0010-review-window.md) | The review is a crate of its own, with a Tauri window around it | Accepted |
| [0011](0011-looks-have-versions.md) | Settings are loaded on request, kept as versions, and tried on one frame | Partly superseded by 0014 |
| [0012](0012-releases.md) | Installers for Mac and Windows, unsigned, with ffmpeg inside | Accepted, extended by 0041 |
| [0013](0013-own-sharpening-and-color.md) | Sharpen and color with crates of our own | Accepted, revised by 0019 |
| [0014](0014-adjust-live-and-first.md) | Adjustments are seen live, and come first on a new day | Accepted, partly superseded by 0026 |
| [0015](0015-full-video-and-export.md) | A run makes the full video; a smaller copy is an extra step | Accepted, extended by 0025 and 0029 |
| [0016](0016-derotation-from-the-pictures.md) | The turning of the field is measured in the pictures | Accepted |
| [0017](0017-updates.md) | The app updates itself when it is told to | Accepted |
| [0018](0018-any-folder-of-pictures.md) | Any folder of pictures can be a day | Accepted, revised by 0020 |
| [0019](0019-pixinsight-for-those-who-have-it.md) | PixInsight can color the frames, for those who have it | Accepted |
| [0020](0020-moon-planets-eclipses-and-color.md) | The Moon, planets, eclipses, and stacks in color | Accepted, revised by 0022 |
| [0021](0021-several-exposures-and-the-outside-of-the-disc.md) | Several exposures for one frame, and the outside of the disc | Accepted |
| [0022](0022-sharper-planets.md) | Sharper planets: colors laid on each other, less noise, wavelets, and the color a planet has | Accepted |
| [0023](0023-stacks-from-videos.md) | Stacks can be made from the videos again | Accepted |
| [0024](0024-planets-are-averaged-with-their-neighbors.md) | A planet's pictures are averaged with their neighbors | Accepted |
| [0025](0025-pictures-for-other-programs.md) | The pictures of a video can be exported with their full depth | Accepted, extended by 0029, changed by 0031 |
| [0026](0026-look-first.md) | Look at the whole day first, then make it with one start | Accepted |
| [0027](0027-starting-looks-and-five-sliders.md) | A look to start with, and five sliders over it | Accepted |
| [0028](0028-videos-begin-with-rough-pictures.md) | A day from videos begins with rough pictures | Accepted |
| [0029](0029-copies-in-the-run.md) | Copies and files are made in the same run as the video | Accepted |
| [0030](0030-measurements-and-the-earth-for-scale.md) | Measurements and the Earth for scale are a layer over the picture | Accepted |
| [0031](0031-a-program-for-single-pictures.md) | Pictures are opened with the program one likes, and FITS files begin at the bottom | Accepted |
| [0032](0032-every-target-is-a-day.md) | Everything recorded on a date is a day of its own | Accepted |
| [0033](0033-the-field-is-measured-on-parts-of-the-disc.md) | The turning of the field is also measured on parts of the disc | Accepted |
| [0034](0034-the-path-has-colors.md) | The path has colors, and the window can explain itself | Accepted |
| [0035](0035-raw-color-frames-and-a-small-sun.md) | Raw color frames get their colors, and only the part around a small Sun is used | Accepted |
| [0036](0036-a-gif-fits-a-size.md) | A copy can be a GIF, which is made to fit a size | Accepted |
| [0037](0037-only-what-is-on-the-screen.md) | While one looks closer, only what is on the screen is adjusted | Accepted |
| [0038](0038-several-pixels-at-once.md) | The slow filters work on several pixels at once | Accepted |
| [0039](0039-the-macs-own-encoder.md) | On a Mac, its own encoder writes the videos | Accepted |
| [0040](0040-a-web-page-with-the-day.md) | A copy can be a web page, to drag through the day | Accepted |
| [0041](0041-linux.md) | A Linux version, as an AppImage and as a .deb | Accepted |
| [0042](0042-kind-to-smaller-computers.md) | Days from videos on smaller computers: trials that end, three videos, removing a day | Accepted |
| [0043](0043-the-window-in-spanish-and-french.md) | The window in Spanish and French, by keys, and Rust sentences by their pattern | Accepted |
