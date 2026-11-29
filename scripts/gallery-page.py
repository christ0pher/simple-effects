#!/usr/bin/env python3
"""The site's pages (spec docs/spec.md SFX-203, SFX-252), built from site/presets.json: the
front page site/index.html (what the library is, the install lines of the guide's "Getting
started", links to the guide (SFX-251), the API docs and the repository, three presets in
motion and the gallery of all of them, each card a thumbnail), a page per preset
site/effects/<name>.html (its still or clip, description, controls, spawn snippet and cost)
and their stylesheet site/style.css. Static HTML and CSS, no script, no request to another site.

    scripts/gallery-page.py             write the pages (no GPU needed; `just pages`)
    scripts/gallery-page.py --check     write nothing; fail if a page differs from what
                                        would be written, or is one too many (`just check`)
    scripts/gallery-page.py data DIR OUT
                                        the data file OUT from the editor's replies in DIR and
                                        the entries site/presets.json has for the other presets
                                        (run by scripts/gallery.sh, which also makes the
                                        pictures and clips and puts OUT in its place; needs
                                        a GPU)

Everything a page says about a preset comes from presets.json, which holds what the editor's
control server replied: nothing here reads an effect file.
"""

import html
import json
import pathlib
import re
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
EFFECTS = ROOT / "crates/bevy_simple_effects/assets/effects"
SITE = ROOT / "site"
DATA = SITE / "presets.json"
GETTING_STARTED = ROOT / "docs/guide/src/getting-started.md"
REPO = "https://github.com/christ0pher/simple-effects"

# The front page's three presets in motion, in their order. Each needs a clip
# (scripts/gallery.sh's `clip` table makes them).
FEATURED = ["campfire", "vacuum_explosion", "wind_gust_debris"]


# ---- The data file (written from the editor's replies) ----


def short(x):
    """A number as the effect file has it: the shortest decimal that is the same `f32` (the
    server sends an `f32` as the nearest `f64`), a whole number as an integer."""
    if isinstance(x, bool) or not isinstance(x, (int, float)):
        return x
    same = struct.unpack("f", struct.pack("f", x))[0]
    for digits in range(1, 10):
        y = float(f"{x:.{digits}g}")
        if struct.unpack("f", struct.pack("f", y))[0] == same:
            return int(y) if y == int(y) else y
    return x


def control(c):
    out = {
        "name": c["name"],
        "title": c["title"],
        "kind": c["kind"],
        "unit": c["unit"],
        "description": c["description"],
    }
    if c["kind"] == "slider":
        out["range"] = [short(v) for v in c["range"]]
        out["default"] = short(c["default"])
    elif c["kind"] == "color":
        out["default"] = [short(v) for v in c["default"]]
    else:
        raise SystemExit(f"{c['name']}: a control of an unknown kind {c['kind']!r}")
    return out


def entry(name, raw, descriptions):
    """One preset's entry from the replies kept in `raw`."""
    load = lambda what: json.loads((raw / f"{name}.{what}.json").read_text(encoding="utf-8"))
    status, quick, got = load("status"), load("quick"), load("get")
    for reply in (status, quick, got):
        if not reply.get("ok"):
            raise SystemExit(f"{name}: a refused request: {reply}")
    if status["effect"] != name or quick["effect"] != name:
        raise SystemExit(f"{name}: the editor showed {status['effect']}")
    at, motion = (raw / f"{name}.shot").read_text(encoding="utf-8").split()
    duration = short(got["values"]["effect.duration"])
    out = {
        "name": name,
        "description": descriptions[name],
        # Seconds its emitters emit; null: it loops.
        "duration": duration if duration > 0 else None,
        "prewarm": short(got["values"]["effect.prewarm"]),
        "controls": [control(c) for c in quick["controls"]],
        "cost": {
            "at": short(float(at)),
            "motion": motion,
            "intensity": short(status["intensity"]),
            "lod": short(status["lod"]),
            "copies": status["copies"],
            "viewport": status["viewport"],
            "particles": status["particles"]["live"],
            "capacity": status["particles"]["capacity"],
            "draws": status["draws"],
            "lights": status["lights"]["count"],
        },
    }
    clip = raw / f"{name}.clip"
    if clip.exists():
        kind, start, frames, fps, fade = clip.read_text(encoding="utf-8").split()
        out["clip"] = {
            "kind": kind,
            "start": short(float(start)),
            "frames": int(frames),
            "fps": int(fps),
            "fade": int(fade),
        }
    return out


