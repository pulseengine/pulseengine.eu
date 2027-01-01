#!/usr/bin/env python3
# rivet: verifies REQ-VIEW-STYLED
# rivet: verifies REQ-LAYERS-KNOWN-PROBLEMS
"""Fail if the layers page is unstyled, says more than its data, or shows old data.

Styled: templates/layers.html, its components and static/layers.js write the
page; a class name that exists there and not in `sass/_layers.scss` renders
unstyled while everything still builds. Porting the first version of the page
renamed classes in bulk, and several went wrong that way.
  1. every class the page emits is defined in the stylesheet;
  2. no class name is assigned where a CSS value belongs.

True: the page is built twice with zola from the committed snapshot, changed so
that every state a layer can have is in it, and read back.
  3. each layer's row and each realm's block says the state in the data, with
     the date of the status document; only `none_listed` may read as clear;
  4. every known problem is there, its title as plain text, and a link only
     where the address starts with https://;
     and the newest layer's tools are marked as the data says, here and in the
     badges on /adopt/;
  5. data more than seven days old shows no layer at all, only the notice;
  6. layers.js never parses a string as HTML, and labels origins as the
     template does.

On every run seven planted faults must be caught: a dropped problem, a layer
newer than its status shown as clear, one withdrawn without a reason or with
a changed part shown as clear, a badge silent about a problem, HTML let through in a title, and old
figures left on the page.

Needs zola: $ZOLA (CI's pinned one), else the one on PATH. Without it the check
fails; it does not skip.

Exit: 0 consistent · 1 a mismatch · 2 could not run the check.
"""

from __future__ import annotations

import copy
import datetime
import html.parser
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
JS = ROOT / "static" / "layers.js"
SCSS = ROOT / "sass" / "_layers.scss"
TEMPLATE = ROOT / "templates" / "layers.html"
COMPONENTS = sorted((ROOT / "templates" / "components").glob("layer*.html"))
DATA = ROOT / "static" / "layers.json"

PREFIX = "lv__"
# el('div', 'lv__card is-x')  ·  classList.add('in')  ·  class="lv__txt"
EL_CALL = re.compile(r"el\(\s*'([a-z][a-z0-9_]*)'\s*,\s*'([^']+)'")
EL_TAG = re.compile(r"el\(\s*'([a-zA-Z][a-zA-Z0-9_-]*)'\s*,")
CLASS_ATTR = re.compile(r'class="([^"]+)"')
CLASS_LIST = re.compile(r"classList\.(?:add|toggle|remove)\('([^']+)'\)")
# a modifier built by concatenation: 'lv__pill is-' + (...)
CONCAT = re.compile(r"'(" + PREFIX + r"[a-z0-9-]+(?: is-)?)'\s*\+")
SCSS_CLASS = re.compile(r"\.(" + PREFIX + r"[a-z0-9-]+|is-[a-z0-9-]+)")
# style.display = 'lv__...' — a class name where a CSS keyword belongs
BAD_VALUE = re.compile(r"style\.([a-zA-Z]+)\s*=\s*'(" + PREFIX + r"[a-z0-9-]*)'")
TERA = re.compile(r"\{%.*?%\}|\{\{.*?\}\}|\{#.*?#\}", re.S)
PARSES_HTML = re.compile(r"innerHTML|outerHTML|insertAdjacentHTML|document\.write|DOMParser|setHTML|createContextualFragment")
HTML_TAGS = {"div", "span", "button", "b", "em", "i", "p", "a", "code", "table",
             "thead", "tbody", "tr", "td", "th", "details", "summary", "h1",
             "h2", "h3", "h4", "ul", "li", "strong"}


# ── the built page against its data ──────────────────────────────────────────

