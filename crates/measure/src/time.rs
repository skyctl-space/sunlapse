//! Times: what the calendar says, and the day numbers that the formulas want.

use serde::{Deserialize, Serialize};

/// A time in UTC, in seconds since 1970 began.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Time(pub f64);

/// How far the even time of the ephemerides (TT) is ahead of UTC, in seconds: 32.184 s and the leap seconds until 1 January of the year
/// (IERS Bulletin C). In between it is interpolated, which is wrong by less than a second.
const AHEAD: [(f64, f64); 9] =
    [(1972.0, 42.2), (1980.0, 51.2), (1990.0, 57.2), (1994.0, 60.2), (1999.0, 64.2), (2006.0, 65.2), (2012.0, 66.2), (2017.0, 69.2), (2100.0, 69.2)];

impl Time {
    pub fn utc(year: i64, month: u32, day: u32, hour: u32, minute: u32, second: f64) -> Time {
        // days since 1970: Meeus, Astronomical Algorithms (2nd edition), chapter 7, with whole numbers and the Gregorian calendar
        let (y, m) = if month > 2 { (year, month as i64) } else { (year - 1, month as i64 + 12) };
        let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (306 * (m + 1)) / 10 + day as i64 - 719_591;
        Time(days as f64 * 86400.0 + (hour * 3600 + minute * 60) as f64 + second)
    }

    /// The Julian day in UTC.
    pub fn julian(self) -> f64 {
        self.0 / 86400.0 + 2_440_587.5
    }

    /// Centuries of TT since the start of 2000, the T of nearly all formulas.
    pub(crate) fn centuries(self) -> f64 {
        let year = 1970.0 + self.0 / 31_556_952.0;
        let k = AHEAD.iter().position(|a| a.0 > year).unwrap_or(AHEAD.len() - 1).max(1);
        let ((a, u), (b, v)) = (AHEAD[k - 1], AHEAD[k]);
        let ahead = u + (v - u) * ((year - a) / (b - a)).clamp(0.0, 1.0);
        (self.julian() + ahead / 86400.0 - 2_451_545.0) / 36525.0
    }

    /// As `2026-12-18 15:38 UTC`.
    pub fn text(self) -> String {
        let minutes = (self.0 / 60.0).floor() as i64;
        let (days, m) = (minutes.div_euclid(1440), minutes.rem_euclid(1440));
        // Meeus, chapter 7: from the day number back to the calendar
        let z = days + 2_440_588;
        let c = ((z as f64 - 1_867_216.25) / 36524.25).floor() as i64;
        let b = z + 1 + c - c / 4 + 1524;
        let y = ((b as f64 - 122.1) / 365.25).floor() as i64;
        let d = (365.25 * y as f64).floor() as i64;
        let e = ((b - d) as f64 / 30.6001).floor() as i64;
        let day = b - d - (30.6001 * e as f64).floor() as i64;
        let month = if e < 14 { e - 1 } else { e - 13 };
        let year = if month > 2 { y - 4716 } else { y - 4715 };
        format!("{year:04}-{month:02}-{day:02} {:02}:{:02} UTC", m / 60, m % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_works_both_ways() {
        // the first two are examples 7.a and the table of chapter 7
        assert_eq!(Time::utc(2000, 1, 1, 12, 0, 0.0).julian(), 2_451_545.0);
        assert_eq!(Time::utc(1987, 6, 19, 12, 0, 0.0).julian(), 2_446_966.0);
        assert_eq!(Time::utc(2026, 12, 18, 15, 38, 4.0).0, 1_797_608_284.0);
        assert_eq!(Time(1_797_608_284.0).text(), "2026-12-18 15:38 UTC");
        for d in (0..40_000).step_by(17) {
            let t = Time(d as f64 * 86400.0 + 60.0 * (d % 1440) as f64);
            let s = t.text();
            let n = |a: usize, b: usize| s[a..b].parse::<u32>().unwrap();
            assert_eq!(Time::utc(n(0, 4) as i64, n(5, 7), n(8, 10), n(11, 13), n(14, 16), 0.0), t, "{s}");
        }
    }
}