def preset_names():
    """The presets: the effect files' names (their contents are the editor's to read)."""
    return sorted(f.name.removesuffix(".effect.ron") for f in EFFECTS.glob("*.effect.ron"))


def write_data(raw, out):
    """The data file `out`: the entries of the presets `raw` has replies for made anew, the
    others as site/presets.json has them, none for a preset that is gone."""
    old = {}
    if DATA.exists():
        old = {p["name"]: p for p in json.loads(DATA.read_text(encoding="utf-8"))["presets"]}
    effects = json.loads((raw / "effects.json").read_text(encoding="utf-8"))
    descriptions = {e["name"]: e["description"] for e in effects["effects"]}
    presets = []
    for name in preset_names():
        if (raw / f"{name}.status.json").exists():
            presets.append(entry(name, raw, descriptions))
        elif name in old:
            presets.append(old[name])
        else:
            raise SystemExit(f"{name}: no data yet (just gallery {name})")
    data = {
        "about": "Written by scripts/gallery.sh from the editor's replies (SFX-252); "
        "scripts/gallery-page.py builds the site's pages from it. Not edited by hand.",
        "presets": presets,
    }
    out.write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{out.name}: {len(presets)} presets")


# ---- The pages ----


def esc(text):
    return html.escape(text, quote=False)


def num(x):
    """A number as a page shows it: `1`, `0.25`."""
    x = short(x)
    return str(x) if isinstance(x, int) else repr(x)


def rust(x):
    """A number as an `f32` literal: `1.0`, `0.25`."""
    text = num(x)
    return text if "." in text or "e" in text else text + ".0"


def summary(description):
    """A description's first sentence: up to the first full stop that ends the text or is
    followed by a space and a capital letter."""
    m = re.search(r"\.(?= [A-Z])|\.$", description)
    return description[: m.end()] if m else description


def tagline(description):
    """A preset's tagline, the opening of its description: its first sentence up to its
    first colon, or the whole sentence where it has none, without the mark at its end
    ("A campfire on the ground")."""
    first = summary(description)
    return first.split(": ")[0].rstrip(".")


def attr(text):
    """A text as an attribute's value."""
    return html.escape(text, quote=True)


def install_lines():
    """The dependency lines as the guide's "Getting started" writes them: its first `toml`
    block."""
    text = GETTING_STARTED.read_text(encoding="utf-8")
    m = re.search(r"^```toml\n(.*?)^```$", text, re.S | re.M)
    if not m:
        raise SystemExit("getting-started.md: no toml block")
    return m.group(1).rstrip("\n")


def picture(p, up):
    """A preset's still, or for one with a clip two players of which the stylesheet shows
    one: the clip playing by itself (with controls, so it can be paused), or, for a reader
    who asked for less motion, the still with controls (its file is fetched only when
    played). What they show is said by the preset's tagline."""
    name = p["name"]
    still = f'{up}gallery/{name}.webp'
    what = attr(tagline(p["description"]))
    if "clip" not in p:
        return f'<img src="{still}" alt="{what}" width="960" height="540">'
    clip = f"{up}clips/{name}.mp4"
    return f"""<video class="motion" autoplay controls loop muted playsinline width="960" height="540" poster="{still}" aria-label="{what}, in motion">
          <source src="{clip}" type="video/mp4" media="(prefers-reduced-motion: no-preference)">
        </video>
        <video class="rest" controls loop muted playsinline preload="none" width="960" height="540" poster="{still}" aria-label="{what}: a still, and the clip when played">
          <source src="{clip}" type="video/mp4">
        </video>"""


