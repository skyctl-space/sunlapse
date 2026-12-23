//! What the settings files of ImPPG and PixInsight say, in words and numbers for people. The files themselves are used as they are.

use anyhow::{Context, Result};
use roxmltree::{Document, Node};
use serde::Serialize;
use std::path::Path;

/// ImPPG's settings: names with values, and points of the tone curve (both axes 0 to 1), close enough to draw it.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Imppg {
    pub values: Vec<(String, String)>,
    pub curve: Vec<(f64, f64)>,
}

fn number(n: &Node, name: &str) -> Result<f64> {
    let v = n.attribute(name).with_context(|| format!("<{}> has no {name}", n.tag_name().name()))?;
    v.trim().parse().with_context(|| format!("{name} is \"{v}\""))
}

fn on(n: &Node, name: &str) -> bool {
    n.attribute(name) == Some("true")
}

pub fn imppg(p: &Path) -> Result<Imppg> {
    let text = std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?;
    read_imppg(&text).with_context(|| format!("in {}", p.display()))
}

fn read_imppg(text: &str) -> Result<Imppg> {
    let d = Document::parse(text)?;
    let find = |name: &str| d.descendants().find(|n| n.has_tag_name(name));
    let mut v: Vec<(String, String)> = vec![];
    let mut say = |k: &str, x: String| v.push((k.to_string(), x));
    if let Some(n) = find("lucy-richardson") {
        say("L–R sigma", format!("{:.2}", number(&n, "sigma")?));
        say("L–R iterations", format!("{:.0}", number(&n, "iterations")?));
        say("Deringing", if on(&n, "deringing") { "on" } else { "off" }.into());
    }
    let masks: Vec<Node> = d.descendants().filter(|n| n.has_tag_name("unsharp_mask")).collect();
    for (i, n) in masks.iter().enumerate() {
        // the first has the same name whether or not there are more, so that two versions can be compared
        let which = if i > 0 { format!("Unsharp {}", i + 1) } else { "Unsharp".into() };
        say(&format!("{which} sigma"), format!("{:.2}", number(n, "sigma")?));
        let (low, high) = (number(n, "amount_min")?, number(n, "amount_max")?);
        say(&format!("{which} amount"), if on(n, "adaptive") { format!("{low:.2} to {high:.2}") } else { format!("{high:.2}") });
    }
    if let Some(n) = find("normalization").filter(|n| on(n, "enabled")) {
        say("Brightness set to", format!("{:.2} to {:.2}", number(&n, "min")?, number(&n, "max")?));
    }
    let curve = match find("tone_curve") {
        Some(n) => {
            let c: Vec<f64> = n
                .text()
                .unwrap_or("")
                .split(';')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::parse)
                .collect::<Result<_, _>>()
                .context("the tone curve")?;
            let points: Vec<(f64, f64)> = c.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect();
            let gamma = if on(&n, "is_gamma") { Some(number(&n, "gamma")?) } else { None };
            draw(&points, on(&n, "smooth"), gamma)
        }
        None => vec![],
    };
    Ok(Imppg { values: v, curve })
}

/// Points along the curve that ImPPG makes of its handles: straight, Catmull-Rom or gamma.
fn draw(p: &[(f64, f64)], smooth: bool, gamma: Option<f64>) -> Vec<(f64, f64)> {
    let (Some(first), Some(last)) = (p.first(), p.last()) else { return vec![] };
    let mut out = vec![(0.0, first.1)];
    for i in 0..p.len() - 1 {
        let (a, b) = (p[i], p[i + 1]);
        let slope = |q: (f64, f64), r: (f64, f64)| if r.0 > q.0 { (r.1 - q.1) / (r.0 - q.0) } else { 0.0 };
        let w = b.0 - a.0;
        let (m0, m1) = (slope(if i > 0 { p[i - 1] } else { a }, b) * w, slope(a, p.get(i + 2).copied().unwrap_or(b)) * w);
        for k in 0..=8 {
            let t = k as f64 / 8.0;
            let y = match gamma {
                Some(g) => a.1 + t.powf(1.0 / g) * (b.1 - a.1),
                None if smooth => {
                    let (t2, t3) = (t * t, t * t * t);
                    (2.0 * t3 - 3.0 * t2 + 1.0) * a.1 + (t3 - 2.0 * t2 + t) * m0 + (3.0 * t2 - 2.0 * t3) * b.1 + (t3 - t2) * m1
                }
                None => a.1 + t * (b.1 - a.1),
            };
            out.push((a.0 + t * w, y.clamp(0.0, 1.0)));
        }
    }
    out.push((1.0, last.1));
    out
}

