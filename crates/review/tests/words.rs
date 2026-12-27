//! The words of the window in its languages: every text is there in each of them, with the same parts (docs/translating.md).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Words = BTreeMap<String, String>;

fn ui() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ui")
}

fn words(lang: &str) -> Words {
    let t = std::fs::read_to_string(ui().join(format!("words-{lang}.js"))).unwrap();
    let body = t.split_once(&format!("WORDS.{lang} = ")).expect("the list").1.trim_end().trim_end_matches(';');
    let all: Words = serde_json::from_str(body).unwrap_or_else(|e| panic!("words-{lang}.js: {e}"));
    // one that is there twice would be lost without a word
    assert_eq!(all.len(), body.lines().filter(|l| l.trim_start().starts_with('"')).count(), "words-{lang}.js has a key twice");
    all
}

/// The files of the window that have texts.
fn sources() -> Vec<(String, String)> {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_string();
    let all = std::fs::read_dir(ui()).unwrap().flatten().map(|e| e.path());
    let all = all.filter(|p| p.extension().is_some_and(|e| e == "js" || e == "html") && !name(p).starts_with("words"));
    let mut all: Vec<_> = all.map(|p| (name(&p), std::fs::read_to_string(&p).unwrap())).collect();
    all.sort();
    all
}

/// What stands between braces.
fn parts(t: &str) -> BTreeSet<&str> {
    t.split('{').skip(1).filter_map(|s| s.split_once('}')).map(|s| s.0).collect()
}

fn numbers(t: &str) -> Vec<String> {
    let all = t.split(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').map(|n| n.trim_matches(['.', ',']).replace(',', "."));
    let mut all: Vec<String> = all.filter(|n| !n.is_empty()).collect();
    all.sort();
    all
}

/// The keys that a source names: `'days.open'` as a whole, and `'days.state.'` as the beginning of several.
fn named<'a>(t: &'a str, firsts: &BTreeSet<&str>) -> (BTreeSet<&'a str>, BTreeSet<&'a str>) {
    let (mut whole, mut begins) = (BTreeSet::new(), BTreeSet::new());
    for s in t.split(['\'', '"', '`']) {
        let s = s.split("${").next().unwrap_or(s);
        let is_key = s.contains('.') && !s.ends_with(".js") && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
        if is_key && firsts.contains(s.split('.').next().unwrap_or("")) {
            if s.ends_with('.') { &mut begins } else { &mut whole }.insert(s);
        }
    }
    (whole, begins)
}

/// The key without `_one` or `_other`.
fn plain(k: &str) -> &str {
    k.strip_suffix("_one").or(k.strip_suffix("_other")).unwrap_or(k)
}