def hero(p):
    name = p["name"]
    return f"""      <figure class="clip">
        {picture(p, "")}
        <figcaption>
          <h3><a href="effects/{name}.html"><code>{name}</code></a></h3>
          <p>{esc(tagline(p["description"]))}</p>
        </figcaption>
      </figure>"""


def card(p):
    """A preset's card: its thumbnail, its name and its tagline. The name is the card's one
    link; the stylesheet stretches it over the card."""
    name, what = p["name"], tagline(p["description"])
    return f"""      <figure class="card" id="{name}">
        <img src="thumbs/{name}.webp" alt="{attr(what)}" width="480" height="270" loading="lazy">
        <figcaption>
          <h3><a href="effects/{name}.html"><code>{name}</code></a></h3>
          <p>{esc(what)}</p>
        </figcaption>
      </figure>"""


INDEX = """<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>simple-effects</title>
  <meta name="description" content="A small, deterministic particle and VFX library for Bevy 0.20, with a live effect editor.">
  <link rel="stylesheet" href="style.css">
</head>
<body>
<main>
  <header>
    <h1>simple-effects</h1>
    <p>A small, deterministic particle and VFX library for Bevy 0.20, with a live effect editor
    that people and agents drive together. Effects are data: RON files you tune in the editor,
    spawn by name and drive with one number. The same definition, seed, inputs and time steps
    give the same particles, bit for bit.</p>
  </header>

  <h2>Use it</h2>
<pre tabindex="0" role="region" aria-label="The dependency lines"><code>{install}</code></pre>
  <nav>
    <a href="guide/">Guide</a>
    <a href="api/">API docs</a>
    <a href="{repo}">Repository</a>
    <a href="{repo}/blob/main/CHANGELOG.md">Changelog</a>
  </nav>

  <h2>In motion</h2>
  <section class="hero" aria-label="Three presets in motion">
{heroes}
  </section>

  <h2>The presets</h2>
  <p class="lead">{count} effects ship with the library. Each has a page with its controls, the code
  that spawns it and what it costs.</p>
  <section class="grid" aria-label="Every preset">
{cards}
  </section>

  <footer>
    Each picture is the preset in the editor, rendered offscreen (<code>scripts/gallery.sh</code>),
    most of them in its point-lit scene. MIT OR Apache-2.0.
  </footer>
</main>
</body>
</html>
"""


def index(presets):
    by_name = {p["name"]: p for p in presets}
    heroes = []
    for name in FEATURED:
        if "clip" not in by_name.get(name, {}):
            raise SystemExit(f"{name}: a featured preset without a clip (just gallery {name})")
        heroes.append(hero(by_name[name]))
    return INDEX.format(
        install=esc(install_lines()),
        repo=REPO,
        heroes="\n".join(heroes),
        count=len(presets),
        cards="\n".join(card(p) for p in presets),
    )


def controls_table(p):
    if not p["controls"]:
        return "  <p>This preset has no named controls.</p>"
    rows = []
    for c in p["controls"]:
        if c["kind"] == "slider":
            unit = f' {esc(c["unit"])}' if c["unit"] else ""
            span = f'{num(c["range"][0])} to {num(c["range"][1])}{unit}'
            default = num(c["default"])
        else:
            span = "linear RGB"
            default = ", ".join(num(v) for v in c["default"])
        rows.append(
            f'        <tr><td><code>{c["name"]}</code></td><td>{c["kind"]}</td>'
            f"<td>{span}</td><td>{default}</td><td>{esc(c['description'])}</td></tr>"
        )
    return """  <div class="scroll" tabindex="0" role="region" aria-label="The controls of {name}">
    <table class="controls">
      <thead>
        <tr><th>Control</th><th>Kind</th><th>Range</th><th>Default</th><th>What it does</th></tr>
      </thead>
      <tbody>
{rows}
      </tbody>
    </table>
  </div>""".format(name=p["name"], rows="\n".join(rows))


