#!/usr/bin/env python3
"""
Rebuild the bundled eXoWin9x assets from the pack's own metadata.

Inputs, all off the eXoWin9x torrent (init-dev.sh --win9x fetches them):
    <data>/eXoWin9x/95-97/Content/XOWin9xMetadata.zip   catalogue XML + media
    <data>/eXoWin9x/95-97/Content/!Win9Xmetadata.zip    per-game launch files
    win9x.txt                                           eXo's launcher index
                                                        (inside eXo/util/utilWin9x.zip)

Produces:
    metadata/Win9x.xml.gz        the catalogue (xml/Windows 9x.xml)
    metadata/Win9x_configs.zip   .conf/.bat/.cfg only (Play.conf for DOSBox-X
                                 games, Play.cfg for 86Box games, the confs
                                 without their comment lines) - manuals,
                                 extras and the Network.ps1 scripts stay out
    metadata/dosbox9x.txt        game -> engine variant, from win9x.txt.
                                 Slugs: x98 (DOSBox-X), 86box, 86boxME,
                                 86boxP2 - written as "<game>:<slug>\\dosbox.exe"
                                 so generate_db's existing parser applies.

Usage:
    python3 scripts/gen_win9x_assets.py [--content DIR] [--index win9x.txt]
                                        [--xml FILE] [--configs ZIP_OR_DIR]
    --xml and --configs override the files in --content; --configs also takes a
    directory laid out like the zip (eXo/eXoWin9x/!win9x/...).
"""

import argparse
import gzip
import os
import re
import sys
import zipfile
from collections import Counter
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

# win9x.txt names the universal launcher per game ("<game>:<launcher>.bat").
# 9xlaunch2 is the same DOSBox-X launch on a nightly build; the nightly is
# only needed for remote multiplayer, which Exodium does not offer.
SLUGS = {
    "9xlaunch.bat": "x98",
    "9xlaunch2.bat": "x98",
    "9xlaunch86box.bat": "86box",
    "9xlaunch86boxme.bat": "86boxME",
    "9xlaunch86boxp2.bat": "86boxP2",
}
KEEP = (".conf", ".bat", ".cfg")


def keep(name: str) -> bool:
    """Launch files only: not Extras, not the per-game install.bat."""
    lower = name.lower()
    return lower.endswith(KEEP) and "/extras/" not in lower and not lower.endswith("/install.bat")


def find_xml(zf: zipfile.ZipFile) -> bytes:
    name = "xml/Windows 9x.xml"
    if name in zf.namelist():
        return zf.read(name)
    sys.exit(f"{name} not found in the metadata zip")


def main() -> None:
    default = Path(os.environ.get("XDO_DEV_DATA", Path.home() / ".exodium-dev"))
    ap = argparse.ArgumentParser()
    ap.add_argument("--content", type=Path, default=default / "eXoWin9x/95-97/Content")
    ap.add_argument("--index", type=Path, default=default / "eXoWin9x/win9x.txt")
    ap.add_argument("--xml", type=Path)
    ap.add_argument("--configs", type=Path)
    args = ap.parse_args()

    if args.xml:
        xml = args.xml.read_bytes()
    else:
        media_zip = args.content / "XOWin9xMetadata.zip"
        if not media_zip.is_file():
            sys.exit(f"Missing {media_zip}\nRun: pnpm run init-dev --win9x")
        with zipfile.ZipFile(media_zip) as zf:
            xml = find_xml(zf)
    out = REPO / "metadata/Win9x.xml.gz"
    out.write_bytes(gzip.compress(xml, 9))
    games = len(re.findall(rb"<Game>", xml))
    print(f"{out.name}: {out.stat().st_size / 1048576:.1f} MB, {games} <Game> blocks")

    configs = args.configs or args.content / "!Win9Xmetadata.zip"
    if configs.is_dir():
        files = {
            p.relative_to(configs).as_posix(): p
            for p in configs.rglob("*")
            if p.is_file() and keep(p.as_posix())
        }
        read = lambda name: files[name].read_bytes()  # noqa: E731
        names = sorted(files)
    else:
        if not configs.is_file():
            sys.exit(f"Missing {configs}\nRun: pnpm run init-dev --win9x")
        zin = zipfile.ZipFile(configs)
        infos = {i.filename: i for i in zin.infolist() if not i.is_dir()}
        names = sorted(n for n in infos if keep(n))
        # Read everything before writing: writestr() mutates the ZipInfo it is
        # handed, and those are zin's own objects.
        cache = {n: zin.read(n) for n in names}
        read = cache.__getitem__

    out = REPO / "metadata/Win9x_configs.zip"
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zout:
        for name in names:
            info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            data = read(name)
            if name.lower().endswith(".conf"):
                # 88% of a DOSBox-X conf is its option reference; the
                # comments carry no behaviour.
                data = b"".join(l for l in data.splitlines(keepends=True) if not l.startswith(b"#"))
            zout.writestr(info, data)
    print(f"{out.name}: {len(names)} entries, {out.stat().st_size / 1048576:.1f} MB")

    if not args.index.is_file():
        sys.exit(f"Missing {args.index} (eXo/util/win9x.txt inside utilWin9x.zip)")
    lines, histogram = [], Counter()
    for raw in args.index.read_text(encoding="cp1252", errors="replace").splitlines():
        game, sep, launcher = raw.strip().rpartition(":")
        if not sep or not game:
            continue
        slug = SLUGS.get(launcher.lower())
        if slug is None:
            print(f"WARN: unknown launcher {launcher!r} for {game!r}")
            continue
        histogram[slug] += 1
        lines.append(f"{game}:{slug}\\dosbox.exe")
    out = REPO / "metadata/dosbox9x.txt"
    out.write_text("\n".join(sorted(lines)) + "\n", encoding="utf-8")
    print(f"{out.name}: {len(lines)} entries")
    for slug, n in histogram.most_common():
        print(f"  {slug}: {n}")


if __name__ == "__main__":
    main()