#[test]
fn every_language_has_every_text_with_the_same_parts() {
    let en = words("en");
    let mut wrong = vec![];
    for lang in ["es", "fr"] {
        let own = words(lang);
        wrong.extend(en.keys().filter(|k| !own.contains_key(*k)).map(|k| format!("{lang} lacks {k}")));
        for (k, t) in &own {
            let Some(e) = en.get(k) else {
                wrong.push(format!("{lang} has {k}, which English has not"));
                continue;
            };
            let mut say = |what: &str| wrong.push(format!("{lang} {k}: {what}: {t:?}, in English {e:?}"));
            let (a, b) = (parts(e), parts(t));
            // "one picture" may do without its number
            if a != b && !(k.ends_with("_one") && a.symmetric_difference(&b).all(|p| *p == "n")) {
                say("other parts");
            }
            if numbers(e) != numbers(t) {
                say("other numbers");
            }
            if t.is_empty() || (t.contains("  ") && !e.contains("  ")) || (t.trim() != t && e.trim() == e) {
                say("a space too many");
            }
            if t.contains('\'') {
                say("an apostrophe is ’");
            }
            if lang == "fr" && ([" :", " %", " ;", " !", " ?", " »", "« "].iter().any(|s| t.contains(s))) {
                say("it needs a no-break space");
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_text_that_is_used_is_there_and_no_other() {
    let en = words("en");
    let firsts: BTreeSet<&str> = en.keys().filter_map(|k| k.split('.').next()).collect();
    let has = |k: &str| en.contains_key(k) || en.contains_key(&format!("{k}_other"));
    let (mut wrong, mut used, mut begins) = (vec![], BTreeSet::new(), BTreeSet::new());
    let all = sources();
    for (file, t) in &all {
        let (w, b) = named(t, &firsts);
        wrong.extend(w.iter().filter(|k| !has(k)).map(|k| format!("{file} names {k}, which is not there")));
        wrong.extend(b.iter().filter(|b| !en.keys().any(|k| k.starts_with(**b))).map(|b| format!("{file} names {b}…, and none begins so")));
        used.extend(w);
        begins.extend(b);
    }
    for k in en.keys() {
        let free = ["rust.", "app.", "count."].iter().any(|f| k.starts_with(f));
        if !free && !used.contains(plain(k)) && !begins.iter().any(|b| k.starts_with(b)) {
            wrong.push(format!("nothing uses {k}"));
        }
        if k != plain(k) && !["_one", "_other"].iter().all(|e| en.contains_key(&format!("{}{e}", plain(k)))) {
            wrong.push(format!("{k} has only one of its two forms"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_page_has_the_english_words() {
    let en = words("en");
    let mut wrong = vec![];
    for (file, t) in sources().iter().filter(|s| s.0.ends_with(".html")) {
        for tag in t.split('<').skip(1) {
            let (tag, text) = tag.split_once('>').unwrap_or((tag, ""));
            let value = |name: &str| tag.split_once(&format!(" {name}=\"")).and_then(|s| s.1.split('"').next());
            for (key, text) in [("data-t", Some(text)), ("data-t-title", value("title")), ("data-t-label", value("aria-label"))] {
                if let Some(k) = value(key).filter(|k| en.get(*k).map(String::as_str) != text) {
                    wrong.push(format!("{file}: {k} is {text:?} in the page and {:?} in the list", en.get(k)));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A text of the sources with every `{…}` as `{}`.
fn blank(t: &str) -> String {
    let mut out = String::new();
    for (i, s) in t.split('{').enumerate() {
        match s.split_once('}').filter(|_| i > 0) {
            Some((_, rest)) => out += &format!("{{}}{rest}"),
            None => out += s,
        }
    }
    out
}

/// The sources of all crates, as one text: with their quotation marks as they are meant, and lines that go on joined.
fn rust() -> String {
    fn below(d: &Path, out: &mut String) {
        for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
            if p.is_dir() {
                below(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                let t = std::fs::read_to_string(p).unwrap();
                let mut lines = t.split("\\\n");
                out.push_str(lines.next().unwrap_or(""));
                lines.for_each(|l| out.push_str(l.trim_start()));
            }
        }
    }
    let mut out = String::new();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for c in std::fs::read_dir(crates).unwrap().flatten().map(|c| c.path().join("src")).filter(|c| c.is_dir()) {
        below(&c, &mut out);
    }
    out.replace("\\\"", "\"")
}

#[test]
fn the_sentences_of_the_rust_side_are_still_the_same() {
    // line by line, because the braces of the code are none of a text's
    let there: Vec<String> = rust().lines().filter(|l| l.contains('"')).map(|l| l.split_once('"').map_or("", |l| l.1)).map(blank).collect();
    let en = words("en");
    let of_rust = en.iter().filter(|(k, _)| k.starts_with("rust.") || k.starts_with("app.") && !k.starts_with("app.menu."));
    // three pieces of a reason are exchanged afterwards (scan.rs), and what the system says is its own
    let as_made = |t: &str| {
        let t = t.replace("that of the frames around it", "this folder's median").replace("of the frames around it", "of this folder's median");
        blank(&t.replace("a stack of few frames?", "nearly black"))
    };
    let of_rust = of_rust.filter(|(k, _)| !k.starts_with("rust.os."));
    let gone: Vec<String> = of_rust.filter(|(_, t)| !there.iter().any(|l| l.contains(&as_made(t)))).map(|(k, t)| format!("{k}: {t}")).collect();
    assert!(gone.is_empty(), "no Rust source has\n{}", gone.join("\n"));
}