def snippet(p):
    """The Rust that spawns the preset: its name, the intensity, every control at its
    default, and for one with a duration the component that removes it once finished."""
    name, one_shot = p["name"], p["duration"] is not None
    uses = ["EffectInputs", "ParticleEffect"]
    if p["controls"]:
        uses.append("EffectControls")
    if one_shot:
        uses.append("DespawnWhenFinished")
    lines = [
        "use bevy::prelude::*;",
        f"use bevy_simple_effects::{{{', '.join(sorted(uses))}}};",
        "",
        f"fn spawn_{name}(mut commands: Commands) {{",
        "    commands.spawn((",
        f'        ParticleEffect::named("{name}"),',
        "        // 0 to 1; what it means is the effect's choice (its description says).",
        "        EffectInputs::intensity(1.0),",
    ]
    if p["controls"]:
        lines.append("        // Its controls at their defaults: keep the ones you change.")
        lines.append("        EffectControls::new()")
        for i, c in enumerate(p["controls"]):
            end = "," if i == len(p["controls"]) - 1 else ""
            if c["kind"] == "slider":
                call = f'.slider("{c["name"]}", {rust(c["default"])})'
            else:
                rgb = ", ".join(rust(v) for v in c["default"])
                call = f'.color("{c["name"]}", Vec3::new({rgb}))'
            lines.append(f"            {call}{end}")
    if one_shot:
        lines.append("        // It finishes by itself; this then removes the entity.")
        lines.append("        DespawnWhenFinished,")
    lines += ["        Transform::default(),", "    ));", "}"]
    return "\n".join(lines)


LOAD = """use bevy_simple_effects::{EffectFilesPlugin, effects};

// Once, before DefaultPlugins: the shipped presets, each registered under its name.
app.add_plugins(EffectFilesPlugin::new(effects::DIR));"""


def plays(p):
    if p["duration"] is not None:
        return (
            f'One shot: it emits for {num(p["duration"])} s and is finished once its last '
            "particle is gone."
        )
    if p["prewarm"]:
        return f'Loops, and starts full: as if it had already played {num(p["prewarm"])} s.'
    return "Loops."


def cost(p):
    c = p["cost"]
    moving = {
        "still": "standing still",
        "line": "moving back and forth along a line",
    }[c["motion"]]
    return f"""  <dl class="cost">
    <div><dt>Live particles</dt><dd>{c["particles"]} <span>of {c["capacity"]} at most</span></dd></div>
    <div><dt>Draws</dt><dd>{c["draws"]}</dd></div>
    <div><dt>Lights</dt><dd>{c["lights"]}</dd></div>
  </dl>
  <p class="conditions">Measured in the editor {num(c["at"])} s after the effect's start, at
  intensity {num(c["intensity"])} and level of detail {num(c["lod"])}, with every control at its default: one effect,
  {moving}, in a view of {c["viewport"][0]} × {c["viewport"][1]}. The numbers change over an effect's life, with its
  intensity and its controls; <a href="../guide/performance.html">Performance</a> in the guide
  says how to measure your own scene.</p>"""


