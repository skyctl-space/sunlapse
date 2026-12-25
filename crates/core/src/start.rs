//! Looks to start from, and the five sliders over them (ADR 0027): what a session remembers of how its adjustments came about.

use crate::looks::{self, Settings, Used};
use crate::session::Session;
use crate::subject::Subject;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sunlapse_develop::{Color, Dials, Sharpening, Tint};

/// The id of adjustments that did not come from a start, or were changed in another way since.
pub const OWN: &str = "own";
/// The id of what the day before had.
pub const LAST: &str = "last";

/// A pair of adjustments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pair {
    pub sharpening: Sharpening,
    pub color: Color,
}

/// Something to begin with.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Look {
    pub id: &'static str,
    pub name: &'static str,
    #[serde(flatten)]
    pub pair: Pair,
}

/// Where the adjustments in use came from: a start, and what the sliders did to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub id: String,
    pub base: Pair,
    #[serde(default)]
    pub dials: Dials,
}

/// Adjustments that a video was made with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Earlier {
    pub looks: Used,
    /// When the last video with them was made, in seconds since 1970.
    pub at: i64,
    pub name: String,
}

pub fn name_of(id: &str) -> &'static str {
    match id {
        LAST => "As last time",
        "orange" => "H-alpha orange",
        "red" => "H-alpha red",
        "gold" => "Gold",
        "blue" => "Calcium blue",
        "grey" => "Gray",
        "natural" => "Natural",
        "soft" => "Softer",
        "crisp" => "Crisper",
        "strong" => "More color",
        "pixinsight" => "My PixInsight process",
        _ => "Own settings",
    }
}

/// Whether two settings are the same but for the last digits of their numbers: the window rounds them.
fn alike(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            (x - y).abs() <= 1e-5 * x.abs().max(y.abs()).max(1e-3)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| alike(x, y)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| alike(v, w))),
        _ => a == b,
    }
}

impl Session {
    fn is_grey_sun(&self) -> bool {
        self.subject == Subject::Sun && !self.colored
    }

    /// The start that a day has whose adjustments are the usual ones.
    pub fn usual_start(&self) -> Start {
        let (sharpening, color) = looks::usual(self);
        Start { id: if self.is_grey_sun() { "orange" } else { "natural" }.into(), base: Pair { sharpening, color }, dials: Dials::default() }
    }

    /// What one can begin with on this day.
    pub fn starts(&self) -> Vec<Look> {
        let usual = self.usual_start().base;
        let look = |id: &'static str, pair: Pair| Look { id, name: name_of(id), pair };
        let mut all: Vec<Look> = self.last.iter().map(|p| look(LAST, p.clone())).collect();
        if self.is_grey_sun() {
            let tint = |t: Tint| Pair { color: Color::tint(t), ..usual.clone() };
            all.push(look("orange", usual.clone()));
            all.extend([("red", Tint::Red), ("gold", Tint::Gold), ("blue", Tint::Blue), ("grey", Tint::Grey)].map(|(id, t)| look(id, tint(t))));
        } else {
            let with = |d: Dials| {
                let (sharpening, color) = d.apply(&usual.sharpening, &usual.color, self.colored);
                Pair { sharpening, color }
            };
            all.push(look("natural", usual.clone()));
            all.push(look("soft", with(Dials { detail: -50.0, ..Dials::default() })));
            all.push(look("crisp", with(Dials { detail: 60.0, ..Dials::default() })));
            if self.colored {
                all.push(look("strong", with(Dials { sat: 145.0, ..Dials::default() })));
            }
        }
        // the one used last that is known here
        let numbers = self.looks.versions(sunlapse_develop::Kind::Color).iter().rev().map(|v| v.number);
        let mine = numbers.filter_map(|n| match self.version(sunlapse_develop::Kind::Color, n).ok()?.settings {
            Settings::Color(c) => c.pixinsight,
            Settings::Sharpening(_) => None,
        });
        if let Some(p) = mine.into_iter().next().or_else(|| self.last.as_ref()?.color.pixinsight.clone()) {
            all.push(look("pixinsight", Pair { color: Color { pixinsight: Some(p), ..usual.color.clone() }, ..usual }));
        }
        all
    }

