#!/usr/bin/env python3
"""
Compare the torrents retro-exo.com publishes with the ones Exodium bundles.

An installed catalogue is only valid for the torrent it was built against
(§10, issue #18): file indices shift when eXo rebuilds a pack. This is the
backstop that notices - eXo announces releases in its own channels first.

    python3 scripts/torrent_watch.py [--report FILE]

Exit status 0: nothing to do. 1: something changed; the report says what.
2: the watch could not look (a page or torrent did not load) - never a silent 0.

A published torrent is
  bundled   its infohash is one of torrents/*.torrent
  updated   same file name as a bundled torrent, different infohash, or a new
            name carrying the same prefix (eXoWin9x 95-97 -> a later volume)
  new       anything else not listed in scripts/torrent_watch_seen.json
  missing   a bundled torrent that no published page lists any more

`seen` records torrents that were looked at and deliberately not integrated
(add an entry once a "new" one has been decided on).
"""

import argparse
import hashlib
import json
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SITE = "https://www.retro-exo.com/"
PAGES = ["exodos.html", "win3x.html", "win9x.html", "scummvm.html", "appleIIGS.html", "dreamm.html", "if.html", "demoscene.html", "rlp.html"]
# Linked from no page the scraper reads (eXo's language-pack downloads).
DIRECT = ["eXoDOS_GLP.torrent", "eXoDOS_PLP.torrent", "eXoDOS_SLP.torrent"]
TORRENT = re.compile(r"""["'(=]\s*([A-Za-z0-9_%./ +-]+?\.torrent)""")


def fetch(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "exodium-torrent-watch"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def bdecode(b: bytes, i: int = 0):
    c = b[i:i + 1]
    if c == b"i":
        j = b.index(b"e", i)
        return int(b[i + 1:j]), j + 1
    if c == b"l":
        i += 1
        out = []
        while b[i:i + 1] != b"e":
            v, i = bdecode(b, i)
            out.append(v)
        return out, i + 1
    if c == b"d":
        i += 1
        out = {}
        while b[i:i + 1] != b"e":
            k, i = bdecode(b, i)
            v, i = bdecode(b, i)
            out[k] = v
        return out, i + 1
    j = b.index(b":", i)
    n = int(b[i:j])
    return b[j + 1:j + 1 + n], j + 1 + n


def describe(data: bytes) -> dict:
    root, _ = bdecode(data)
    start = data.index(b"4:info") + 6
    _, end = bdecode(data, start)
    info = root[b"info"]
    files = info.get(b"files")
    size = sum(f[b"length"] for f in files) if files else info[b"length"]
    return {
        "infohash": hashlib.sha1(data[start:end]).hexdigest(),
        "name": info[b"name"].decode("utf-8", "replace"),
        "files": len(files) if files else 1,
        "gb": round(size / 1e9, 1),
    }


ERRORS: list[str] = []


def published() -> dict[str, str]:
    """file name -> absolute URL, from the pages and the scripts they load."""
    found: dict[str, str] = {name: SITE + name for name in DIRECT}
    for page in PAGES:
        url = SITE + page
        try:
            html = fetch(url).decode("utf-8", "replace")
        except Exception as e:
            ERRORS.append(f"{url}: {e}")
            continue
        texts = [html]
        for src in re.findall(r"""<script[^>]+src=["']([^"']+\.js)["']""", html):
            try:
                texts.append(fetch(urllib.parse.urljoin(url, src)).decode("utf-8", "replace"))
            except Exception as e:
                ERRORS.append(f"{src}: {e}")
        for text in texts:
            for ref in TORRENT.findall(text):
                full = urllib.parse.quote(urllib.parse.urljoin(url, ref.strip()), safe=":/%")
                found[urllib.parse.unquote(full.rsplit("/", 1)[-1])] = full
    return found


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", type=Path)
    args = ap.parse_args()

    bundled = {}
    for f in sorted((REPO / "torrents").glob("*.torrent")):
        bundled[describe(f.read_bytes())["infohash"]] = f.name
    seen = json.loads((REPO / "scripts/torrent_watch_seen.json").read_text())

    rows, flagged, seen_hashes = [], [], set()
    for name, url in sorted(published().items()):
        try:
            d = describe(fetch(url))
        except Exception as e:
            ERRORS.append(f"{url}: {e}")
            continue
        seen_hashes.add(d["infohash"])
        if d["infohash"] in bundled:
            status = "bundled"
        elif seen.get(name) == d["infohash"]:
            status = "seen"
        elif bundled.get(d["infohash"]) is None and any(b.lower().split(".")[0].split("_")[0] == name.lower().split(".")[0].split("_")[0] for b in bundled.values()):
            status = "updated"
        else:
            status = "new"
        rows.append((status, name, d))
        if status in ("updated", "new"):
            flagged.append((status, name, url, d))

    # A bundled torrent that no page lists any more (rebuilt under a new name,
    # or a link format the scraper no longer reads) must not pass silently.
    for infohash, name in sorted(bundled.items(), key=lambda kv: kv[1]):
        if infohash not in seen_hashes:
            flagged.append(("missing", name, SITE, {"infohash": infohash, "gb": 0}))

    if not rows:
        print("The watch could not look:\n" + "\n".join(ERRORS or ["no torrent links found on any page"]), file=sys.stderr)
        return 2

    lines = ["| status | file | infohash | size | files |", "|---|---|---|---|---|"]
    for status, name, d in rows:
        lines.append(f"| {status} | {name} | `{d['infohash']}` | {d['gb']} GB | {d['files']} |")
    report = "\n".join(lines) + "\n"
    if flagged:
        report = (
            "Torrents on retro-exo.com that Exodium does not bundle yet:\n\n"
            + "\n".join(f"- **{s}**: [{n}]({u}) `{d['infohash']}` ({d['gb']} GB)" for s, n, u, d in flagged)
            + "\n\nOnce decided, add a torrent that stays out to `scripts/torrent_watch_seen.json`. "
            "An update needs the merge import and regenerated assets (issue #18).\n\n"
            + report
        )
        if ERRORS:
            report += "\nThe watch could not load:\n" + "\n".join(f"- {e}" for e in ERRORS) + "\n"
    print(report)
    if args.report:
        args.report.write_text(report)
    if flagged:
        return 1
    if ERRORS:
        print("The watch could not look:\n" + "\n".join(ERRORS), file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