PRESET = """<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{name} · simple-effects</title>
  <meta name="description" content="{meta}">
  <link rel="stylesheet" href="../style.css">
</head>
<body>
<main class="preset">
  <nav class="pager">
    <a href="../index.html#{name}">All presets</a>
{pager}
  </nav>
  <header>
    <h1><code>{name}</code></h1>
    <p>{plays}</p>
  </header>
  <figure class="shot">
        {picture}
  </figure>
  <p class="description">{description}</p>

  <h2>Controls</h2>
{controls}

  <h2>Spawn it</h2>
<pre tabindex="0" role="region" aria-label="Rust that spawns {name}"><code>{snippet}</code></pre>
  <p>Some presets are built into the plugin; all of them are files of the shipped directory,
  which an app loads once (<a href="../guide/presets.html">Using the presets</a> in the guide):</p>
<pre tabindex="0" role="region" aria-label="Rust that loads the shipped presets"><code>{load}</code></pre>
  <p class="api">In the API docs:
    <a href="../api/bevy_simple_effects/struct.ParticleEffect.html"><code>ParticleEffect</code></a>,
    <a href="../api/bevy_simple_effects/struct.EffectInputs.html"><code>EffectInputs</code></a>,
    <a href="../api/bevy_simple_effects/struct.EffectControls.html"><code>EffectControls</code></a>,
    <a href="../api/bevy_simple_effects/spawns/struct.DespawnWhenFinished.html"><code>DespawnWhenFinished</code></a>,
    <a href="../api/bevy_simple_effects/files/struct.EffectFilesPlugin.html"><code>EffectFilesPlugin</code></a>.</p>

  <h2>Cost</h2>
{cost}

  <nav class="pager">
    <a href="../index.html#{name}">All presets</a>
{pager}
  </nav>
</main>
</body>
</html>
"""


def preset_page(presets, i):
    p = presets[i]
    pager = []
    if i > 0:
        before = presets[i - 1]["name"]
        pager.append(f'    <a rel="prev" href="{before}.html">← <code>{before}</code></a>')
    if i + 1 < len(presets):
        after = presets[i + 1]["name"]
        pager.append(f'    <a rel="next" href="{after}.html"><code>{after}</code> →</a>')
    return PRESET.format(
        name=p["name"],
        meta=html.escape(summary(p["description"]), quote=True),
        pager="\n".join(pager),
        plays=plays(p),
        picture=picture(p, "../"),
        description=esc(p["description"]),
        controls=controls_table(p),
        snippet=esc(snippet(p)),
        load=esc(LOAD),
        cost=cost(p),
    )


STYLE = """/* The site's stylesheet (scripts/gallery-page.py writes it; spec SFX-252). */
:root {
  color-scheme: light dark;
  --bg: #f6f6f4; --fg: #1d1d1f; --muted: #5d5d63; --card: #ffffff; --line: #e2e2e0;
  --accent: #b4561b; --code: #efefec;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #111113; --fg: #ececee; --muted: #a0a0a8; --card: #1b1b1f; --line: #2c2c31;
    --accent: #f08c4a; --code: #232328;
  }
}
* { box-sizing: border-box; }
body {
  margin: 0; background: var(--bg); color: var(--fg);
  font: 16px/1.55 system-ui, -apple-system, "Segoe UI", sans-serif;
}
main { max-width: 1200px; margin: 0 auto; padding: 32px 16px 64px; }
main.preset { max-width: 1000px; }
a { color: var(--accent); }
header h1 { font-size: 2.2rem; margin: 0 0 4px; letter-spacing: -0.02em; overflow-wrap: anywhere; }
header p { color: var(--muted); margin: 0 0 16px; max-width: 70ch; }
nav { display: flex; flex-wrap: wrap; gap: 6px 20px; margin: 12px 0; }
nav a { font-weight: 600; text-decoration: none; }
nav a:hover { text-decoration: underline; }
nav a[rel="next"] { margin-left: auto; }
h2 { margin: 40px 0 12px; font-size: 1.3rem; }
pre {
  background: var(--code); border: 1px solid var(--line); border-radius: 8px;
  padding: 12px 14px; overflow-x: auto; font-size: 0.9rem;
}
code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; }
.lead { color: var(--muted); margin: 0 0 16px; max-width: 70ch; }
.hero {
  display: grid; gap: 20px;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr));
}
.grid {
  display: grid; gap: 20px;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 340px), 1fr));
}
.card, .clip, .shot {
  margin: 0; background: var(--card); border: 1px solid var(--line); border-radius: 10px;
  overflow: hidden;
}
/* A card's one link, its name, reaches over the whole card. */
.card { position: relative; }
.card h3 a::after { content: ""; position: absolute; inset: 0; }
.card:focus-within { outline: 2px solid var(--accent); outline-offset: 2px; }
.card img, .clip video, .shot img, .shot video {
  display: block; width: 100%; height: auto; background: #000;
}
figcaption { padding: 12px 14px 14px; }
figcaption h3 { margin: 0 0 6px; font-size: 1rem; }
figcaption h3 a { text-decoration: none; }
figcaption h3 a:hover { text-decoration: underline; }
figcaption p { margin: 0; color: var(--muted); font-size: 0.88rem; }
/* A clip plays by itself; a reader who asked for less motion gets the still with controls. */
.clip video.rest, .shot video.rest { display: none; }
@media (prefers-reduced-motion: reduce) {
  .clip video.motion, .shot video.motion { display: none; }
  .clip video.rest, .shot video.rest { display: block; }
}
.description { max-width: 80ch; }
.scroll { overflow-x: auto; }
table { border-collapse: collapse; width: 100%; font-size: 0.92rem; }
th, td { text-align: left; vertical-align: top; padding: 8px 10px; border-bottom: 1px solid var(--line); }
th { color: var(--muted); font-weight: 600; white-space: nowrap; }
td:nth-child(3), td:nth-child(4) { white-space: nowrap; }
td:last-child { min-width: 22ch; }
.cost { display: flex; flex-wrap: wrap; gap: 12px; margin: 0 0 12px; }
.cost div {
  background: var(--card); border: 1px solid var(--line); border-radius: 10px;
  padding: 10px 16px; min-width: 150px;
}
.cost dt { color: var(--muted); font-size: 0.85rem; }
.cost dd { margin: 0; font-size: 1.5rem; font-weight: 600; }
.cost dd span { color: var(--muted); font-size: 0.85rem; font-weight: 400; }
.conditions, .api { color: var(--muted); font-size: 0.9rem; max-width: 80ch; }
footer { margin-top: 48px; color: var(--muted); font-size: 0.85rem; }
"""