    /// The sliders that do something to these adjustments on this day.
    pub fn sliders(&self, of: &Pair) -> Vec<&'static str> {
        let sun = self.subject == Subject::Sun && self.frames.iter().any(|f| f.disc.is_some_and(|d| d.fitted));
        // PixInsight gets the pictures without our color
        let ours = !of.color.pixinsight.as_ref().is_some_and(|p| p.alone);
        let colorful = self.colored || {
            let bytes = of.color.apply(&[0.1, 0.4, 0.8], 3, 1);
            bytes.as_chunks::<3>().0.iter().any(|c| c[0] != c[1] || c[1] != c[2])
        };
        [("detail", true), ("grain", true), ("bright", ours), ("prom", sun), ("sat", ours && colorful)]
            .into_iter()
            .filter(|x| x.1)
            .map(|x| x.0)
            .collect()
    }

    /// The adjustments in use.
    pub fn in_use(&self) -> Result<Pair> {
        Ok(Pair { sharpening: self.sharpening()?.settings, color: self.color()?.settings })
    }

    /// Where the adjustments in use came from: from themselves, if the start that was noted does not give them.
    pub fn start(&self) -> Result<Start> {
        let now = self.in_use()?;
        let gives = |s: &&Start| {
            let (sharpening, color) = s.dials.apply(&s.base.sharpening, &s.base.color, self.colored);
            alike(&json!(Pair { sharpening, color }), &json!(now))
        };
        let noted = self.start.iter().find(gives).cloned();
        // days from earlier versions noted nothing
        let known = || Some(self.usual_start()).filter(|u| u.base == now);
        Ok(noted.or_else(known).unwrap_or(Start { id: OWN.into(), base: now, dials: Dials::default() }))
    }

    /// Notes where adjustments came from that were taken into use.
    pub fn set_start(&mut self, start: Start) -> Result<()> {
        start.dials.check()?;
        self.start = Some(start);
        Ok(())
    }

    /// A video was made with the adjustments `used`: they are one of the earlier looks from now on.
    pub fn note_look(&mut self, used: &Used, name: String, at: i64) {
        self.earlier.retain(|e| e.looks != *used);
        self.earlier.push(Earlier { looks: used.clone(), at, name });
    }

    /// Uses the adjustments of an earlier video again.
    pub fn use_earlier(&mut self, number: usize) -> Result<()> {
        let e = number.checked_sub(1).and_then(|n| self.earlier.get(n)).context("there is no such look")?.looks.clone();
        (self.looks.sharpening, self.looks.color, self.looks.color_icon) = (e.sharpening, e.color, e.color_icon);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Rules, Scan};
    use sunlapse_develop::Tone;

    fn session(name: &str, scan: Scan) -> Session {
        let d = std::env::temp_dir().join(format!("sunlapse-start-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut s = Session::new(&d, "2026-12-24", &d, &d, Rules::default(), scan);
        let p = s.usual_start().base;
        s.adjust(&Settings::Sharpening(p.sharpening)).unwrap();
        s.adjust(&Settings::Color(p.color)).unwrap();
        s
    }

    #[test]
    fn numbers_that_the_window_rounded_are_still_those_of_the_start() {
        let mut s = session("rounded", Scan::default());
        let base = s.usual_start().base;
        for prom in [-73.0, 17.0, 40.0] {
            let dials = Dials { prom, detail: 7.0, ..Dials::default() };
            let (mut sharpening, color) = dials.apply(&base.sharpening, &base.color, false);
            let o = sharpening.outside.as_mut().unwrap();
            (o.light, o.share) = (o.light * (1.0 + 3e-7), o.share * (1.0 - 3e-7));
            s.adjust(&Settings::Sharpening(sharpening)).unwrap();
            s.adjust(&Settings::Color(color)).unwrap();
            s.set_start(Start { id: "orange".into(), base: base.clone(), dials }).unwrap();
            assert_eq!(s.start().unwrap().dials.prom, prom);
        }
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn the_start_is_known_until_something_else_is_changed() {
        let mut s = session("known", Scan::default());
        assert_eq!(s.start().unwrap().id, "orange");
        let red = s.starts().into_iter().find(|l| l.id == "red").unwrap().pair;
        let dials = Dials { detail: 40.0, ..Dials::default() };
        let (sharpening, color) = dials.apply(&red.sharpening, &red.color, false);
        s.adjust(&Settings::Sharpening(sharpening.clone())).unwrap();
        s.adjust(&Settings::Color(color.clone())).unwrap();
        s.set_start(Start { id: "red".into(), base: red.clone(), dials }).unwrap();
        // also when the session is read again
        s.save().unwrap();
        let mut s = Session::load(&s.dir).unwrap();
        let now = s.start().unwrap();
        assert_eq!((now.id.as_str(), now.dials.detail, &now.base), ("red", 40.0, &red));
        s.adjust(&Settings::Color(Color { all: Tone { gamma: Some(1.3), ..Tone::default() }, ..color.clone() })).unwrap();
        let own = s.start().unwrap();
        assert_eq!((own.id.as_str(), own.dials, own.base.sharpening), (OWN, Dials::default(), sharpening));
        s.adjust(&Settings::Color(color)).unwrap();
        assert_eq!(s.start().unwrap().id, "red", "taken back");
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_day_offers_what_suits_it() {
        let ids = |s: &Session| s.starts().iter().map(|l| l.id).collect::<Vec<_>>();
        let sun = session("sun", Scan::default());
        assert_eq!(ids(&sun), ["orange", "red", "gold", "blue", "grey"]);
        let mut planet = session("planet", Scan { subject: Subject::Planet, colored: true, ..Scan::default() });
        assert_eq!(ids(&planet), ["natural", "soft", "crisp", "strong"]);
        planet.last = Some(planet.usual_start().base);
        assert_eq!(ids(&planet)[0], LAST);
        let of = |s: &Session, id: &str| s.sliders(&s.starts().into_iter().find(|l| l.id == id).unwrap().pair);
        assert_eq!(of(&planet, "soft"), ["detail", "grain", "bright", "sat"]);
        assert_eq!((of(&sun, "red"), of(&sun, "grey")), (vec!["detail", "grain", "bright", "sat"], vec!["detail", "grain", "bright"]));
        [sun, planet].iter().for_each(|s| std::fs::remove_dir_all(&s.dir).unwrap());
    }

    #[test]
    fn every_look_that_a_video_had_is_listed_once() {
        let mut s = session("earlier", Scan::default());
        let first = s.looks.used();
        s.note_look(&first, "H-alpha orange".into(), 5);
        s.close_versions(&first);
        s.adjust(&Settings::Color(Color::tint(Tint::Gold))).unwrap();
        s.note_look(&s.looks.used(), "Gold".into(), 6);
        s.note_look(&first, "H-alpha orange".into(), 7);
        assert_eq!(s.earlier.iter().map(|e| (e.name.as_str(), e.at)).collect::<Vec<_>>(), [("Gold", 6), ("H-alpha orange", 7)]);
        s.use_earlier(2).unwrap();
        assert_eq!(s.looks.used(), first);
        assert!(s.use_earlier(3).is_err() && s.use_earlier(0).is_err());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }
}