class Page(html.parser.HTMLParser):
    """The text of every element with an id, and every link and attribute in <main>."""

    VOID = {"br", "img", "input", "link", "meta", "hr", "source", "wbr"}
    # Zola's minifier leaves out the end tags HTML lets it leave out. A start
    # tag then ends the open element named here, up to the container around it.
    ENDS = {"li": {"li"}, "tr": {"tr"}, "td": {"td", "th"}, "th": {"td", "th"},
            "dt": {"dt", "dd"}, "dd": {"dt", "dd"}, "tbody": {"thead", "tbody"}}
    AROUND = {"ul", "ol", "table", "dl", "section", "article", "main", "details", "div"}
    BLOCKS = {"p", "ul", "ol", "dl", "div", "table", "pre", "details", "section", "article",
              "h1", "h2", "h3", "h4", "footer", "aside"}

    def __init__(self, text: str) -> None:
        super().__init__(convert_charrefs=True)
        self.stack: list = []
        self.by_id: dict[str, list] = {}
        self.strong: dict[str, list] = {}
        self.hrefs: list = []
        self.odd: list = []
        self.main: list = []
        self.feed(text)

    def _open(self):
        return [i for _, i in self.stack if i]

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        inside = any(t == "main" for t, _ in self.stack)
        if inside:
            if tag in ("img", "script", "iframe", "svg") or any(k.startswith("on") for k in a):
                self.odd.append(f"<{tag}> {a}")
            if "href" in a:
                self.hrefs.append(a["href"])
        if tag in self.VOID:
            return
        self._end_implied(tag)
        self.stack.append((tag, a.get("id")))
        if a.get("id"):
            self.by_id[a["id"]] = []

    def _end_implied(self, tag):
        ends = self.ENDS.get(tag, set())
        for at in range(len(self.stack) - 1, -1, -1):
            if self.stack[at][0] in ends:
                del self.stack[at:]
                return
            if self.stack[at][0] in self.AROUND:
                break
        if tag in self.BLOCKS and self.stack and self.stack[-1][0] == "p":
            self.stack.pop()

    def handle_endtag(self, tag):
        while any(t == tag for t, _ in self.stack):
            if self.stack.pop()[0] == tag:
                break

    def handle_data(self, data):
        if any(t == "main" for t, _ in self.stack):
            self.main.append(data)
        for i in self._open():
            self.by_id[i].append(data)
            if self.stack[-1][0] == "strong":
                self.strong.setdefault(i, []).append(data)

    def text(self, i: str) -> str:
        return " ".join("".join(self.by_id.get(i, [])).split())


def day(stamp: str) -> str:
    d = datetime.date.fromisoformat(stamp[:10])
    return f"{d.day} {d:%B %Y}"


def phrase(layer: dict) -> tuple[str, str]:
    """What the page must say about a layer, and a date or sentence it must give."""
    s = layer["status"]
    if s["withdrawn"]:
        return "Withdrawn", s["yanked"] or "No reason given."
    if s["state"] == "problems":
        return (f"{s['count']} known problem{'' if s['count'] == 1 else 's'}, worst: {s['worst']}",
                day(s["issued"]))
    if s["state"] in ("part_changed", "part_missing"):
        part = next(i for i in layer["includes"] if i["why"] == s["state"][5:])
        return ("A part has changed" if part["why"] == "changed" else "A part is missing",
                f"{part['realm']} {part['layer']}")
    if s["state"] == "none_listed":
        if layer["includes"] and not s["parts_clear"]:
            return "None listed here, but see its parts", day(s["issued"])
        return "None listed", f"Status of {day(s['issued'])}."
    if s["state"] == "no_list":
        return "No list", day(s["issued"])
    if s["state"] == "not_covered":
        if s["issued"] == layer["created"]:
            return "Not checked since it was issued", day(s["issued"])
        return "Not covered yet", day(s["issued"])
    return "No status document", "Nothing is known either way."


def faults_in(page: Page, realms: dict) -> list:
    """Where the page and the data differ."""
    bad = []
    for name, realm in realms.items():
        for tag, layer in realm["layers"].items():
            said, why = phrase(layer)
            where = [f"{name}/{tag}"] + ([f"take-{name}"] if tag == realm["order"][0] else [])
            for i in where:
                text = page.text(i)
                if said not in text or why not in text:
                    bad.append(f"{i}: must say {said!r} and {why!r}, says {text[:160]!r}")
                if said != "None listed" and "None listed Status" in text:
                    bad.append(f"{i}: reads as clear, but its state is {layer['status']['state']}")
        s = realm["layers"][realm["order"][0]]["status"]
        marks = [f"{t['count']} known problem{'' if t['count'] == 1 else 's'}" for t in s["tools"].values()]
        text = page.text(f"contents-{name}")
        if sorted(re.findall(r"\d+ known problems?", text)) != sorted(marks):
            bad.append(f"contents-{name}: the tools' marks must be {marks}")
        if s["unmatched"] and f"{s['unmatched']} listed problem" not in text:
            bad.append(f"contents-{name}: must say that {s['unmatched']} could not be matched")
        for line, doc in realm["status"].items():
            for n, p in enumerate(doc["problems"]):
                i = f"{name}/{line}/{n}"
                title = "".join(page.strong.get(i, []))
                if not p.get("ranges") and "does not say which layers" not in page.text(i):
                    bad.append(f"{i}: must say that the document names no layer")
                if not p.get("severity") and "severity not given" not in page.text(i):
                    bad.append(f"{i}: must say that no severity is given")
                if title != p["title"]:
                    bad.append(f"{i}: must carry the title {p['title']!r}, has {title!r}")
    bad += [f"markup from the data: {o}" for o in page.odd]
    bad += [f"a link that is not https, / or #: {h}" for h in page.hrefs
            if not re.match(r"https://|/|#", h)]
    return bad


