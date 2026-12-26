//! What writes the video files. Every Mac with Apple silicon has a part in its processor that does nothing else, and does it while the pictures
//! are still being read. Where there is none, or it fails, ffmpeg calculates it.

use crate::process::Stopped;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Which ones may be used.
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    /// The quickest that is as good.
    #[default]
    Auto,
    /// Always the one that is calculated. Its files are a little smaller.
    Software,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Encoder {
    Apple,
    Software,
}

impl Encoder {
    /// For the full video: HEVC with 10 bits.
    pub fn full(self) -> &'static [&'static str] {
        match self {
            // compared with the pictures it is made from, this is as close as the other one, and the file has the same size
            Encoder::Apple => &["-pix_fmt", "p010le", "-c:v", "hevc_videotoolbox", "-profile:v", "main10", "-q:v", "68", "-tag:v", "hvc1"],
            Encoder::Software => &["-c:v", "libx265", "-preset", "fast", "-crf", "15", "-tag:v", "hvc1", "-x265-params", "log-level=error"],
        }
    }

    /// For a copy: H.264, which everything plays.
    pub fn copy(self) -> &'static [&'static str] {
        match self {
            Encoder::Apple => &["-c:v", "h264_videotoolbox", "-profile:v", "high", "-q:v", "78"],
            Encoder::Software => &["-c:v", "libx264", "-preset", "medium", "-crf", "17"],
        }
    }
}

/// For a video on a web page: small, and with a whole picture every half a second, so that dragging through it is quick. It loses some of the grain
/// of the Sun, which takes most of the space: with 21 instead of 26 a day has three times as many megabytes. Always calculated, on a Mac as well.
pub(crate) const WEB: [&str; 10] = ["-c:v", "libx264", "-preset", "medium", "-crf", "26", "-g", "12", "-bf", "2"];

impl Encoding {
    /// Makes a file with the first encoder that can do it.
    pub(crate) fn with(self, make: impl FnMut(Encoder) -> Result<()>) -> Result<()> {
        let quick = self == Encoding::Auto && cfg!(target_os = "macos");
        first(if quick { &[Encoder::Apple, Encoder::Software] } else { &[Encoder::Software] }, make)
    }
}

fn first(of: &[Encoder], mut make: impl FnMut(Encoder) -> Result<()>) -> Result<()> {
    let mut r = Ok(());
    for e in of {
        r = make(*e);
        if r.as_ref().map_or_else(|e| e.is::<Stopped>(), |_| true) {
            break;
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{anyhow, bail};

    #[test]
    fn another_encoder_takes_over_unless_the_user_stops() {
        let both = [Encoder::Apple, Encoder::Software];
        let tried = |r: fn(Encoder) -> Result<()>| {
            let mut n = 0;
            let r = first(&both, |e| {
                n += 1;
                r(e)
            });
            (n, r.map_err(|e| e.to_string()))
        };
        assert_eq!(tried(|_| Ok(())), (1, Ok(())));
        assert_eq!(tried(|e| if e == Encoder::Apple { bail!("cannot") } else { Ok(()) }), (2, Ok(())));
        assert_eq!(tried(|_| Err(anyhow!(Stopped))), (1, Err("stopped".into())));
        // what the last one says is what the user reads
        assert_eq!(tried(|e| Err(anyhow!("{e:?} cannot"))), (2, Err("Software cannot".into())));
    }
}