def pages():
    """Every file the generator writes, by its path under site/."""
    if not DATA.exists():
        raise SystemExit("site/presets.json is missing: just gallery")
    presets = json.loads(DATA.read_text(encoding="utf-8"))["presets"]
    names = [p["name"] for p in presets]
    if names != preset_names():
        raise SystemExit(
            "site/presets.json does not hold exactly the presets of "
            "crates/bevy_simple_effects/assets/effects: just gallery"
        )
    for p in presets:
        # A page says "one effect".
        if p["cost"]["copies"] != 1:
            raise SystemExit(f"{p['name']}: its cost was measured with {p['cost']['copies']} copies")
    out = {"index.html": index(presets), "style.css": STYLE}
    for i, p in enumerate(presets):
        out[f"effects/{p['name']}.html"] = preset_page(presets, i)
    return out


def main():
    args = sys.argv[1:]
    if args[:1] == ["data"] and len(args) == 3:
        write_data(pathlib.Path(args[1]), pathlib.Path(args[2]))
        return
    if args not in ([], ["--check"]):
        raise SystemExit(__doc__)
    out = pages()
    have = {f"effects/{f.name}" for f in (SITE / "effects").glob("*.html")}
    stale = sorted(have - set(out))
    if args:
        differ = [
            path
            for path, text in out.items()
            if not (SITE / path).is_file()
            or (SITE / path).read_text(encoding="utf-8") != text
        ]
        for path in differ:
            print(f"site/{path}: not what scripts/gallery-page.py writes")
        for path in stale:
            print(f"site/{path}: a page of no preset")
        if differ or stale:
            raise SystemExit("the site's pages are out of date: just pages")
        print(f"site: {len(out)} files as generated")
        return
    (SITE / "effects").mkdir(parents=True, exist_ok=True)
    for path, text in out.items():
        (SITE / path).write_text(text, encoding="utf-8", newline="\n")
    for path in stale:
        (SITE / path).unlink()
    print(f"site: index.html, style.css and {len(out) - 2} preset pages")


if __name__ == "__main__":
    main()