/// A process icon and the processes in it, in the order they are applied.
#[derive(Debug, PartialEq, Serialize)]
pub struct Icon {
    pub name: String,
    pub processes: Vec<String>,
    /// A ProcessContainer, also when only one process is in it.
    pub container: bool,
}

pub fn icons(p: &Path) -> Result<Vec<Icon>> {
    let text = std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?;
    read_icons(&text).with_context(|| format!("in {}", p.display()))
}

fn read_icons(text: &str) -> Result<Vec<Icon>> {
    let d = Document::parse(text)?;
    let instances: Vec<Node> = d.root_element().children().filter(|n| n.tag_name().name() == "instance").collect();
    fn class(n: &Node) -> String {
        n.attribute("class").unwrap_or("?").to_string()
    }
    let icons = d.root_element().children().filter(|n| n.tag_name().name() == "icon");
    Ok(icons
        .map(|i| {
            let n = instances.iter().find(|n| n.attribute("id").is_some() && n.attribute("id") == i.attribute("instance"));
            let inner: Vec<String> = n.iter().flat_map(|n| n.children()).filter(|c| c.tag_name().name() == "instance").map(|c| class(&c)).collect();
            let processes = if inner.is_empty() { n.iter().map(|n| class(n)).collect() } else { inner };
            let container = n.is_some_and(|n| class(n) == "ProcessContainer");
            Icon { name: i.attribute("id").unwrap_or("").to_string(), processes, container }
        })
        .collect())
}

/// The icon that the script takes when none is named; `None` when it cannot tell.
pub fn usual_icon(icons: &[Icon]) -> Option<&Icon> {
    let several: Vec<&Icon> = icons.iter().filter(|i| i.container).collect();
    let named = icons.iter().find(|i| i.name == "sunlapse");
    named.or_else(|| (several.len() == 1).then(|| several[0])).or_else(|| (icons.len() == 1).then(|| &icons[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_values_of_imppg_are_read() {
        let s = read_imppg(crate::imppg::DEFAULT_LOOK).unwrap();
        let v: Vec<String> = s.values.iter().map(|(k, v)| format!("{k} {v}")).collect();
        assert_eq!(v, ["L–R sigma 1.70", "L–R iterations 40", "Deringing on", "Unsharp sigma 1.30", "Unsharp amount 1.30"]);
        let two = r#"<imppg><unsharp_mask_list><unsharp_mask sigma="1.3" amount_min="1" amount_max="1.5"/><unsharp_mask sigma="0.8" amount_min="1" amount_max="2"/></unsharp_mask_list></imppg>"#;
        let names: Vec<String> = read_imppg(two).unwrap().values.into_iter().map(|v| v.0).collect();
        assert_eq!(names, ["Unsharp sigma", "Unsharp amount", "Unsharp 2 sigma", "Unsharp 2 amount"]);
        // the curve goes through its handles
        for h in [(0.015, 0.14), (0.12, 0.82), (1.0, 0.11)] {
            assert!(s.curve.iter().any(|c| (c.0 - h.0).abs() < 1e-9 && (c.1 - h.1).abs() < 1e-9), "{h:?}");
        }
        assert!(read_imppg("<imppg><lucy-richardson sigma=\"x\"/></imppg>").is_err());
    }

    #[test]
    fn a_gamma_curve_is_drawn_between_its_two_ends() {
        let c = draw(&[(0.0, 0.0), (1.0, 1.0)], false, Some(2.0));
        assert!(c.iter().any(|p| (p.0 - 0.25).abs() < 1e-9 && (p.1 - 0.5).abs() < 1e-9));
    }

    #[test]
    fn icons_and_their_processes_are_read() {
        let t = r#"<xpsm version="1.0" xmlns="http://www.pixinsight.com/xpsm">
            <instance class="ProcessContainer" id="a_i"><instance class="CurvesTransformation"/><instance class="SCNR"/></instance>
            <instance class="PixelMath" id="b_i"><parameter id="x" value="1"/></instance>
            <icon id="orange" instance="a_i"/><icon id="other" instance="b_i"/></xpsm>"#;
        let i = read_icons(t).unwrap();
        assert_eq!(i[0], Icon { name: "orange".into(), processes: vec!["CurvesTransformation".into(), "SCNR".into()], container: true });
        assert_eq!(i[1].processes, ["PixelMath"]);
        assert_eq!(usual_icon(&i).unwrap().name, "orange");
        assert!(usual_icon(&[]).is_none());
    }
}