BADGE = re.compile(r'<a href="?[^">]*/pulseengine/([a-z]+)(?:#readme)?"? [^>]*>[a-z]+</a>'
                   r'(?:(?!</?(?:tr|li|a)\b).)*?<span class="tstat[^>]*>([^<]*)</span>([^<]*(?:<a [^>]*>[^<]*</a>)?)', re.S)


def badges(html: str) -> list:
    """/adopt/'s tool badges: (tool, badge, what follows it)."""
    return BADGE.findall(html)


def badges_wrong(page: Page, realms: dict) -> list:
    """A badge names the newest layer, so it must name that layer's problem too."""
    realm = realms["pulseengine"]
    status = realm["layers"][realm["order"][0]]["status"]
    bad = [] if len(page.badges) >= 15 else [f"/adopt/: only {len(page.badges)} badges found"]
    for tool, badge, after in page.badges:
        t = status["tools"].get({"sigil": "wsc", "varve": "varve-core"}.get(tool, tool))
        said = re.sub(r"<[^>]+>", "", after).strip()
        want = (f"{t['count']} known problem" + ("s, worst: " if t["count"] > 1 else ", ") + t["worst"]) if t else ""
        if said != want or (t and "/layers/#problem/pulseengine/" not in after):
            bad.append(f"/adopt/: {tool} ({badge}) must be followed by {want!r}, is by {said!r}")
    return bad


def figures_in(page: Page, realms: dict) -> list:
    """Layer names and states on a page that must not show any."""
    text = " ".join(page.main)
    bad = [f"shows {tag}" for r in realms.values() for tag in r["order"] if tag in text]
    if "No current data." not in text:
        bad.append("does not say that it has no current data")
    return bad


TITLE = '<img src=x onerror="alert(1)"> & <b>bold</b>'


def every_state(data: dict) -> dict:
    """The snapshot, with each state on the newest layers of the first realm."""
    d = copy.deepcopy(data)
    realm = d["realms"]["pulseengine"]
    new, clear, gone, bare, unwritten, why_not = (realm["layers"][realm["order"][i]] for i in (0, 2, 3, 4, 5, 6))
    empty = {"count": 0, "worst": None, "problems": [], "withdrawn": False, "yanked": None, "tools": {}, "unmatched": 0}
    new["status"].update(empty, state="not_covered", covered=False, issued="2026-01-02T00:00:00Z")
    new["status"]["tools"] = {"rivet": {"count": 2, "worst": "high", "rank": 2, "first": 0},
                              "sieve": {"count": 1, "worst": "low", "rank": 4, "first": 1}}
    clear["status"].update(empty, state="none_listed", covered=True)
    gone["status"].update(empty, state="none_listed", covered=True, withdrawn=True,
                          yanked="wrong <i>code</i>; use a later layer")
    why_not["status"].update(empty, state="none_listed", covered=True, withdrawn=True)
    bare["status"].update(empty, state="no_document", covered=False, issued=None)
    unwritten["status"].update(empty, state="no_list", covered=True)
    made = d["realms"]["covalent"]
    changed, missing = (made["layers"][made["order"][i]] for i in (0, 1))
    for layer, why in ((changed, "changed"), (missing, "missing")):
        layer["status"].update(empty, state=f"part_{why}", covered=True, parts_clear=False)
        layer["includes"][0].update(resolved=False, why=why)
    named = next(iter(realm["status"].values()))["problems"]
    named[1].update(affected=[], ranges=[], next=None, severity="", rank=0)
    p = named[0]
    p.update(title=TITLE, workaround=None, mitigation=None,
             links=["javascript:alert(1)", "http://plain.example/x", "https://example.org/GHSA-1"])
    return d


