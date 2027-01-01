#!/usr/bin/env python3
"""Fetch every published varve layer's signed metadata from ghcr.io into static/layers.json.

This is the answer to pulseengine.eu#205's third question. A varve layer is an OCI
artifact whose signed metadata sits in its own blobs, each tagged by an
`eu.pulseengine.varve.role` annotation (`envelope`, `payload`, `line-status`). GHCR
issues an anonymous pull token for a public package, so none of this needs varve
itself, a varve.toml, or a pinned layer — which is what made a deploy-time fetch
look blocked.

Output shape: {generated_utc, realms:{<realm>:{registry, order:[tag], layers:{tag:{...}}}}}
A composition layer carries no payloads of its own; its `includes` are resolved
against the other realms here, so the page can show an EFFECTIVE support horizon
(the minimum over the closure) rather than repeating the composition's own claim.
See varve#226.

Known problems: what is learned about a layer after it is published is in the
line's status document, tagged `line-status-YYYY.MM`; a layer may also carry a
baseline copy in its own blobs. As varve does, the document with the highest
counter is used. One without the field `known-problems` holds no list at all
(a deposit makes such a document when nobody wrote one), which is not an empty
list: the list then comes from the newest document that has one, so a problem
already published does not vanish. The withdrawn layers (`yanked`) likewise come
from the newest document that has the field, and a layer is withdrawn when it is
named there, with or without a reason. varve leaves an empty field out when it
writes a document, so a withdrawal taken back by emptying the map still shows.
Each layer gets a `status` with one state:
`problems` (the document names the layer), `none_listed` (it does not, and it
was issued after the layer), `not_covered` (it does not, but it is not newer
than the layer, so it says nothing about it), `no_list` (no document of the
line has a list) and `no_document`. A composition names its parts by digest. If
the layer under that name has another digest, or is not in the registry, the
composition is `part_changed` or `part_missing`, unless it has listed problems
of its own. A document
issued in the same step as the layer counts as not covering it: covalent
2026.12.13's own copy listed two problems fewer than the one issued a day later.

What is empty, unknown or left out never reads as fine. A problem that names no
layer of its line, or something that is no layer, counts for every layer of the
line. A severity varve does not know comes before critical, as in varve. The
support end comes from the newest document that states one, and a composition
ends with the first of its parts.

Checked here: every manifest and every blob hashes to the digest that names it.
NOT checked here: the DSSE signatures. `varve status` checks them.

Exit: 0 wrote the file · 1 a realm answered but held no usable layer · 2 cannot reach ghcr.

The tag list is paginated: ghcr answers 100 tags per page and points at the
next page with a `Link: <...>; rel="next"` header. Reading one page silently
stopped the realm at its 100th tag (2026.11.39 of pulseengine, while
2026.11.40 onwards existed), so every page is followed.

deploy.yml runs the Rust port, tools/fetch-layers. This script stays as its
equivalence oracle (tools/fetch-layers/tests/equivalence.rs); it is removed in
a separate change after a month of green equivalence runs on main.

Environment, for the equivalence tests of the Rust port:
PULSEENGINE_LAYERS_REGISTRY (default https://ghcr.io), PULSEENGINE_LAYERS_ROOT
(default the repository root; the output is <root>/static/layers.json) and
PULSEENGINE_LAYERS_NOW (default the current UTC time, as generated_utc).
"""

from __future__ import annotations

import base64
import datetime
import hashlib
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.parse
import urllib.request

ROOT = pathlib.Path(os.environ.get("PULSEENGINE_LAYERS_ROOT")
                    or pathlib.Path(__file__).resolve().parent.parent)
REGISTRY = os.environ.get("PULSEENGINE_LAYERS_REGISTRY", "https://ghcr.io").rstrip("/")
OUT = ROOT / "static" / "layers.json"

