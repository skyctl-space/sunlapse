//! The settings files of ImPPG (XML) and PixInsight (process icons, XPSM).

use crate::{Adaptive, Color, Contrast, Joined, Kind, Levels, Mask, Read, Sharpening, Tone};
use anyhow::{bail, Context, Result};
use roxmltree::{Document, Node};

pub fn kind(text: &str) -> Option<Kind> {
    match Document::parse(text).ok()?.root_element().tag_name().name() {
        "imppg" => Some(Kind::Sharpening),
        "xpsm" => Some(Kind::Color),
        _ => None,
    }
}

fn number(n: &Node, name: &str) -> Result<f32> {
    let v = n.attribute(name).with_context(|| format!("<{}> has no {name}", n.tag_name().name()))?;
    v.trim().parse().with_context(|| format!("{name} is \"{v}\""))
}

fn on(n: &Node, name: &str) -> bool {
    n.attribute(name) == Some("true")
}

pub fn imppg(text: &str) -> Result<Read<Sharpening>> {
    let d = Document::parse(text)?;
    if d.root_element().tag_name().name() != "imppg" {
        bail!("these are not settings of ImPPG");
    }
    let find = |name: &str| d.descendants().find(|n| n.has_tag_name(name));
    let mut s = Sharpening { sigma: 0.0, iterations: 0, prevent_ringing: false, masks: vec![], tone: Tone::default(), ..Sharpening::default() };
    if let Some(n) = find("lucy-richardson") {
        (s.sigma, s.iterations, s.prevent_ringing) = (number(&n, "sigma")?, number(&n, "iterations")?.round() as u32, on(&n, "deringing"));
    }
    for n in d.descendants().filter(|n| n.has_tag_name("unsharp_mask")) {
        let adaptive = if on(&n, "adaptive") {
            Some(Adaptive { dark: number(&n, "amount_min")?, threshold: number(&n, "amount_threshold")?, width: number(&n, "amount_width")? })
        } else {
            None
        };
        s.masks.push(Mask { sigma: number(&n, "sigma")?, amount: number(&n, "amount_max")?, adaptive });
    }
    if let Some(n) = find("tone_curve") {
        let c: Vec<f32> = n
            .text()
            .unwrap_or("")
            .split(';')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(str::parse)
            .collect::<Result<_, _>>()
            .context("the tone curve")?;
        let points: Vec<_> = c.as_chunks::<2>().0.iter().map(|p| (p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0))).collect();
        s.tone = Tone::through(&points, if on(&n, "smooth") { Joined::Smooth } else { Joined::Straight });
        if on(&n, "is_gamma") {
            s.tone.gamma = Some(number(&n, "gamma")?);
        }
    }
    if let Some(n) = find("normalization").filter(|n| on(n, "enabled")) {
        s.normalize = Some(Levels { min: number(&n, "min")?, max: number(&n, "max")? });
    }
    Ok(Read { settings: s, left_out: vec![] })
}

fn class<'a>(n: &Node<'a, '_>) -> &'a str {
    n.attribute("class").unwrap_or("?")
}

fn children<'a, 'b>(n: Node<'a, 'b>, name: &'static str) -> impl Iterator<Item = Node<'a, 'b>> {
    n.children().filter(move |c| c.tag_name().name() == name)
}

/// The names of the process icons in a file, the one that is taken without being asked for first.
pub fn icons(text: &str) -> Result<Vec<String>> {
    let d = Document::parse(text)?;
    let name = |i: &Node| i.attribute("id").unwrap_or("").to_string();
    let container =
        |i: &Node| children(d.root_element(), "instance").any(|n| n.attribute("id") == i.attribute("instance") && class(&n) == "ProcessContainer");
    let mut v: Vec<(bool, bool, String)> = children(d.root_element(), "icon").map(|i| (name(&i) != "sunlapse", !container(&i), name(&i))).collect();
    v.sort_by_key(|i| (i.0, i.1));
    Ok(v.into_iter().map(|i| i.2).collect())
}