def build(zola: str, data: dict, age_days: float) -> Page:
    """/layers/ as zola builds it from `data`, read `age_days` ago."""
    data = dict(data)
    read = datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(days=age_days)
    data["generated_utc"] = read.strftime("%Y-%m-%dT%H:%M:%SZ")
    with tempfile.TemporaryDirectory(prefix="layers-view-") as tmp:
        site = pathlib.Path(tmp) / "site"
        (site / "static").mkdir(parents=True)
        for f in ROOT.iterdir():
            if f.name in ("content", "templates", "sass", "data", "docs", "static"):
                # copied, not linked: load_data refuses a file outside the site
                shutil.copytree(f, site / f.name, dirs_exist_ok=True,
                                ignore=shutil.ignore_patterns("layers.json"))
            elif f.suffix == ".toml" or f.suffix == ".yaml":
                shutil.copy(f, site / f.name)
        (site / "static" / "layers.json").write_text(json.dumps(data))
        out = pathlib.Path(tmp) / "out"
        r = subprocess.run([zola, "--root", str(site), "build", "-o", str(out)],
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        page = out / "layers" / "index.html"
        if r.returncode or not page.is_file():
            raise RuntimeError("zola build failed:\n" + r.stdout.decode(errors="replace")[-2000:])
        text = page.read_text(encoding="utf-8")
        adopt = (out / "adopt" / "index.html").read_text(encoding="utf-8")
    parsed = Page(text)
    parsed.badges = badges(adopt)
    parsed.source = text
    return parsed


def check_rendered(data: dict) -> list:
    zola = os.environ.get("ZOLA") or shutil.which("zola")
    if not zola:
        raise RuntimeError("no zola: set ZOLA or put it on PATH")
    data = every_state(data)
    realms = data["realms"]
    page = build(zola, data, 0)
    old = build(zola, data, 7.5)
    bad = faults_in(page, realms) + badges_wrong(page, realms) + [f"data of 7.5 days ago: {b}" for b in figures_in(old, realms)[:5]]

    # The page is right; now each planted fault must be seen.
    dropped = copy.deepcopy(realms)
    docs = dropped["pulseengine"]["status"]
    docs[next(iter(docs))]["problems"].append({"title": "a problem the page does not have", "severity": "high", "ranges": [["", ""]]})
    newer = copy.deepcopy(realms)
    layer = newer["pulseengine"]["layers"][newer["pulseengine"]["order"][2]]
    layer["status"].update(state="not_covered", covered=False)
    silent = copy.deepcopy(realms)
    silent["pulseengine"]["layers"][silent["pulseengine"]["order"][2]]["status"].update(withdrawn=True)
    swapped = copy.deepcopy(realms)
    layer = swapped["covalent"]["layers"][swapped["covalent"]["order"][2]]
    layer["status"].update(state="part_changed")
    layer["includes"][0].update(why="changed")
    loud = copy.deepcopy(realms)
    new = loud["pulseengine"]["layers"][loud["pulseengine"]["order"][0]]["status"]
    new["tools"]["meld"] = {"count": 1, "worst": "high"}
    # the minifier writes an escaped title with as few entities as HTML allows
    raw, planted = re.subn(r"&lt;img src=x onerror=(?:&quot;|\")alert\(1\)(?:&quot;|\")(?:&gt;|>)",
                           '<img src=x onerror="alert(1)">', page.source)
    controls = {
        "a known problem missing from the page": faults_in(page, dropped),
        "a layer newer than its status shown as clear": faults_in(page, newer),
        "a layer withdrawn without a reason shown as clear": faults_in(page, silent),
        "a layer with a changed part shown as clear": faults_in(page, swapped),
        "a badge on /adopt/ silent about a problem": badges_wrong(page, loud),
        "HTML in a title": faults_in(Page(raw), realms) if planted else [],
        "old figures left on the page": figures_in(page, realms),
    }
    for what, found in controls.items():
        if bad:
            break
        if not found:
            bad.append(f"planted fault not caught: {what}")
        else:
            print(f"  control red: {what}: {found[0][:170]}")
    if not bad:
        n = sum(len(r["layers"]) for r in realms.values())
        k = sum(len(d["problems"]) for r in realms.values() for d in r["status"].values())
        print(f"/layers/ says what the data says: {n} layers, {k} known problems; "
              f"nothing shown after 7.5 days")
    return bad


def main() -> int:
    for f in (JS, SCSS, TEMPLATE, DATA):
        if not f.is_file():
            print(f"error: expected {f.relative_to(ROOT)}", file=sys.stderr)
            return 2

    js = JS.read_text(encoding="utf-8")
    scss = SCSS.read_text(encoding="utf-8")
    # Tera's own tags are cut out first: their quotes would end a class="..." early.
    template = "\n".join(TERA.sub(lambda m: " " + " ".join(re.findall(r"is-[a-z]+", m.group(0))) + " ",
                                  f.read_text(encoding="utf-8"))
                         for f in [TEMPLATE] + COMPONENTS)

    defined = set(SCSS_CLASS.findall(scss))
    if not defined:
        print("error: no lv__ classes found in the stylesheet — the check "
              "examined nothing", file=sys.stderr)
        return 2

    emitted: dict[str, str] = {}      # class -> where it came from
    bad_tags = [t for t in EL_TAG.findall(js) if t not in HTML_TAGS]
    for tag, classes in EL_CALL.findall(js):
        for c in classes.split():
            emitted.setdefault(c, f"el('{tag}', '{classes}')")
    for m in CLASS_ATTR.findall(js):
        for c in m.split():
            emitted.setdefault(c, 'class="..." in layers.js')
    # The template also uses the site's own classes (container, page-section);
    # those are not the view's to namespace, so they are checked for existence
    # only if they carry the prefix.
    template_classes = {c for m in CLASS_ATTR.findall(template) for c in m.split()}
    for c in CLASS_LIST.findall(js):
        emitted.setdefault(c, "classList")
    # concatenated modifiers contribute their stem only
    for stem in CONCAT.findall(js):
        emitted.setdefault(stem.split()[0], "concatenated modifier")

    # A token ending in `-` is a concatenation prefix ('lv__mk is-' + kind),
    # not a class in its own right; the modifier it builds is dynamic.
    for c in template_classes:
        if c.startswith(PREFIX) or c.startswith("is-"):
            emitted.setdefault(c, 'class="..." in layers.html or a layer* component')
    checked = {c: w for c, w in emitted.items() if not c.endswith("-")}
    unprefixed = {c: w for c, w in checked.items()
                  if not (c.startswith(PREFIX) or c.startswith("is-"))}
    missing = {c: w for c, w in checked.items()
               if c not in defined and c not in unprefixed}
    bad_values = BAD_VALUE.findall(js)

    print(f"{len(checked)} classes emitted by the layers page, "
          f"{len(defined)} defined in _layers.scss, {len(missing)} unstyled")

    if not checked:
        print("error: the script emitted no lv__ classes — the check examined "
              "nothing", file=sys.stderr)
        return 2

    ok = True
    if missing:
        ok = False
        print("\nClasses the page emits that the stylesheet does not define:",
              file=sys.stderr)
        for c, where in sorted(missing.items()):
            print(f"  .{c}\n      from: {where}", file=sys.stderr)
    if unprefixed:
        ok = False
        print("\nThe view owns the `lv__` namespace. These classes carry no "
              "prefix, which is what a name left behind by a rename looks "
              "like:", file=sys.stderr)
        for c, where in sorted(unprefixed.items()):
            print(f"  .{c}\n      from: {where}", file=sys.stderr)
    if bad_values:
        ok = False
        print("\nA class name is being assigned where a CSS value belongs. The "
              "assignment is ignored and the element keeps its previous style:",
              file=sys.stderr)
        for prop, val in bad_values:
            print(f"  style.{prop} = '{val}'", file=sys.stderr)
    if bad_tags:
        ok = False
        print(f"\nel() called with something that is not an HTML tag: "
              f"{sorted(set(bad_tags))}", file=sys.stderr)

    for m in sorted(set(PARSES_HTML.findall(js))):
        ok = False
        print(f"\nlayers.js uses {m}: text from the registry must be set as text", file=sys.stderr)
    tool = (ROOT / "templates" / "components" / "layer_tool.html").read_text(encoding="utf-8")
    in_js = dict(re.findall(r"'([a-z-]+)': '([^']+)',", js[js.index("const ORIGIN"):]))
    in_template = dict(re.findall(r't\.proof == "([a-z-]+)" %\}([^{]+)\{', tool))
    if not in_js or in_js != in_template:
        ok = False
        print(f"\nOrigin labels differ: layers.js {in_js}, layer_tool.html {in_template}", file=sys.stderr)

    # the committed snapshot must be loadable, since the template reads it at build
    if DATA.is_file():
        try:
            d = json.loads(DATA.read_text())
            realms = d.get("realms", {})
            total = sum(len(r.get("order", [])) for r in realms.values())
            for name, r in realms.items():
                for tag in r.get("order", []):
                    if tag not in r.get("layers", {}):
                        print(f"\nlayers.json: {name} lists {tag} in `order` but "
                              f"has no such layer", file=sys.stderr)
                        ok = False
            print(f"layers.json: {len(realms)} realms, {total} layers, "
                  f"fetched {d.get('generated_utc', '?')}")
        except (json.JSONDecodeError, AttributeError) as e:
            print(f"\nlayers.json does not parse: {e}", file=sys.stderr)
            return 1

    try:
        wrong = check_rendered(d)
    except RuntimeError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2
    for w in wrong[:20]:
        print(f"  {w}", file=sys.stderr)
    return 0 if ok and not wrong else 1


if __name__ == "__main__":
    raise SystemExit(main())