REALMS = {
    "pulseengine": "layers",
    "pulseengine-wasm": "wasm-layers",
    "covalent": "covalent-layers",
}
MANIFEST_ACCEPT = "application/vnd.oci.image.manifest.v1+json"
LAYER_TAG = re.compile(r"^\d{4}\.\d{2}\.\d+$")   # YYYY.MM.P — skips realm-bootstrap
STATUS_TAG = re.compile(r"^line-status-(\d{4}\.\d{2})$")
INSTANT = re.compile(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$")
SEVERITIES = ["critical", "high", "medium", "low"]   # rank 1 to 4; 0 is any other word
HTTPS_LINK = re.compile(r"https://[A-Za-z0-9._~:/?#@!$&*+=%-]+")
TIMEOUT = 20
MAX_PAGES = 100   # 10,000 tags; past that the registry is answering in a loop
NEXT_LINK = re.compile(r'<([^>]+)>\s*;\s*rel="?next"?')


def _token(repo: str) -> str:
    url = (f"{REGISTRY}/token?scope=repository:pulseengine/{repo}:pull"
           f"&service=ghcr.io")
    with urllib.request.urlopen(url, timeout=TIMEOUT) as r:
        return json.load(r)["token"]


def _blob(repo: str, digest: str):
    """A blob's JSON, after its bytes hashed to the digest that names it."""
    req = urllib.request.Request(
        f"{REGISTRY}/v2/pulseengine/{repo}/blobs/{digest}",
        headers={"Authorization": f"Bearer {_token(repo)}"})
    with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
        raw = r.read()
    computed = "sha256:" + hashlib.sha256(raw).hexdigest()
    if computed != digest:
        raise KeyError(f"{repo}: blob {digest} hashes to {computed}")
    return json.loads(raw)


def _tags(repo: str) -> list:
    """Every tag of the repository, following the registry's pagination."""
    url = f"{REGISTRY}/v2/pulseengine/{repo}/tags/list"
    tags: list = []
    for _ in range(MAX_PAGES):
        req = urllib.request.Request(url, headers={"Authorization": f"Bearer {_token(repo)}"})
        with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
            tags.extend(json.load(r)["tags"])
            link = r.headers.get("Link")
        m = NEXT_LINK.search(link or "")
        if not m:
            return tags
        url = urllib.parse.urljoin(url, m.group(1))
    raise KeyError(f"{repo}: tag list still paginating after {MAX_PAGES} pages")


def _manifest(repo: str, tag: str) -> tuple[dict, str]:
    """The manifest and its OCI digest: sha256 over the exact bytes served.

    The digest is what `varve` pins and what a reader compares, so it is
    computed here rather than trusted from a header. Where the registry also
    sends Docker-Content-Digest the two must agree, or the fetch stops.
    """
    req = urllib.request.Request(
        f"{REGISTRY}/v2/pulseengine/{repo}/manifests/{tag}",
        headers={"Authorization": f"Bearer {_token(repo)}", "Accept": MANIFEST_ACCEPT})
    with urllib.request.urlopen(req, timeout=TIMEOUT) as r:
        raw = r.read()
        sent = r.headers.get("Docker-Content-Digest")
    digest = "sha256:" + hashlib.sha256(raw).hexdigest()
    if sent and sent != digest:
        raise KeyError(f"{repo}:{tag} digest header {sent} != computed {digest}")
    return json.loads(raw), digest


def _signed(repo: str, digest: str) -> bytes:
    """A DSSE envelope's payload is base64 of the JSON it signs."""
    return base64.b64decode(_blob(repo, digest)["payload"])


def _dsse(repo: str, digest: str) -> dict:
    return json.loads(_signed(repo, digest))


def _sort_key(tag: str) -> tuple[int, ...]:
    return tuple(int(p) for p in tag.split("."))


def _line_of(tag: str, layer: dict) -> str:
    return layer.get("line") or tag.rsplit(".", 1)[0]


def _has_list(doc: dict) -> bool:
    """An empty list says "none listed"; a missing one says nothing."""
    return isinstance(doc.get("known-problems"), list)


def _keep_newest(docs: dict, line: str, source: str, digest: str, doc: dict) -> None:
    """Keep `doc` unless the line has one with a higher counter: once among all
    its documents, and once among those with a list of problems, those that
    speak of withdrawn layers and those that state a support end. A missing
    field says nothing.

    varve refuses a document for another line; so does this. A document without
    a counter or an issue date cannot be ranked or dated and is not used either.
    """
    counter = doc.get("counter")
    if (doc.get("line") != line or type(counter) is not int
            or not isinstance(doc.get("issued-at"), str)):
        print(f"warning: {source}: not a usable status document for line {line}", file=sys.stderr)
        return
    slots = ["newest"]
    if _has_list(doc):
        slots.append("listed")
    if doc.get("yanked") is not None:
        if not isinstance(doc["yanked"], dict):
            raise KeyError(f"{source}: yanked is not a map")
        slots.append("yanks")
    if isinstance(doc.get("support-until"), str) and doc["support-until"]:
        slots.append("support")
    kept = docs.setdefault(line, {})
    for slot in slots:
        if slot not in kept or counter >= kept[slot]["counter"]:
            kept[slot] = {"counter": counter, "source": source, "digest": digest, "doc": doc}


def fetch_realm(realm: str, repo: str) -> dict:
    every = _tags(repo)
    tags = [t for t in every if LAYER_TAG.match(t)]
    tags.sort(key=_sort_key)
    layers = {}
    docs: dict = {}
    for tag in tags:
        manifest, digest = _manifest(repo, tag)
        roles = {l.get("annotations", {}).get("eu.pulseengine.varve.role"): l["digest"]
                 for l in manifest["layers"]}
        signed = _signed(repo, roles["envelope"])
        env = json.loads(signed)
        status = _dsse(repo, roles["line-status"]) if "line-status" in roles else {}
        ann = env["annotations"]

        tools, includes = {}, []
        for entry in env["manifests"]:
            a = entry["annotations"]
            if a.get("eu.pulseengine.varve.kind") == "layer":
                includes.append({"realm": a.get("eu.pulseengine.varve.include.realm"),
                                 "layer": a.get("eu.pulseengine.varve.include.layer"),
                                 "digest": entry["digest"]})
                continue
            name = a.get("eu.pulseengine.tool")
            if not name:
                continue
            t = tools.setdefault(name, {
                "name": name,
                "version": a.get("eu.pulseengine.tool.version"),
                "kind": a.get("eu.pulseengine.varve.kind") or "tool",
                "proof": a.get("eu.pulseengine.source.proof"),
                "asserts": a.get("eu.pulseengine.source.proof-asserts"),
                "repo": a.get("eu.pulseengine.source.repo"),
                "release": a.get("eu.pulseengine.source.release"),
                "platforms": []})
            if a.get("eu.pulseengine.platform"):
                t["platforms"].append(a["eu.pulseengine.platform"])

        layers[tag] = {
            "layer": ann.get("eu.pulseengine.varve.layer", tag),
            "digest": digest,
            # What a composition names: the signed layer manifest itself, not
            # the registry's wrapper around it, whose digest is the line above.
            "manifest_digest": "sha256:" + hashlib.sha256(signed).hexdigest(),
            "counter": int(ann.get("eu.pulseengine.varve.counter", 0)),
            "channel": ann.get("eu.pulseengine.varve.channel"),
            "line": ann.get("eu.pulseengine.varve.line"),
            "created": ann.get("org.opencontainers.image.created"),
            "issued": status.get("issued-at"),
            "support_until": status.get("support-until"),
            "payloads": len(env["manifests"]),
            "tools": tools,
            "includes": includes,
        }
        if "line-status" in roles:
            _keep_newest(docs, _line_of(tag, layers[tag]), f"layer {tag}",
                         roles["line-status"], status)

    # The line's own tag comes last, so it wins over a baseline copy with the
    # same counter.
    lines = {_line_of(t, l) for t, l in layers.items()}
    for tag in every:
        m = STATUS_TAG.match(tag)
        if not m or m.group(1) not in lines:
            continue
        manifest, _ = _manifest(repo, tag)
        digest = {l.get("annotations", {}).get("eu.pulseengine.varve.role"): l["digest"]
                  for l in manifest["layers"]}["line-status"]
        _keep_newest(docs, m.group(1), tag, digest, _dsse(repo, digest))
    return {"registry": f"oci://ghcr.io/pulseengine/{repo}",
            "order": tags[::-1], "layers": layers, "status": docs}


def add_diffs(realm: dict) -> None:
    """Diff each layer against its predecessor IN ITS OWN LINE.

    Lines run in parallel. `varve deposit` takes --layer, --counter and
    --issued-at as explicit inputs, so a line does not close when the next one
    opens: 2026.09.21 can be cut after 2026.10.5 and is a patch to the older
    line, not a step after the newer one.

    Diffing across the whole realm gets that wrong in a way that rewrites
    published history. Before a back-patch exists, 2026.10.0 reads
    `meld 0.58.3 -> 0.59.0` against 2026.09.20. Publish a 2026.09.21 carrying
    meld 0.58.4 and a realm-wide sort drops it between them, so 2026.10.0
    silently becomes `meld 0.58.4 -> 0.59.0` against a predecessor that did not
    exist when it was cut.

    Grouping by line also keeps the two orderings honest, because they disagree:
    by tag the back-patch sits below 2026.10.1, by issue date it is the newest
    layer in the realm. `prev` answers "what did this change", which is a
    question about its own line; chronology is `issued` and is the caller's to
    read.

    The platform level is not redundant either. Layer 2026.09.18 shipped ten
    fewer platform payloads than 2026.09.17 while its only version change was a
    patch bump, so a version-only history calls that layer routine.
    """
    by_line: dict[str, list[str]] = {}
    for tag, layer in realm["layers"].items():
        by_line.setdefault(layer.get("line") or tag.rsplit(".", 1)[0], []).append(tag)

    for line, tags in by_line.items():
        tags.sort(key=_sort_key)
        for i, tag in enumerate(tags):
            cur = realm["layers"][tag]
            diff = {"versions": [], "added": [], "removed": [], "platforms": []}
            cur["prev"] = tags[i - 1] if i else None
            cur["line_position"] = {"line": line, "index": i, "of": len(tags)}
            if i:
                prev = realm["layers"][tags[i - 1]]["tools"]
                now = cur["tools"]
                for name in sorted(now):
                    if name in prev:
                        if prev[name]["version"] != now[name]["version"]:
                            diff["versions"].append({"tool": name,
                                                     "from": prev[name]["version"],
                                                     "to": now[name]["version"]})
                        was, is_ = set(prev[name]["platforms"]), set(now[name]["platforms"])
                        if was != is_:
                            diff["platforms"].append({"tool": name,
                                                      "lost": sorted(was - is_),
                                                      "gained": sorted(is_ - was)})
                diff["added"] = [{"tool": n, "version": now[n]["version"]}
                                 for n in sorted(now) if n not in prev]
                diff["removed"] = [n for n in sorted(prev) if n not in now]
            cur["diff"] = diff

    # The first layer of a new line has no predecessor in that line, but it did
    # continue from somewhere: the layer that was newest in the realm at the
    # moment it was issued. Resolving that by ISSUE TIME rather than by tag is
    # what makes it stable — a 2026.09.21 cut later has a greater `issued`, so
    # it can never retroactively become 2026.10.0's branch point.
    by_issued = sorted(realm["layers"].items(), key=lambda kv: kv[1]["issued"] or "")
    for tag, layer in realm["layers"].items():
        layer["branched_from"] = None
        if layer["prev"] or not layer["issued"]:
            continue
        earlier = [t for t, o in by_issued
                   if o["issued"] and o["issued"] < layer["issued"]]
        if not earlier:
            continue
        parent = earlier[-1]
        src = realm["layers"][parent]["tools"]
        now = layer["tools"]
        layer["branched_from"] = {
            "layer": parent,
            "line": realm["layers"][parent].get("line"),
            "versions": [{"tool": n, "from": src[n]["version"], "to": now[n]["version"]}
                         for n in sorted(now)
                         if n in src and src[n]["version"] != now[n]["version"]],
            "added": [n for n in sorted(now) if n not in src],
            "removed": [n for n in sorted(src) if n not in now],
        }

    # Lines newest-first by line identity, not by recent activity. The timeline
    # draws one lane per line, and a lane that moves when an old line receives a
    # patch is harder to read than one that holds still: 2026.10 stays above
    # 2026.09 whichever was touched last. `newest_issued` is carried so a caller
    # that does want recency can sort on it.
    realm["lines"] = sorted(
        ({"line": line,
          "layers": sorted(tags, key=_sort_key)[::-1],
          "newest_issued": max(realm["layers"][t]["issued"] or "" for t in tags)}
         for line, tags in by_line.items()),
        key=lambda L: _sort_key(L["line"]), reverse=True)


def _instant(value) -> str | None:
    """A UTC time in the one form that compares as text, or None."""
    return value if isinstance(value, str) and INSTANT.match(value) else None


def _newer(doc: dict, layer: dict) -> bool:
    """Was the status document issued after the layer? Unknown counts as no."""
    issued = _instant(doc["issued-at"])
    made = _instant(layer["created"] or layer["issued"])
    return bool(issued and made and issued > made)


def _names_layers(affected) -> bool:
    return (isinstance(affected, list) and len(affected) > 0
            and all(isinstance(a, str) and LAYER_TAG.match(a) for a in affected))


def _problem(p: dict, tags: list, covered: set) -> dict:
    """One known problem, with its affected layers as ranges over the line."""
    affected = p["affected"]
    if not _names_layers(affected):
        affected = []     # nobody can say which layers are free of it
    hit = [i for i, t in enumerate(tags) if t in affected]
    ranges: list = []
    for i in hit:
        if ranges and ranges[-1][1] == tags[i - 1]:
            ranges[-1][1] = tags[i]
        else:
            ranges.append([tags[i], tags[i]])
    ranges += [[a, a] for a in affected if a not in tags]
    after = tags[hit[-1] + 1] if hit and hit[-1] + 1 < len(tags) else None
    severity = p["severity"].strip().lower()
    links: list = []
    for link in HTTPS_LINK.findall(p.get("detection") or ""):
        link = link.rstrip(".:!?")
        if link not in links:
            links.append(link)
    return {"id": p["id"], "title": p["title"].strip() or "No title given",
            "severity": p["severity"].strip(),
            "rank": SEVERITIES.index(severity) + 1 if severity in SEVERITIES else 0,
            "affected": affected, "ranges": ranges,
            # The next layer of the line that is not listed. `covered` says
            # whether the document is newer than it, so whether that means anything.
            "next": {"layer": after, "covered": after in covered} if after else None,
            "workaround": p.get("workaround"), "detection": p.get("detection"),
            "mitigation": p.get("mitigation"), "links": links}


def add_status(realm: dict) -> None:
    """Give every layer its state, from its line's newest list of problems.

    The withdrawn layers and the support end come from the newest document that
    has them.
    """
    docs, out = realm["status"], {}
    for entry in realm["lines"]:
        line, tags = entry["line"], entry["layers"][::-1]
        newest = docs.get(line, {}).get("newest")
        found = docs.get(line, {}).get("listed") or newest
        doc = found["doc"] if found else {}
        covered = {t for t in tags if found and _newer(doc, realm["layers"][t])}
        problems = [_problem(p, tags, covered) for p in doc.get("known-problems") or []]
        support = docs.get(line, {}).get("support")
        yanks = docs.get(line, {}).get("yanks")
        yanked = yanks["doc"]["yanked"] if yanks else {}
        if found:
            out[line] = {"counter": found["counter"], "issued": doc["issued-at"],
                         "support_until": support["doc"]["support-until"] if support else None,
                         "source": found["source"], "digest": found["digest"],
                         "has_list": _has_list(doc), "yanked": yanked, "problems": problems}
        for tag in tags:
            hits = [i for i, p in enumerate(problems) if tag in p["affected"] or not p["affected"]]
            hits.sort(key=lambda i: problems[i]["rank"])
            state = ("no_document" if not found else "no_list" if not _has_list(doc)
                     else "problems" if hits
                     else "none_listed" if tag in covered else "not_covered")
            reason = yanked.get(tag)
            reason = reason.strip() if isinstance(reason, str) else ""
            realm["layers"][tag]["status"] = {
                "state": state,
                "issued": doc.get("issued-at"),
                "covered": tag in covered,
                "count": len(hits),
                "worst": problems[hits[0]]["severity"] if hits else None,
                "problems": hits,
                "withdrawn": tag in yanked,
                "yanked": reason or None}
    realm["status"] = out


def add_tools_concerned(realms: dict) -> None:
    """Which tool of the layer each listed problem is about.

    A status document has no field for it. Every title so far opens with the
    tool's name, so a problem belongs to the tool whose name is exactly the
    title's first word. Anything else is counted as unmatched, not guessed.
    """
    for realm in realms.values():
        for tag, layer in realm["layers"].items():
            names = set(layer["tools"])
            for inc in layer["includes"]:
                if inc["resolved"]:
                    names |= set(realms[inc["realm"]]["layers"][inc["layer"]]["tools"])
            tools: dict = {}
            unmatched = 0
            for n in layer["status"]["problems"]:      # worst first
                p = realm["status"][_line_of(tag, layer)]["problems"][n]
                word = (p["title"].split() or [""])[0]
                if word not in names:
                    unmatched += 1
                    continue
                t = tools.setdefault(word, {"count": 0, "worst": p["severity"], "rank": p["rank"], "first": n})
                t["count"] += 1
            layer["status"]["tools"] = tools
            layer["status"]["unmatched"] = unmatched


def add_supported_until(realms: dict) -> None:
    """The earliest end anyone signed: the layer's own, the line's, its parts'.

    None where nobody states one, and for a composition also where a part
    states none or could not be read.
    """
    def end(realm: dict, tag: str) -> str | None:
        layer = realm["layers"][tag]
        line = realm["status"].get(_line_of(tag, layer)) or {}
        ends = [e for e in (layer["support_until"], line.get("support_until")) if isinstance(e, str) and e]
        ends = [min(ends)] if ends else []
        if layer["includes"]:
            if not all(i["resolved"] for i in layer["includes"]):
                return None
            ends += [end(realms[i["realm"]], i["layer"]) for i in layer["includes"]]
        return min(ends) if ends and None not in ends else None

    for realm in realms.values():
        for tag, layer in realm["layers"].items():
            layer["supported_until"] = end(realm, tag)


def resolve_compositions(realms: dict) -> None:
    """Resolve a composition's includes, and derive the horizon it does not state.

    A composition carries no payloads, so `support-horizon` computes its window
    from when the PAIRING was asserted. Because a composition is cut after the
    layers it composes, its own window routinely closes last — covalent states
    2026-10-30 while both its includes end 2026-10-24. varve#226.
    """
    for realm in realms.values():
        for layer in realm["layers"].values():
            if not layer["includes"]:
                continue
            windows = [layer["support_until"]] if layer["support_until"] else []
            tools = unverified = 0
            for inc in layer["includes"]:
                src = realms.get(inc["realm"], {}).get("layers", {}).get(inc["layer"])
                if not src:
                    inc["why"] = "missing"
                elif src["manifest_digest"] != inc["digest"]:
                    inc["why"] = "changed"
                else:
                    inc["why"] = None
                inc["resolved"] = inc["why"] is None
                if inc["why"]:
                    print(f"warning: {layer['layer']}: its part {inc['realm']} {inc['layer']} "
                          f"is {inc['why']}", file=sys.stderr)
                    continue
                inc["support_until"] = src["support_until"]
                inc["tools"] = len(src["tools"])
                inc["unverified"] = sum(1 for t in src["tools"].values()
                                        if t["proof"] == "unverified")
                inc["issued"] = src["issued"]
                inc["status"] = {k: src["status"][k] for k in ("state", "count", "worst", "withdrawn", "yanked")}
                # Is the pinned layer still the newest in its realm?
                newest = realms[inc["realm"]]["order"][0]
                inc["newest_in_realm"] = newest
                inc["behind"] = (sorted(realms[inc["realm"]]["layers"],
                                        key=_sort_key).index(newest)
                                 - sorted(realms[inc["realm"]]["layers"],
                                          key=_sort_key).index(inc["layer"]))
                tools += inc["tools"]
                unverified += inc["unverified"]
                if src["support_until"]:
                    windows.append(src["support_until"])
            # A composition's own document can list nothing while a layer inside
            # it has problems, so the page needs both.
            why = {i["why"] for i in layer["includes"]}
            if layer["status"]["state"] != "problems" and why != {None}:
                layer["status"]["state"] = "part_changed" if "changed" in why else "part_missing"
            layer["status"]["parts_clear"] = all(
                i["resolved"] and i["status"]["state"] == "none_listed"
                and not i["status"]["withdrawn"] for i in layer["includes"])
            layer["effective"] = {
                "support_until": min(windows) if windows else None,
                "constrained_by": [i["realm"] + " " + i["layer"] for i in layer["includes"]
                                   if i.get("support_until") == min(windows)] if windows else [],
                "overstated_days": ((datetime.date.fromisoformat(layer["support_until"])
                                     - datetime.date.fromisoformat(min(windows))).days
                                    if windows and layer["support_until"] else 0),
                "tools": tools, "unverified": unverified,
            }


def main() -> int:
    realms = {}
    try:
        for realm, repo in REALMS.items():
            realms[realm] = fetch_realm(realm, repo)
            add_diffs(realms[realm])
            add_status(realms[realm])
            docs = realms[realm]["status"].values()
            print(f"  {realm:18} {len(realms[realm]['order']):>3} layers  "
                  f"newest {realms[realm]['order'][0] if realms[realm]['order'] else '-'}  "
                  f"{len(docs)} status documents, {sum(len(d['problems']) for d in docs)} known problems")
    except (urllib.error.URLError, TimeoutError, KeyError) as e:
        # A registry hiccup must not fail the deploy. The committed snapshot
        # stays in place and the page reports how old it is, which is the
        # behaviour pulseengine.eu#201 asked for: a stale panel that says so.
        print(f"warning: cannot read ghcr.io ({e}); keeping {OUT.name} as committed",
              file=sys.stderr)
        return 0 if OUT.is_file() else 2

    empty = [r for r, v in realms.items() if not v["order"]]
    if empty:
        print(f"error: realms answered but hold no layer: {empty}", file=sys.stderr)
        return 1

    resolve_compositions(realms)
    add_tools_concerned(realms)
    add_supported_until(realms)
    out = {"generated_utc": os.environ.get("PULSEENGINE_LAYERS_NOW")
           or datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
           "realms": realms}
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(out, separators=(",", ":")))
    total = sum(len(v["order"]) for v in realms.values())
    print(f"{total} layers across {len(realms)} realms -> {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