pub fn pixinsight(text: &str, icon: Option<&str>) -> Result<Read<Color>> {
    let d = Document::parse(text)?;
    let all = icons(text)?;
    let name = match icon {
        Some(i) => all.iter().find(|n| *n == i).with_context(|| format!("there is no icon \"{i}\", only {}", all.join(", ")))?,
        None => all.first().context("there are no process icons in it (Process > Process Icons > Save Process Icons)")?,
    };
    let instance = children(d.root_element(), "icon").find(|i| i.attribute("id") == Some(name)).and_then(|i| i.attribute("instance"));
    let top =
        children(d.root_element(), "instance").find(|n| instance.is_some() && n.attribute("id") == instance).context("the icon has no process")?;
    let steps: Vec<Node> = if class(&top) == "ProcessContainer" { children(top, "instance").collect() } else { vec![top] };
    let same = Tone::through(&[(0.0, 0.0), (1.0, 1.0)], Joined::Akima);
    let mut c = Color { all: same.clone(), red: same.clone(), green: same.clone(), blue: same.clone(), saturated: same, ..Color::natural() };
    let (mut left_out, mut curves) = (vec![], false);
    for n in steps.iter().filter(|n| n.attribute("enabled") != Some("false")) {
        let value = |id: &str| -> Result<f32> {
            let p = children(*n, "parameter").find(|p| p.attribute("id") == Some(id)).with_context(|| format!("{} has no {id}", class(n)))?;
            number(&p, "value")
        };
        match class(n) {
            "LocalHistogramEqualization" => {
                if curves {
                    left_out.push("the order: local contrast comes before the curves here".to_string());
                }
                c.contrast.push(Contrast { radius: value("radius")?, limit: value("slopeLimit")?, amount: value("amount")? });
            }
            "CurvesTransformation" if curves => left_out.push("a second CurvesTransformation".into()),
            "CurvesTransformation" => {
                curves = true;
                for t in children(*n, "table") {
                    let id = t.attribute("id").unwrap_or("?");
                    let points = children(t, "tr")
                        .map(|r| {
                            let at = |id: &str| children(r, "td").find(|c| c.attribute("id") == Some(id)).context("a point without a number");
                            Ok((number(&at("x")?, "value")?.clamp(0.0, 1.0), number(&at("y")?, "value")?.clamp(0.0, 1.0)))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    let kind = format!("{id}t");
                    let kind = children(*n, "parameter").find(|p| p.attribute("id") == Some(&kind)).and_then(|p| p.attribute("value"));
                    let tone = Tone::through(&points, if kind == Some("Linear") { Joined::Straight } else { Joined::Akima });
                    match id {
                        "R" => c.red = tone,
                        "G" => c.green = tone,
                        "B" => c.blue = tone,
                        "K" => c.all = tone,
                        "S" => c.saturated = tone,
                        _ if tone.curve().is_neutral() => {}
                        _ => left_out.push(format!("the {id} curve")),
                    }
                }
            }
            "ConvertToRGBColor" => {}
            other => left_out.push(other.to_string()),
        }
    }
    Ok(Read { settings: c, left_out })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_of_imppg_are_read() {
        let s = imppg(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<imppg>
    <lucy-richardson sigma="1.56890" iterations="50" deringing="true"/>
    <unsharp_mask_list>
        <unsharp_mask adaptive="false" sigma="1.30000" amount_min="1.00000" amount_max="1.53600" amount_threshold="0.01000" amount_width="0.10000"/>
        <unsharp_mask adaptive="true" sigma="0.84090" amount_min="0.70000" amount_max="2.39570" amount_threshold="0.01000" amount_width="0.10000"/>
    </unsharp_mask_list>
    <tone_curve smooth="false" is_gamma="false">0.00000;0.00000;0.00493;0.04286;1.00000;0.00000;</tone_curve>
    <normalization enabled="true" min="0.10000" max="1.50000"/>
</imppg>"#,
        )
        .unwrap()
        .settings;
        assert_eq!((s.sigma, s.iterations, s.prevent_ringing), (1.5689, 50, true));
        assert_eq!(s.masks[0], Mask { sigma: 1.3, amount: 1.536, adaptive: None });
        assert_eq!(s.masks[1].adaptive, Some(Adaptive { dark: 0.7, threshold: 0.01, width: 0.1 }));
        assert_eq!((s.tone.points[1], s.tone.join, s.normalize), ((0.00493, 0.04286), Joined::Straight, Some(Levels { min: 0.1, max: 1.5 })));
        assert!(imppg("<imppg><lucy-richardson sigma=\"x\"/></imppg>").is_err() && imppg("<a/>").is_err());
    }

    const ICONS: &str = r#"<xpsm version="1.0" xmlns="http://www.pixinsight.com/xpsm">
        <instance class="PixelMath" id="b_i"><parameter id="x" value="1"/></instance>
        <instance class="ProcessContainer" id="a_i">
          <instance class="LocalHistogramEqualization" enabled="true"><parameter id="radius" value="38"/><parameter id="slopeLimit" value="1.5"/><parameter id="amount" value="0.180"/></instance>
          <instance class="LocalHistogramEqualization" enabled="false"/>
          <instance class="ConvertToRGBColor"/>
          <instance class="CurvesTransformation">
            <table id="R" rows="2"><tr><td id="x" value="0.1"/><td id="y" value="0"/></tr><tr><td id="x" value="1"/><td id="y" value="1"/></tr></table>
            <parameter id="Rt" value="Linear"/>
            <table id="S" rows="2"><tr><td id="x" value="0"/><td id="y" value="0"/></tr><tr><td id="x" value="1"/><td id="y" value="1"/></tr></table>
            <table id="L" rows="1"><tr><td id="x" value="0"/><td id="y" value="0.5"/></tr></table>
          </instance>
          <instance class="SCNR"/>
        </instance>
        <icon id="other" instance="b_i"/><icon id="orange" instance="a_i"/></xpsm>"#;

    #[test]
    fn a_process_icon_becomes_color_settings_and_says_what_is_missing() {
        assert_eq!(icons(ICONS).unwrap(), ["orange", "other"]);
        let r = pixinsight(ICONS, None).unwrap();
        assert_eq!(r.settings.contrast, [Contrast { radius: 38.0, limit: 1.5, amount: 0.18 }]);
        assert_eq!(r.settings.red, Tone::through(&[(0.1, 0.0), (1.0, 1.0)], Joined::Straight));
        assert_eq!(r.left_out, ["the L curve", "SCNR"]);
        assert_eq!(pixinsight(ICONS, Some("other")).unwrap().left_out, ["PixelMath"]);
        assert!(pixinsight(ICONS, Some("nothing")).unwrap_err().to_string().contains("orange, other"));
        assert_eq!((kind(ICONS), kind("<imppg/>"), kind("<a/>")), (Some(Kind::Color), Some(Kind::Sharpening), None));
    }
}
