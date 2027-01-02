#!/usr/bin/env python3
"""Makes the manual of one version for the web site, from the files in docs/.

    python3 scripts/manual.py 1.0.0-beta.14 "/path/to/skyctl.space"

It writes sunlapse/manual/ (the newest version) and sunlapse/manual/1.0-beta-14/ (the same, which stays when a newer one comes).
A link or a chapter of the guide that has no page stops it. Needs the package `markdown`.
"""
import hashlib, html, json, re, shutil, struct, sys
from pathlib import Path

import markdown

DOCS = Path(__file__).resolve().parent.parent / "docs"
REPO = "https://github.com/skyctl-space/sunlapse"

# name of the page, its title, and what is in it: a file, or chapters of the guide
PAGES = [
    ("index", None, "README.md"),
    ("first-timelapse", None, "walkthrough.md"),
    ("features", None, "features.md"),
    ("a-day", "A day, from opening to the video", ["A day", "Draft and frame", "Removing a day", "What is on the disk", "What is decided for you"]),
    ("your-pictures", "Your pictures and videos", ["Stacks of other programs", "Stacks from videos", "Several exposures"]),
    ("moon-planets-eclipses", None, ["The Moon, planets and eclipses"]),
    ("alt-azimuth", "Alt-azimuth mounts and field rotation", ["Alt-azimuth mounts"]),
    ("frames", "Frames, keys and the command line", ["Frames", "On the command line"]),
    ("look", None, ["Look", "Sharpening", "Color", "Color with PixInsight", "Curves", "Comparing, and going back", "Bringing settings along"]),
    ("video", None, ["Video and copies"]),
    ("files", None, ["Pictures for PixInsight and other programs"]),
    ("measuring", None, ["Measuring"]),
    ("settings", "Settings, language and disk space", ["Settings", "Freeing disk space"]),
    ("how-it-works", None, "how-it-works.md"),
    ("install", None, "install.md"),
    ("changes", None, "changes.md"),
]
GROUPS = [("Start", ["index", "first-timelapse", "features"]), ("In detail", [p[0] for p in PAGES[3:13]]), ("Behind it", ["how-it-works", "install", "changes"])]


def slug(t):
    """The name that GitHub gives to a heading."""
    t = re.sub(r"[*`]|\[([^\]]*)\]\([^)]*\)", lambda m: m.group(1) or "", t).strip().lower()
    return re.sub(r"[^\w\- ]", "", t).replace(" ", "-")


def chapters(text):
    """[(level, title, text below it)] of a file; # in a block of code is no heading."""
    out, code = [], False
    for line in text.splitlines():
        code ^= line.startswith("```")
        m = None if code else re.match(r"(#+) (.*)", line)
        if m:
            out.append((len(m[1]), m[2], []))
        elif out:
            out[-1][2].append(line)
    return [(l, t, "\n".join(b).strip()) for l, t, b in out]


def size_of(p):
    """Width and height of a JPEG or PNG."""
    d = p.read_bytes()
    if d[:4] == b"\x89PNG":
        return struct.unpack(">II", d[16:24])
    i = 2
    while d[i + 1] not in (0xC0, 0xC1, 0xC2):
        i += 2 + struct.unpack(">H", d[i + 2 : i + 4])[0]
    return struct.unpack(">HH", d[i + 5 : i + 9])[::-1]


def gather():
    """The parts of each page, and which page an address like `guide.md#look` is on."""
    guide = chapters((DOCS / "guide.md").read_text())
    left = {t for _, t, _ in guide[1:]}
    pages, where = [], {"guide.md": "a-day.html"}
    for name, title, what in PAGES:
        if isinstance(what, str):
            parts = chapters((DOCS / what).read_text())
            where[what] = f"{name}.html"
            source = what
        else:
            parts = [next(c for c in guide if c[1] == t) for t in what]
            left -= set(what)
            source = "guide.md"
        title = title or parts[0][1]
        alone = title == parts[0][1]
        out = []
        for i, (level, t, body) in enumerate(parts):
            if isinstance(what, list):
                level = 1 if i == 0 and alone else 2
            where[f"{source}#{slug(t)}"] = f"{name}.html" + ("" if i == 0 and alone else f"#{slug(t)}")
            out.append((level, t, body))
        if not alone:
            out.insert(0, (1, title, ""))
        pages.append((name, title, out))
    assert not left, f"no page has these chapters of the guide: {left}"
    return pages, where


def build(version, site):
    pages, where = gather()
    titles = {n: t for n, t, _ in pages}
    said = version.replace("-beta.", " beta ").replace(".0 beta", " beta").replace(".0-rc", " rc")
    folder = said.replace(" ", "-")
    root = site / "sunlapse" / "manual"
    (root / "img").mkdir(parents=True, exist_ok=True)
    known = json.loads((root / "versions.json").read_text()) if (root / "versions.json").exists() else []
    known = [{"name": said, "folder": folder}] + [k for k in known if k["folder"] != folder]
    for old in root.glob("*.html"):
        old.unlink()
    shutil.rmtree(root / folder, ignore_errors=True)
    (root / folder).mkdir()

    def link(m, own):
        to = m.group(1)
        if re.match(r"[a-z]+:", to):
            return m.group(0)
        to = html.unescape(to)
        to = f"{own}{to}" if to.startswith("#") else to
        if to in where:
            return f'href="{where[to]}"'
        file = to.split("#")[0]
        path = (DOCS / file).resolve()
        assert path.exists() and file not in where, f"{own}: nothing is at {to}"
        return f'href="{REPO}/blob/v{version}/{path.relative_to(DOCS.parent)}"'

    for name, title, parts in pages:
        own = next(w if isinstance(w, str) else "guide.md" for n, _, w in PAGES if n == name)
        body, inside = [], []
        for level, t, text in parts:
            words = re.sub(r"</?p>", "", markdown.markdown(t))
            if level == 1:
                body.append(f"<h1>{words}</h1>")
            else:
                body.append(f'<h{level} id="{slug(t)}">{words}<a class="here" href="#{slug(t)}" aria-label="Link to this part">#</a></h{level}>')
                if level == 2:
                    inside.append((slug(t), re.sub(r"<[^>]+>", "", words)))
            text = markdown.markdown(text, extensions=["tables", "fenced_code", "sane_lists"])
            body.append(re.sub(r'href="([^"]*)"', lambda m: link(m, own), text))
        page = "\n".join(body)
        page = re.sub(r"<thead>\s*<tr>\s*(<th[^>]*></th>\s*)+</tr>\s*</thead>", "", page)
        wide = lambda m: f'<div class="wide" tabindex="0" role="region" aria-label="Table">{m.group(0)}</div>'
        page = re.sub(r"<table>.*?</table>", wide, page, flags=re.S)

        def picture(m):
            p = DOCS / m.group(2)
            kept = f"{p.stem}-{hashlib.sha256(p.read_bytes()).hexdigest()[:8]}{p.suffix}"
            shutil.copyfile(p, root / "img" / kept)
            w, h = size_of(p)
            return f'<img alt="{m.group(1)}" src="@img/{kept}" width="{w}" height="{h}" loading="lazy" />'

        page = re.sub(r'<img alt="([^"]*)" src="([^"]*)" ?/>', picture, page)
        if name == "changes":
            all_ = "".join(f'<li><a href="@root{k["folder"]}/index.html">SunLapse {k["name"]}</a></li>' for k in known)
            page = page.replace("</h1>", f'</h1>\n<div class="kept"><p>Manuals of single versions:</p><ul>{all_}</ul></div>', 1)
        names = [n for n, _, _ in pages]
        i = names.index(name)
        steps = "".join(f'<a class="{c}" href="{names[j]}.html"><span>{w}</span>{html.escape(titles[names[j]])}</a>' for c, w, j in (("back", "Before", i - 1), ("on", "Next", i + 1)) if 0 <= j < len(names))
        def entry(n):
            sub = "".join(f'<li><a href="#{s}">{html.escape(html.unescape(t))}</a></li>' for s, t in inside) if n == name and n != "index" and len(inside) > 1 else ""
            here = ' aria-current="page"' if n == name else ""
            return f'<li><a href="{n}.html"{here}>{html.escape("Overview" if n == "index" else titles[n])}</a>{f"<ul>{sub}</ul>" if sub else ""}</li>'
        nav = "".join(f"<h2>{g}</h2><ul>{''.join(entry(n) for n in of)}</ul>" for g, of in GROUPS)
        head = title if name == "index" else f"{title}: the SunLapse manual"
        for at, up, deep in ((root, "", ""), (root / folder, "../", "../")):
            canonical = f"https://skyctl.space/sunlapse/manual/{'' if name == 'index' else name + '.html'}"
            text = PAGE.format(head=html.escape(head), canonical=canonical, up=up, site=deep + "../../", nav=nav, page=page, steps=steps, version=said, folder=folder)
            (at / f"{name}.html").write_text(text.replace("@img/", up + "img/").replace("@root", up))
    (root / "versions.json").write_text(json.dumps(known, indent=1) + "\n")
    print(f"{len(pages)} pages for {said} in {root}")


PAGE = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>{head}</title>
<meta name="description" content="The manual of SunLapse {version}, which makes timelapses of the Sun, the Moon and planets.">
<link rel="canonical" href="{canonical}">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="theme-color" content="#0E0C0B">
<link rel="icon" href="{site}img/sunlapse.png" type="image/png">
<link rel="stylesheet" href="{site}site.css">
<link rel="stylesheet" href="{up}manual.css">
</head>
<body>
<a class="skip" href="#main">Skip to the content</a>
<header class="hd"><div class="w">
  <a class="brand" href="{site}sunlapse/index.html"><img src="{site}img/sunlapse.svg" width="30" height="30" alt="">SunLapse</a>
  <nav aria-label="Main"><a href="{up}index.html">Manual</a><a href="https://github.com/skyctl-space/sunlapse/releases/latest">Download</a><a href="https://github.com/skyctl-space/sunlapse">GitHub</a></nav>
</div></header>
<div class="w book">
<nav class="chapters" aria-label="Chapters"><details open><summary>Chapters</summary>
<p class="of">For version {version}. <a href="changes.html">Other versions</a></p>
{nav}
</details></nav>
<main id="main">
<p class="newer" id="newer" hidden></p>
{page}
<nav class="steps" aria-label="Next chapter">{steps}</nav>
</main>
</div>
<footer class="ft"><div class="w">
  <nav aria-label="Pages"><a href="{site}index.html">skyctl.space</a><a href="{site}sunlapse/index.html">SunLapse</a><a href="https://github.com/skyctl-space/sunlapse/issues">Report a problem</a></nav>
</div></footer>
<script>
// a small screen begins with the list of chapters closed
if (matchMedia('(max-width:899px)').matches) document.querySelector('.chapters details').open = false;
fetch('{up}versions.json').then(r => r.json()).then(all => {{
  if (all[0].folder === '{folder}') return;
  const p = document.getElementById('newer'), a = document.createElement('a');
  a.href = '{up}index.html'; a.textContent = `The newest is ${{all[0].name}}`;
  p.append('This is the manual of version {version}. ', a, '.'); p.hidden = false;
}}).catch(() => {{}});
</script>
</body>
</html>
"""

if __name__ == "__main__":
    build(sys.argv[1], Path(sys.argv[2]))
