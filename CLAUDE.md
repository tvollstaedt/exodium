# Exodium - Project Guide for Claude

This file is the handover document for future Claude sessions working on **Exodium**, a cross-platform eXoDOS game launcher. Read it first before touching the code.

## What is Exodium?

Exodium replaces the Windows-only LaunchBox frontend that ships with the [eXoDOS v6](https://www.retro-exo.com/exodos.html) collection. It is a native desktop app that lets users browse, download, and launch DOS games from the eXoDOS torrents without having to download the full ~4.9 GB metadata archive upfront.

**Core value proposition:**
- Runs on Linux (primary target), macOS, Windows
- Tiny install (~4 MB of bundled gzipped metadata instead of the full 4.9 GB)
- Streams individual games from the torrents on demand
- Unified view across the four eXoDOS sub-collections (eXoDOS, GLP, PLP, SLP)
  plus eXoWin3x (1,138 Windows 3.x games, see §15), eXoWin9x (§16),
  eXoScummVM (§18) and eXoAppleIIGS (§23)

## Tech stack

| Layer | Tech |
|---|---|
| Shell | Tauri v2 (custom window, `decorations: false`) |
| Frontend | SolidJS + TypeScript + Vite |
| UI components | Ark UI headless (`@ark-ui/solid`) - Select, Progress, Dialog, Tooltip |
| Backend | Rust |
| DB | SQLite via `rusqlite` (WAL mode) |
| Torrent | `librqbit` with selective file downloads |
| Package manager | `pnpm` |

## Repository layout

```
exodium/
├── CLAUDE.md                 ← this file
├── src/                      ← SolidJS frontend
│   ├── api/tauri.ts          ← typed invoke() wrappers
│   ├── components/
│   │   ├── GameCard.tsx      ← main grid card + multi-lang picker
│   │   ├── WindowFrame.tsx   ← custom titlebar (needed because decorations:false)
│   │   └── ...
│   ├── pages/
│   │   ├── Setup.tsx         ← first-run wizard (collection selection, data dir)
│   │   └── Library.tsx       ← main grid with "All Games" / "My Games" tabs
│   ├── stores/
│   │   ├── games.ts          ← paginated game list + filters
│   │   ├── downloads.ts      ← SHARED download state (so EN+DE cards stay in sync)
│   │   └── thumbnails.ts     ← thumbnail directory resolver
│   └── styles/main.css
├── src-tauri/
│   ├── capabilities/default.json   ← Tauri permissions (drag/resize perms live here)
│   └── src/
│       ├── commands/
│       │   ├── collections.rs ← CollectionDef, COLLECTION_MAP, Launcher, per-collection path shapes
│       │   ├── paths.rs       ← resource/log dirs, game_root, launch conf dir
│       │   ├── setup.rs       ← init_download_manager, setup flow, factory_reset
│       │   ├── layout.rs      ← folder-layout migration into the single root
│       │   ├── library.rs     ← torrent matching, install scan, uninstall, reset
│       │   ├── install.rs     ← download_game, progress watch, extraction
│       │   ├── assets.rs      ← cover tiers, gallery cache, manuals
│       │   ├── games.rs       ← get_games, settings, launch_game (DOSBox pipeline)
│       │   ├── win9x.rs / scummvm.rs / appleiigs.rs ← the other three launchers
│       │   ├── reading.rs     ← Lesesaal: issue fetch, cache, reading state
│       │   ├── shell_open.rs  ← system-handler spawns + the AppImage env scrub (§20)
│       │   └── mod.rs         ← re-exports; lib.rs registers commands from here
│       ├── media_sources.rs   ← the Media Pack as a non-collection source (§19)
│       ├── db/
│       │   ├── schema.rs      ← CREATE TABLE statements
│       │   ├── reading.rs     ← publications, issues, articles, reading state
│       │   └── queries.rs     ← fetch_games_filtered (merged rows), attach_language_maps
│       ├── import/            ← LaunchBox XML parser
│       ├── torrent/           ← librqbit wrapper, per-collection download manager
│       └── models/
├── metadata/                  ← BUNDLED with the app (checked in)
│   ├── MS-DOS.xml.gz          ← main eXoDOS catalog (~4 MB gzipped)
│   ├── GLP.xml.gz / PLP.xml.gz / SLP.xml.gz
│   ├── Win3x.xml.gz           ← eXoWin3x catalog (platform "Windows 3x")
│   ├── eXoDOS_configs.zip     ← DOSBox configs bundled
│   ├── GLP_configs.zip
│   ├── Win3x_configs.zip      ← .conf/.bat only, stripped from a 648 MB source
│   ├── dosbox.txt             ← title → emulator variant (eXoDOS, from eXo)
│   ├── dosbox3x.txt           ← same for eXoWin3x, generated from the launcher bats
│   ├── ScummVM.xml.gz         ← eXoScummVM catalog (platforms "ScummVM" + "ScummVM SVN")
│   ├── media.json.gz          ← Lesesaal catalogue: magazines, books, catalogs
│   ├── media_articles.txt     ← eXo's per-game magazine index (shortcode → page)
│   ├── scummvm.txt            ← eXo's launch index: dir → engine:gameid → pinned build
│   ├── dosboxsvm.txt          ← dir → build slug, feeds dosbox_variant for eXoScummVM
│   ├── scummvm_ini/<build>.ini ← eXo's per-build scummvm.ini (targets + defaults)
│   ├── AppleIIGS.xml.gz       ← eXoAppleIIGS catalog (platform "Apple IIGS")
│   ├── AppleIIGS_configs.zip  ← eXo's !appleiigs bats + GSplus configs, Extras stripped
│   └── appleiigs.json         ← launch index: eXo's exception.bat decisions as data (§23)
├── torrents/                  ← .torrent files shipped with the app
│   ├── eXoDOS.torrent
│   ├── eXoDOS_GLP.torrent
│   ├── eXoDOS_PLP.torrent
│   ├── eXoDOS_SLP.torrent
│   ├── eXoWin3x.torrent
│   ├── eXoScummVM.torrent
│   ├── eXoAppleIIGS.torrent
│   └── eXoDOS Media Pack.torrent  ← magazines, books, catalogs (§19)
├── thumbnails/eXoDOS/*.jpg    ← 7,604 shortcode-keyed thumbs, 400px Q90, ~300 MB (gitignored, generated by init-dev)
├── scripts/
│   ├── init-dev.sh            ← one-time dev setup (get-dosbox + thumbnails)
│   ├── get-dosbox.sh          ← download DOSBox Staging binary for current platform
│   ├── gen_thumbnails.py      ← resize + rename box-art images from a metadata ZIP
│   ├── gen_previews.py        ← rebuild bundled Tier 0 previews from those covers
│   ├── gen_win3x_assets.py    ← rebuild the bundled eXoWin3x metadata files
│   ├── gen_scummvm_assets.py  ← rebuild the bundled eXoScummVM catalog, index and inis
│   ├── gen_iigs_assets.py     ← rebuild the bundled eXoAppleIIGS catalog, configs and index
│   └── iigs_playtest.tsv      ← how eXo's MAME/GSport games fare under GSplus (§23)
├── src-tauri/binaries/        ← gitignored; platform-specific DOSBox binaries (dosbox-staging-<triple>)
└── manifest.json              ← update-check manifest (tracked; placeholder values until prod hosting exists)
```

## Key architectural decisions (don't re-litigate these)

### 1. Shortcode is the universal game key
The `application_path` in LaunchBox XML looks like `eXo\eXoDOS\!dos\SQ5\dosbox.conf` - the `SQ5` segment is the **shortcode**. It keys:
- Thumbnails: `thumbnails/eXoDOS/SQ5.jpg`
- Language variant merging (EN/DE/FR/PL/... rows with the same shortcode are one game)
- Save backup directories: `!save/<shortcode>/`

PLP (Polish) metadata uses `!polish/GameName.bat` instead and has no shortcode. We backfill shortcodes from matching EN titles via a SQL UPDATE in `setup.rs` (`setup_from_local`).

**Unique per pack family, NOT globally.** eXoWin3x reuses ten eXoDOS shortcodes
for entirely different games (`EarthQue` is *Earthquest* under DOS and
*Eyewitness Virtual Reality: Earth Quest* under Win3x). Every join on shortcode
therefore goes through `same_group()` / `family_expr()` in `queries.rs`, which
adds "…and both rows belong to the same family", where a family is the
collection's base id (`collection_base_id`: the four eXoDOS packs share one,
eXoWin3x is its own). Pairing on the shortcode alone merges the two into a
single card and drops one game from the catalogue - there is a regression test
(`same_shortcode_in_another_pack_is_not_a_variant`).

**Case alone does not make two rows one game.** `generate_db` re-cases a
localized shortcode that matches an English one in case only (DE `abanplac` →
`Abanplac`) so the two merge, but only when `title_canonical` agrees: GLP's
`Talisman` (1995) and eXoDOS's `talisman` (1987) are different games. Merged,
the German row also launched the English conf wherever the filesystem ignores
case, because eXo files it (and 97 other German-only games) under
`RootFolder !dos\<code>` while the config sits in `!dos\!german\<code>\`;
`generate_db` stores the `!german` path for those rows. Guard:
`no_bundled_conf_path_exists_only_in_another_case`.

### 2. ONE root for every collection (eXo's merged layout)

All packs share a single directory inside the data dir - the same shape eXo's
own `Setup`/`eXoMerge` bats produce:

```
<data_dir>/<root_folder>/     ← "eXoDOS" by default; the imported folder's own
                                 name after an import
  eXo/eXoDOS/…                ← eXoDOS + the three language packs (overlay)
  eXo/eXoWin3x/…
  eXo/eXoWin9x/…  eXo/emulators/…  eXo/util/…
  Content/
```

`paths::game_root(data_dir)` is the single source of truth (`root_folder`
config key, cached in a `RwLock` and loaded by `get_setup_status` /
`init_download_manager`); `DownloadManager::torrent_root()` returns it too, so
librqbit writes every torrent into the same tree. Do NOT reintroduce
`<data>/<torrent name>/` roots: that was librqbit's naming leaking into the
layout, it made an imported eXo installation look half-empty (only the DOS
pack was found, inviting a second 282 GB download), and it is not a layout any
eXo tool creates.

**librqbit's session persistence pins the output folder, so it has to be
policed on every start.** `session.json` stores each torrent's
`output_folder` from when it was ADDED, and a restored torrent keeps it - our
`add_torrent` then returns `AlreadyManaged` and the option is ignored.
`evict_mismatched_session_torrents` therefore drops every persisted torrent
whose folder is not EXACTLY `game_root` (an "is it under the data dir?" check
is not enough - `<data>/eXoWin9x` passes that one) and lets the normal add
recreate it. Eviction also removes the `.bitv`, which is correct: the
bitfield described a tree at the old path. For the same reason `migrate_layout`
clears the managers BEFORE it moves anything - librqbit's init opens, and
therefore creates, every selected file, so a live session re-materialized the
whole old tree one second after the merge emptied it.

**A pre-single-root install has its games AT the data dir**, not in a folder
inside it: the main eXoDOS torrent used to write straight into `<data>/eXo/…` +
`<data>/Content/…`. `<data>/<root_folder>` can never name that, so those users
would get `<data>/eXoDOS/` as their root and a 282 GB re-download beside the
games they own (measured on a dev machine: 8.7 GB of a second eXoDOS tree
inside the first). `repair_legacy_root` therefore writes the `root_folder`
sentinel `"."` - `game_root` then returns the data dir itself. It runs from
`load_root_folder`, the one function every entry point calls before deriving a
path, and keys on `root_folder` being unset, which is true only for those
installs. The data dir is deliberately NOT moved up a level instead: content
packs and the video/gallery caches hang off it, and it would drop Exodium's
`content/` into the user's parent folder. Two consequences to keep in mind:
`factory_reset` must delete `eXo/` and `Content/` rather than the root when the
two are the same directory (never remove the folder the user picked), and
`stray_roots` may then also look BESIDE the data dir - that is where the old
per-torrent folders sit in this shape, and it is gated on it so a normal
install never has its parent swept.

Installs made before this keep their old folders until the user agrees to move
them: `pending_layout_migration` finds strays, `migrate_layout` renames them
into the root. Declining writes `layout_migration = skip`, which only silences
the STARTUP prompt - the command still reports the folders (`prompt: false`)
so Settings → Library can offer the merge later. Hence no "don't ask again"
checkbox: with the merge reachable from Settings, "Not now" can simply mean
"not now, ask me nowhere else".

Declining is not free, and the dialog says so: paths come from the single root
only, so an unmerged folder is invisible - its games read as uninstalled and
re-downloading one puts a SECOND copy in the real root while the first keeps
the disk space. Reading from both roots was deliberately not reintroduced;
that is the multi-root complexity this change removed, and it would let the
split grow instead of ending it.

The migration must LEAVE NOTHING BEHIND, because the prompt keys on "does a
stray root still exist" - a merge that stops at the first name clash asks
again at every start with nothing left to do (seen in testing). So on a
conflict the **larger file wins** and the other is deleted: the loser is a
zero-byte placeholder (librqbit allocates one per file in the collection) or a
half-finished download, the winner the real archive. Emptied directories are
removed - including OS junk (`.DS_Store`, `Thumbs.db`, `desktop.ini`,
AppleDouble `._*`), which `is_os_metadata` skips on the way over and deletes on
the way out; without that, two Finder files survived a 48 GB merge, the folder
stayed, and the prompt came back at every start. A folder still holding a real
file Exodium did not place there is kept and logged. Test: `merging_keeps_the_larger_copy_and_clears_the_old_folder`.

### 2b. History: per-collection subdirectories
All four eXoDOS torrents have the same internal name `eXoDOS`, which causes librqbit file-path collisions when run against a shared directory. The layout is:

```
<data_dir>/              ← main eXoDOS torrent writes here
<data_dir>/eXoDOS_GLP/   ← GLP writes here
<data_dir>/eXoDOS_PLP/
<data_dir>/eXoDOS_SLP/
```

`COLLECTION_MAP` in `collections.rs` is ordered **LP first, eXoDOS last** so title-matching prefers LP entries when populating merged rows.

### 3. Multi-language games are merged in `fetch_games_filtered`
One row per shortcode returned to the frontend (`PRIMARY_ROW_CONDITION` in `queries.rs` picks the EN row, lowest id as tiebreak), with `available_languages` = a string like `"EN:0,DE:2"` attached by `attach_language_maps` for groups with >1 variant. State codes: `0=available`, `1=in_library/downloading`, `2=installed`. The frontend parses this in `util.ts::parseLangEntries()` (used by `GameCard.tsx::langEntries()`).

`build_where_clause` evaluates filters (title search, genre, collection, favorites) against EVERY variant of a group via an EXISTS subquery, so searching a localized title or filtering an LP collection still surfaces the merged EN primary row. History: this merging was lost in the pre-built-DB migration (per-language duplicate cards, dead badges) and restored in 0.8.4.

### 4. `in_library` vs `installed` (two flags, not one)
- `in_library = 1` → shown in "My Games" (sticky: set on download start, cleared on uninstall)
- `installed = 1` → ZIP has been extracted and game is playable

This lets the "My Games" view show a download progress card immediately when the user clicks download, before extraction finishes.

**The library follows the user's intent, never the disk.** A torrent piece is
8 MiB and most eXoDOS archives are far smaller, so downloading one game
delivers whichever neighbours share its pieces - complete, valid archives, not
fragments (`Wolfenstein 3D` brings `Wolfendoom` and `ROTT Part 2`; `util.zip`
brings the four ZZT titles that sit in front of it). `scan_installed_games`
used to mark every archive over 1 KB as `installed = 1, in_library = 1`, which
turned four installed games into seventeen for one user. So: pass 2 may only
CONFIRM rows that are already `in_library`, `adopt_from_disk` (import, the
Rescan button, a data-dir change - never the startup scan) is the only way an
archive creates an entry, and `clear_collateral_library_entries` drops rows
whose every piece is covered by a file that WAS requested. Do not try to tell
collateral apart by inspecting the archives: they are complete, so integrity
tells you nothing - the torrent's geometry does. Sizes come from the bundled `.torrent`
(`download_size` is ZIP + GameData and would reject every game with extras).
Cleanup and adoption are opposites and never run in the same pass, and an
IMPORTED install (`library_from_disk`, written by `setup_from_local`) is never
cleaned at all - there the archives ARE the library, so "no piece of this was
worth fetching on its own" describes every game the user owns. Sizing is
lenient on both the import route and when no bundled torrent could be parsed:
without a measure, rejecting every archive would flip a full installation to
"not installed" and invite a re-download.

**Full length is not complete, though** - the opposite case. librqbit sets a
file to its final length and writes 16 KiB blocks as they arrive, so a
neighbour's download or a stopped transfer leaves an archive at exact torrent
length with zeros where pieces are missing (ZZT: 63 MB long, 800 KB
allocated; others fully allocated but zeroed by a non-sparse copy). Size
alone confirmed those at every start, and Play answered "download first".
So before pass 2 confirms or adopts an archive, `entries_present` reads its
central directory (`zip_range::read_central_directory_blocking`, one tail
read in the normal case) and checks the local-header signature of one entry
per torrent-aligned 16 KiB block - a missing block zeroes every header in it,
so that is as strong as checking all, and a per-PIECE check is not (a partial
piece passed it). Only candidates are read (a stem that maps to a row this
pass would touch), a failure logs one line and deletes nothing, and an
imported library skips it (§22: thousands of archives at every start).
Measured: 2 reads per startup candidate, 86 ms for a full Rescan. The limit is
a hole inside one entry's data with no entry start in it - a single large ISO
entry passes, and its extraction error does not reset `installed`.

### 5. Uninstall keeps the user's files, decided against the archive

On uninstall, `back_up_user_data` (`user_data.rs`) compares every file in the
game directory with the archive's central directory (name, size, then CRC-32)
and moves only what is new or changed to `!save/<shortcode>/` (EN) or
`<lang_dir>/!save/<shortcode>/` (LP variants - language-scoped so variants
can't clobber each other's backup); the pristine rest is deleted. An overlay
variant (§10a) is compared against base plus patch, or the copied English tree
would all read as user data. A standalone variant is compared against its
archive PLUS the English sibling's when that is on disk: a match to either is
not user data, which is what clears a localized folder an old shared-backup
restore filled with the English game. On reinstall, `extract_game_zip` copies the backup
over the fresh extraction, probing the lang-scoped location first, then the
legacy shared one, and removes the backup once it is restored. Without an
archive to compare against (no ZIP and no manifest) the WHOLE directory is
renamed into `!save`, and the result message says so.

The Windows rules are load-bearing: `rename` of a directory fails there while
any file inside is open and `remove_dir_all` fails on a fresh tree an indexer
or scanner still holds - so both go through `remove_tree` / `rename_retry`
(retries, read-only attribute cleared), the `!save` parent is created before
the rename, and a delete that still fails is an ERROR: the row stays installed
and the toast carries the OS error. Never swallow that error again - it made a
multi-GB ScummVM game "uninstall" into a full copy beside the original.

**The archive is kept after install by default, and the number on a card is
the download, not the footprint** (`keep_archives` config; Settings → Storage
carries the switch and a "Remove" for the archives of installed games). Kept
means Reset and seeding work; dropped means `drop_archive_after_install` writes
the archive's manifest to `content/pristine/<source>_<index>.idx` (so the next
uninstall can still tell saves from game files), deletes the file and clears
its ledger through `invalidate_after_file_delete`. Reset without an archive
wipes the directory and answers `redownload: true`; the frontend starts the
download, whose poll unpacks the copy. The detail panel's "On disk" row
(`game_disk_usage`) shows game, archive and save backup separately; the
variant prices in `get_game_variants` deduct files the session already holds.

**Settings → Storage is the disk's single view** (`commands/storage.rs`,
`StorageTab.tsx`): one walk over the data folder puts every file in one
category by PATH, never by folder name alone - Exodium's `content/` and eXo's
`Content/` are one directory on a case-insensitive filesystem, so `GameData`
is extras while `posters`/`metadata`/`emulators` are packs and `videocache`
& co. are caches. A zip in the game tree counts as an archive only if it
opens (`real_archive_bytes`); a piece fragment is "Other". The walk takes
seconds on a large library, so the tab measures once per session and every
cleanup action re-measures. The settings dialog itself lives in
`SettingsDialog.tsx` (sidebar sections General / Storage / Network / Content
Packs / About) with one row shape, `SettingRow`, for everything.

Because that restore is unconditional, **uninstall + reinstall cannot produce a
clean slate** - `reset_game_data` (detail panel, "↺ Reset", two-click confirm)
is the operation that can: it deletes the game dir AND the `!save/` backup, then
unpacks the ZIP again. It validates the ZIP BEFORE deleting anything, since
`zip.exists()` is true for almost every uninstalled game (see §16) and a
placeholder must not cost the user their install.

It matters beyond savegames for eXoWin9x, where the game's own VHD is D: and
holds the guest filesystem. Windows clears that volume's FAT "clean shutdown"
bit on the first write and only restores it on a proper shutdown, so a session
ended by closing the emulator window leaves it dirty and the next boot runs
ScanDisk - self-perpetuating, since the repaired volume is dirtied again on the
next unclean exit. Measured on a dev machine: 2 of 11 installed Win9x games sat
at `FAT[1] = 0x07ffffff` between sessions. Do NOT "fix" that by clearing the bit
directly - that skips the filesystem check after a hard abort, turning a
detected inconsistency into silent save corruption. Reset restores the pristine
VHD from the ZIP instead; the durable answer is shutting Windows down from the
Start menu.

### 6. LP games auto-download shared EN GameData
Videos and animations for LP games live in the main eXoDOS torrent's GameData folder. `download_game` in `install.rs` auto-fetches the matching EN GameData entry when installing an LP variant. `get_game_variants` deducts an archive or GameData file that is full-length on disk AND complete in the ledger (a full-length file alone is librqbit's sparse pre-allocation), so the displayed size is what the click fetches.

### 7. Bundled metadata instead of downloading
The 4.9 GB of LaunchBox XML + images from the torrent is replaced with ~4.2 MB of gzipped XMLs in `metadata/` and a shortcode-keyed thumbnail set in `thumbnails/`. These ship with the app binary. The regenerate script parses XML per `<Game>` block (NOT across block boundaries - a previous bug mapped SQ5 to Bloxit's image).

### 8. Tauri permissions must be explicit
`core:default` does **NOT** include window drag/resize. `src-tauri/capabilities/default.json` must list:
- `core:window:allow-start-dragging`
- `core:window:allow-start-resize-dragging`
- `core:window:allow-minimize` / `allow-maximize` / `allow-close`

## Testing on Linux and Windows

Two local UTM VMs on MARU cover what macOS cannot show: `tauri-driver` E2E
(Linux and Windows only), window behaviour, installers, path handling.

```bash
cd ~/Sync/Dev/privat/vm-lab
./lab.sh start linux && ./lab.sh wait linux
./lab.sh run linux exodium.sh ~/Sync/Dev/privat/exodium
./lab.sh run windows exodium.ps1 ~/Sync/Dev/privat/exodium
```

Usage and pitfalls: `~/Sync/Dev/privat/vm-lab/CLAUDE.md`. Both jobs install
the toolchain on first run, then run typecheck, vitest, clippy, cargo test,
a debug `tauri build` and the E2E suite in `e2e/` (WebdriverIO against
`tauri-driver`; there is no WebDriver for WKWebView, so it never runs on
macOS). `examples/e2e_seed.rs` puts the app into a configured OFFLINE state
first - it overwrites the real app database, hence its `EXODIUM_E2E=1` guard.
Specs select by `data-testid`, never by CSS class, and all run in one session. Windows is ARM64, which is where `ring` wants
clang and CI's x86_64 build never does; `.vmlabignore` keeps the 1.4 GB of
thumbnails and the platform-foreign sidecar out of the transfer.

## Development workflow

```bash
pnpm install

# First time on a new machine - downloads DOSBox Staging + thumbnails:
# Prerequisites: aria2c  (brew install aria2 / apt install aria2)
#                Pillow   (pip3 install Pillow)
pnpm run init-dev           # interactive: prompts for language pack downloads
pnpm run init-dev --glp     # also download German pack (~23 GB)
pnpm run init-dev --slp     # also download Spanish pack (~3.8 GB)
pnpm run init-dev --plp     # also download Polish pack (~800 MB)
pnpm run init-dev --win3x   # also download eXoWin3x box art (~2.3 GB)
pnpm run init-dev --scummvm # also download eXoScummVM box art + launch index (~4.8 GB)
pnpm run init-dev --iigs    # also download eXoAppleIIGS box art + launch metadata (~3.9 GB)
pnpm run init-dev --force   # regenerate thumbnails even if already present

pnpm tauri dev
```

`init-dev` chains `get-dosbox` + thumbnail generation. Each step is idempotent - already-downloaded files are skipped. When run interactively without pack flags it prompts whether to download LP metadata. `XODOSMetadata.zip` is only used for thumbnails - the game catalogue comes from the bundled `.xml.gz` files. Downloaded ZIPs are cached under `~/.exodium-dev/` (override with `XDO_DEV_DATA=/your/path`).

**Raise `CATALOG_VERSION` BEFORE running `pnpm run gen-db`, never after.**
`gen-db` writes the constant into the artefact, and `refresh_catalog` stamps an
installed DB with the ARTEFACT's value (deliberately - a stale bundled catalog
must not mark itself current). So regenerating twice under one number leaves
every machine that already took the first build stamped current and the newer
rows never arrive ("my fix does nothing"), while bumping without regenerating
afterwards makes every start refresh and re-stamp the old number - an endless
loop, visible as `Catalog refreshed vN -> vN+1` at every launch. Verify with
`sqlite3 metadata/exodium.db "SELECT value FROM config WHERE key='catalog_version'"`.
A dev machine stranded by the first case is unstuck by setting its own
`catalog_version` one lower and restarting.

**Before pushing Rust changes, run what CI runs:**

```bash
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

`cargo check` and `cargo test` are not enough - CI promotes every warning to an
error, so a lint that looks like harmless noise locally is a red pipeline. The
release workflow does NOT run clippy, so a green release does not mean a green
CI.

To download only the DOSBox binary (without thumbnails):
```bash
pnpm run get-dosbox
```

**Factory reset** (nukes the SQLite DB + extracted games but keeps the torrent data):
Use the "Factory Reset" button on the setup screen, or call the `factory_reset` command.

**Rebuilding thumbnails**: `scripts/gen_thumbnails.py` - takes `XODOSMetadata.zip`, `metadata/MS-DOS.xml.gz`, and an output dir. Called automatically by `init-dev.sh`.

## Current state (as of 2026-04-11)

### Working
- Full setup flow: data dir selection, all collections enabled, `setConfig("collections", ...)` written before `initDownloadManager()`
- Bundled metadata import (~7,600 games across eXoDOS + LPs)
- Torrent streaming with per-collection subdirectories
- Multi-language merged cards with language picker
- 3-state language badges (blue/amber/green)
- Download with live progress, synced across EN/DE cards via `stores/downloads.ts`
- Launch via `dosbox` command from extracted game dir
- LP games with commented-out autoexec (e.g. Das Amt) now launch correctly - `find_lp_launch` locates the real launcher via .bat / .com / .exe inspection
- "Download incomplete" false positive fixed - games whose bytes were received as a torrent piece side-effect of a neighboring download now correctly trigger file assembly instead of showing an error
- Uninstall with save-game backup to `!save/<shortcode>/`
- Restore saves on reinstall
- Auto-download of shared EN GameData when installing LP variants
- "My Games" tab: Favorites shelf + Installed shelf; populated immediately on download start
- Shortcode-keyed thumbnails (including PL via title backfill)
- Custom window with drag/resize/min/max/close
- Game detail side panel (`GameDetailPanel.tsx`) - download, launch, uninstall, language picker
- Jump bar: populated from backend `get_section_keys` for all sort modes (A–Z, genre, year, rating); clicking an unloaded letter triggers `fetchAllGames()` then scrolls
- Test suite: `pnpm test` / `pnpm run test:all` (vitest for frontend, `cargo test` for Rust)

### Notes on collection selection
There is no per-collection opt-in UI (the old `Intro.tsx` was removed in 0.14). `Setup.tsx` always enables all available collections. If per-collection opt-in is reinstated, the key invariant is: `setConfig("collections", ...)` must be called and awaited **before** `initDownloadManager()`.

### 9. Bundled DOSBox Staging (zero-dependency launch)

DOSBox Staging ships as a Tauri `externalBin` in `src-tauri/binaries/`. Platform binaries are named `dosbox-staging-<rust-triple>` (e.g. `dosbox-staging-aarch64-apple-darwin`) and are gitignored. `get-dosbox.sh` downloads the right build from the DOSBox Staging GitHub Releases.

`resolve_dosbox()` in `games.rs` resolves the binary path at launch time:
1. Production bundle: `app.path().resource_dir()/dosbox-staging`
2. Dev mode: first `dosbox-staging-*` found in `resource_dir/binaries/`
3. Fallback: `dosbox-staging` on system PATH

`metadata/dosbox.txt` maps game titles to eXoDOS emulator variants (`ece4230`, `staging0.81.1`, etc.). `generate_db.rs` reads this file and stores the variant slug in `games.dosbox_variant`. On WINDOWS, ece* variants run eXo's actual DOSBox ECE build, extracted on demand from the torrent's util.zip (nested EXTDOS.zip -> eXo/emulators/dosbox/ece4230/); the launch-time MIDI translation and glshader override are skipped for ECE (it understands the original keys natively). On macOS/Linux everything runs under DOSBox Staging (ECE has no cross-platform build) and the game detail panel shows an "experience may vary" note for ece-variant games, plus a printer-unavailable note for the 13 eXoDOS titles whose conf enables eXo's virtual printer (`game_printing_unavailable` - decided backend-side with launch_game's own engine selection, so it answers false on Windows once the ECE build is on disk; Staging is expected to gain printing upstream, branch `jn/printing`).

Variant distribution: ~63% classic `dosbox`, ~27% ECE4230, ~9% Staging - all handled by DOSBox Staging.

**The signed macOS sidecar needs `com.apple.security.cs.allow-jit`** (`src-tauri/Entitlements.plist`): without it the hardened runtime denies the dynamic core its code cache and Staging aborts as soon as a `core=auto` game enters protected mode, while notarization and `spctl` still pass.

**Shaders are TWO staged dirs, and the second one is silent when it is
missing.** `shaders/` carries the fallback Staging aborts without ("Error
setting fallback shaders"); `shader-presets/` carries the variants `crt-auto`
switches between, and without it every adaptive CRT mode logs "Cannot locate
shader preset" and drops to a plain shader. `get-dosbox.sh` stages both from
the release archive (`resources/shaders`, `resources/shader-presets`; inside
the macOS `.app` they sit under `Contents/Resources/`), `tauri.conf.json`
bundles them, and `ensure_dosbox_resources` copies each into DOSBox's own
config dir gated on a sentinel FILE. 0.83.0 renamed `glshaders` to `shaders` and split
the presets out; the config KEY `glshader` is still accepted as a deprecated
alias, so the launcher's fragments did not change.

**Keyboard layouts are TWO more staged dirs, and Staging ignores the key
eXo's confs spell.** `freedos-keyboard/` holds the layouts, `freedos-cpi/`
the code-page fonts a non-US layout needs - with the first alone KEYB
reports `us`, with neither "not loaded" (measured, 0.83.0, `keyb > file`
from a mounted dir). Both are staged and installed next to the shaders by
`ensure_dosbox_resources`; Windows gets them inside `dosbox-bin/resources/`
and ECE has them compiled in. The config key was renamed to
`keyboard_layout`, and unlike `glshader` the OLD spelling is logged as
"renamed" and then DROPPED: `keyboardlayout = gr` under Staging runs on
`auto` (host detection), so eXo's 337 `keyboardlayout=none` and the GLP's
167 `=gr` never reached Staging. The user's global `keyboard_layout`
(Settings → Game defaults, #49) is therefore written per engine by
`global_override_frag`: `keyboard_layout` for Staging, `keyboardlayout` for
ECE, with the classic two-letter codes both accept (`gr`, `sp`, `su`).

**Two global MIDI outputs, and the game's conf decides which one a launch
gets** (#51, `commands/midi.rs`). `midi_gm_output` (Standard · `fluidsynth` ·
`soundcanvas` · `port:<name>`) and `midi_mt32_output` (Standard ·
`port:<name>`) are appended to the same global override frag;
`conf_midi_device` reads the PATCHED conf's `[midi] mididevice` - `mt32`
means the game's own SETUP chose MT-32 patches, and sending those to a
General MIDI device (or GM music to a real MT-32) is the wrong instrument
set, so one output for everything was rejected.

**Standard General MIDI is FluidSynth off Windows** (`standard_is_fluidsynth`):
Staging's `port` (what eXo's `auto`/`default` and every keyless conf end on)
opens CoreMIDI even with no destination - measured on macOS 2026-10-25,
`MIDI: Opened device 'coremidi'` beside `MIXER /LISTMIDI` "No available
ports" - so eXo's GM setups played no music off Windows, where ECE and
Staging reach the GS Wavetable synth instead. Standard replaces only devices
that go to the host port (`routes_to_port`); a conf that names a synth keeps
it, because eXo's FluidSynth confs pick their own soundfont (Sigil2:
`AWE64_Gold_4MB_GM.sf2`). It needs a soundfont on disk (the user's, else
eXo's `eXo/mt32/SoundCanvas.sf2` from util.zip, 0.3 s to load); without one
nothing is written, because Staging answers a font-less `fluidsynth` with
`port` anyway. Choosing FluidSynth explicitly fetches util.zip with the next
game.

Spelling is per engine like the layout key: Staging `mididevice =
port|fluidsynth|soundcanvas` with `[mt32]` / `[fluidsynth]` / `[soundcanvas]`
sections, ECE the classic `win32` and dotted `mt32.romdir` /
`fluid.soundfont`, DOSBox-X (Win9x, whose confs all say `default`, so only
the GM output applies) the platform device `coremidi|alsa|win32`. Ports are
stored by NAME from `list_midi_outputs` (midir) - Staging matches a
substring, ALSA alone wants the numeric `client:port`, which `port_config`
resolves from the live listing at launch. ScummVM takes
`--music-driver=<driver>_<name>` (`coremidi_`, `alsa_<client name>`,
`windows_`) plus `--native-mt32` or `--enable-gs`. Sound Canvas is Staging's
Nuked SC-55 CLAP plugin, which the staged build does not ship, so the UI
hides that value (`SOUNDCANVAS_AVAILABLE`). `midi_rom_dir` is the user's own
folder in Staging's layout (`mt32-roms/`, `soundfonts/`, and
`soundcanvas-roms/` for the hidden Sound Canvas); it wins over eXo's files
for DOS and ScummVM alike, and it is resolved only after the DB lock is
released (`MidiConfig::resolve`), since it may sit on a share (§22). ROMs are
never bundled or downloaded. Nothing here has run against a real MIDI device
yet.

**A game's own sound menu switches the device at runtime, after the frag.**
eXo's launcher bats write `CONFIG -set "mididevice=mt32|fluidsynth|default"`
(optionally behind `if exist <X>.SEL`), so a chosen port lost to the first
menu pick. `redirect_bat_midi_menus` (games.rs, every DOS launch, all
platforms, bats up to three folders deep - AcesotD calls its menu from
`DYNAMIX\AODCD`) rewrites only the lines whose side has a port: `mt32` to the
MT-32 port, `fluidsynth`/`soundcanvas` to the GM port, `default` untouched.
Each becomes a block between `@REM exodium-midi: <eXo's line>` and
`@REM exodium-midi end`, the guard repeated and `midiconfig` set BEFORE
`mididevice` (every `[midi]` change restarts MIDI, measured). Every launch
restores all blocks to eXo's line first, then patches for the current ports,
so Standard runs eXo's bytes and patching twice equals once; byte-per-char
like `rewrite_bat_host_paths`, so a CP437 menu survives. A line with `<`, `>`
or `|` stays as it is - Staging redirects even on a REM line (measured), so
the marker could not carry it. The device is spelled per engine by
`port_settings`, shared with `dosbox_frag`.

**`resolve_engine` is the ONLY place that decides ECE vs Staging** - the
launcher picks the binary from it, the detail panel labels the engine from it,
and the printing and shader notes state their limitation from it. The answer
depends on three things the frontend cannot see (platform, whether the ECE
build has been extracted, and the per-game `engine` key), so every surface
asks rather than re-deriving; a panel promising ECE while Staging runs is
worse than no label.

`engine = staging` in a game's `game_config` forces the fallback. It exists
because **ECE has no shader pipeline**: `glshader` is Staging's, and eXo sets
it in 750 of its own configs - 675 on Staging variants, 16 on ece ones, whose
games get `output=openglnb` plus a scaler instead. So a CRT setting on an ECE
game is dropped at launch, not overridden, and the settings dialog says so
next to the disabled control. Per game and off by default: eXo picked ECE for
a reason, printing among them, and a global switch would move 2,000+ Windows
games onto an engine none of them were tested with.

### 10a. LP games launch via overlay mount (don't reintroduce heuristics-first)

LP (language-pack) games run the EN `dosbox.conf` VERBATIM against a
per-launch staging dir `eXo/.exodium_lp/<lang>_<shortcode>/` whose
`<shortcode>` entry is a symlink (junction on Windows) to the LP game dir.
`patch_dosbox_conf` rewrites `.\eXoDOS\` mount targets to the staging dir;
everything else - launch commands, imgmounts, multi-step autoexecs - is eXo's
authored config and passes through untouched. `lp_autoexec_compatible`
simulates the cd chain and verifies the launch command exists in the LP dir;
only when the LP variant restructured the game does the generated-autoexec
fallback (`find_lp_launch`, which itself prefers the EN autoexec's command)
kick in. History: heuristics-first produced launch-and-exit bugs (Cobra
Mission ES: bare root-level CM.EXE, no .bat - all heuristics missed it).

`lp_autoexec_compatible` reads `mount c <target>` when the target lies inside
the game's own directory, a subdirectory included (`.\eXoDOS\!german\dott\DOTT\`
- resolved as a path, never by comparing the leaf to the shortcode, which that
very conf fools): eXo's confs mount it and then `cd` into a subdirectory of it,
and treating that `cd` as relative to the staging root rejected every such
conf and fell back to the generated autoexec. Every other mount target (the
collection root, 1,570 confs) leaves the staging dir as the root. A BARE
token that resolves to no file is skipped, a missing `call x` / `x.bat` is
final (`names_a_file`, shared with `find_lp_launch`'s EN hint): eXo puts
emulator-internal commands (`ASPECT`, `MIXER`, `KEYB`) and its own utilities
(`kpush`, `mreset`) in front of the launcher in 60+ LP confs, and a check
that judged the first unknown line sent every one of them into the fallback.
The fallback itself carries the conf's `imgmount`/`mount <drive>` lines over,
AFTER `c:` (a guest-relative `.\cd\…` image only resolves on C:) - a CD game
started without its image exits at once, which is how a missed check looked
like "DOSBox opens and closes" (#47).

**A substituted host path must never keep a trailing separator, and must be
quoted when it carries a space.** Both rules exist because the rewrite turns a
short relative token into a long absolute one, and DOSBox treats the two
differently. It strips a trailing BACKSLASH before `stat()`ing a mount target
("Removing trailing backslash if not root dir so stat will succeed") - Windows
only, matching `\` alone, so our forward slash walks past it and the mount
fails: `mount c .\eXoDOS\` is how 1,570 eXoDOS configs (DOOM II, Relentless)
and 91 eXoWin3x ones are written, and every one of them opened the emulator
and closed it again within seconds, exit code 0, empty log. POSIX `stat`
accepts the trailing slash, which is why it was invisible on the dev machine
for a year. Confirmed at an ECE r4230 prompt by hand, the two mounts differing
in that one character: `Directory G:/…/eXo/eXoDOS/ doesn't exist.` versus
`Drive D is mounted as local directory`. The space rule is the same shape: eXo
leaves that argument unquoted because `.\eXoDOS\` has none, but `D:\My Games\…` does, and DOSBox
splits a command's arguments on whitespace. `on_mount_line` limits the added
quotes to `mount`/`imgmount` arguments - a config PROPERTY is read verbatim,
so quotes there would land inside the path.

**The same backslash rule reaches into the game's OWN bats.** eXo's
multi-disc `run.bat` (`@call run` from 1,778 eXoDOS confs) does its
`imgmount` with `.\eXoDOS\<code>\cd\…` - a host path relative to DOSBox's
cwd, and on POSIX a backslash is not a separator, so the mount fails and the
game reports no CD drive. `rewrite_bat_host_paths` rewrites those tokens to
`./`-relative forward-slash form before every launch, non-Windows only,
gated on the target existing under the working dir and byte-preserving (a
CP437 menu must survive). Relative on purpose: an absolute path breaks when
the data dir moves. The patched bat differs from the archive, so uninstall
files it under `!save` as user data - harmless, it is already patched.

**A failing DOSBox ECE run on Windows leaves NO diagnostic trace at all, and
no amount of log plumbing on our side changes that.** Our `dosbox-<id>.log`
stays empty, and eXo's build writes no `stdout.txt`/`stderr.txt` next to the
working directory either - measured in the field, the file simply is not
there, so that build is compiled with SDL 1.2's stdio redirect off (or as a
GUI-subsystem binary with nothing attached). ECE has no log-file option to
turn on. So do NOT read an empty log as "the emulator said nothing is wrong":
it says nothing at all. What DOES measure a suspected mount failure is running
`eXo/emulators/dosbox/<variant>/DOSBox.exe` by hand and typing the mount at
the Z:\ prompt - the error appears in the emulator window.

**Some localized variants are PATCHES, not games, and install the English
one as a dependency.** They hold only localized config and launcher files
(Alien Odyssey DE: `GAME.CFG` + `run.bat`, whose `call game` lives in the
English tree). eXo's own installer handles them by unpacking the ENGLISH
archive into the language folder and the localized one over it, gated on a
list it ships: `util/<lang>/multilanguage.txt`. That list is bundled as
`metadata/multilanguage_<lang>.txt` and is what `commands::lp_overlay` reads,
keyed on the launcher bat's name (eXo's `%GameName%`, the leaf of
`application_path`). Do NOT go back to guessing by archive size: measured
against eXo's answer, a size rule found 67 of 228 Spanish cases and 70 of 92
German ones, and a ratio without an absolute cap also invented 57 false ones
(German King's Quest VI, 24.9 MB of floppy release against a 710 MB English
CD, reads as 3%). The size rule survives only as the fallback for a pack
with no bundled list, because it invents nothing. `games.download_size` is
useless for this either way: it is archive plus the shared English
GameData (§6).
The displayed download size follows what the click would ACTUALLY fetch:
the English archive is added only while its game directory is absent, so an
overlay variant costs the patch alone once the base is installed (Alien
Odyssey DE: 17.9 MB instead of 476 MB), and `requires_base` - the note that
announces the extra download - is set in exactly that case too.

The English row is then queued as its own library entry
(`dependency-download-started`, so the frontend tracks it - the poll is what
extracts), and the extraction copies the English tree into the LP directory
before unpacking the patch over it, reflinked where the filesystem allows
(`clonefile`, `FICLONE`). The copy must be real and writable: the staging
dir is rebuilt per launch, so a symlink farm would drop every savegame the
game writes into it, and hardlinks would write them into the English
install instead. `reset_game_data` lays the same tree down again - without
it a reset leaves the two-file patch directory marked installed - and both
paths hold the BASE row's `game_op_lock` as well as their own, or an
uninstall of the English game races the copy. Both gate on `base_ready`,
which is `installed` AND the directory: the directory alone exists from the
extractor's first file, and copying then yields a truncated tree (measured
in the field: a 558 MB CD image copied at 43 MB, the game booted black).

The relationship is DERIVED, never stored (`base_for` / `dependents_of`): up
to three translations share one base, so a column on either row could not
hold it. The English base is never removed automatically - `installed_with`
puts it in the panel instead, and the grid's context menu now removes every
installed row of a merged card (`performGroupUninstall`) rather than only the
row that happens to back it, which is why uninstalling from the grid could
leave the translation behind.

### 10. The manifest, and why there is no catalogue update check

`manifest.json` (tracked in git) carries the SHA1 `torrent_infohash` per
collection and the content-pack definitions (`load_manifest` in `updates.rs`,
read by `content_packs.rs`). In dev it is read from the repo, in production
from `resource_dir`; the HTTP fetch from `manifest_url` is still a TODO.

`init_download_manager` stores each collection's infohash in `config` under
`<col_id>_infohash`, **write-if-absent**. Nothing reads it today. Keep writing
it anyway: it records which torrent an install was built against, and once a
newer torrent ships with an app update the old baseline is unrecoverable.

There WAS a `check_for_updates` command comparing those hashes; it was removed
in 0.10.0, because detection without a migration only advised a Factory Reset
(favorites, playlists, install state, per-game settings and play history).
The migration exists now: `refresh_catalog` replaces the catalogue columns of
an installed DB from the bundled one at startup (`CATALOG_VERSION`), matching
rows on `application_path` (shortcodes repeat across packs, §1) and updating
them in place, so ids, `game_config`, playlists and install state stay valid.
A row the catalogue lost is deleted when the user never touched it, otherwise
kept without its torrent indices - an index points into a torrent layout that
has since changed. There is still no in-app notification: the app only learns
of a new torrent from the release that bundles it. What notices upstream is
`scripts/torrent_watch.py`, run weekly by `.github/workflows/torrent-watch.yml`:
it compares the torrents retro-exo.com publishes with `torrents/*.torrent`
and opens one issue on a rebuilt or unknown torrent
(`scripts/torrent_watch_seen.json` lists the ones decided against). A watch
that cannot look reports that too, never a silent pass. Fetching
`manifest_url` stays unbuilt: it is redundant with the app release that
carries the new torrent. See issue #18.

**Publishing a content pack** (`gh release create content-vN … --latest=false`):

- **`--latest=false` is mandatory.** The updater fetches
  `releases/latest/download/latest.json` (`tauri.conf.json:37`). A content
  release carries no `latest.json`, so letting it become "latest" 404s the
  update check for every user. `content-v3` escaped this only because it
  predates the app releases that followed it.
- **Publish the content release BEFORE the app version that references it.**
  `manifest.json` ships inside the app, so a user only learns a new URL by
  updating; if the app lands first, its Settings offer a download that 404s.
- The uploaded file must be the exact one whose SHA-256 is in the manifest -
  re-running `tar` changes mtimes and therefore the hash, and the installer
  verifies it.
- **`install_path` names the EXACT directory and must be UNIQUE per pack**
  (`content/posters/eXoWin9x`, `content/metadata/eXoWin9x`,
  `content/emulators/dosbox-x`). The installer `remove_dir_all`s that path
  before renaming staging onto it, so a path shared between packs deletes its
  siblings' content on every install. All three poster packs used to point at
  a bare `content/posters`, and installing the Win9x pack duly wiped eXoDOS's
  396 MB and eXoWin3x's 66 MB while the ledger went on reporting them
  installed. The uniqueness is now a test
  (`manifest_install_paths_are_unique`); the wrapper dir inside a tarball must
  repeat the path's LAST segment (`dosbox-x/`, not the collection) for
  `unwrapped_source`'s name check.
- **Platform-specific packs** carry a `platforms` map
  (`{"darwin-aarch64": {url, sha256, size_bytes}, "linux-x86_64": …}` - same
  tokens as gen_latest_json.py) and placeholder top-level url/sha/size.
  `ContentPackInfo::for_current_platform` substitutes the running platform's
  source at the three boundaries (`list_content_packs`,
  `install_content_pack`, `adopt_packs_on_disk`); a platform without an entry
  never sees the pack, which is how Windows never sees the emulator packs. A
  pack WITHOUT the map behaves exactly as before.
- Archive shape is normalized, not enforced: `unwrapped_source` strips a lone
  top-level directory **iff it repeats the target's own name**, so
  `posters-eXoDOS-v5` (wraps everything in `eXoDOS/`) and
  `posters-eXoWin9x-v1` (tarred from inside, entries are `./<hash>.jpg`) both
  land correctly. Prefer the wrapped shape for new packs; a mis-packed one is
  no longer worth a republish. Two details are load-bearing: the NAME check
  (plain "one top-level directory" would swallow a metadata pack whose payload
  is just `Images/`), and skipping `is_os_metadata` entries. Every tarball was
  rolled on a Mac and its FIRST member is `._<collection>`, the AppleDouble
  sidecar for the wrapper itself - `tar tzf` hides it (bsdtar folds it back
  into xattrs) but the `tar` crate writes it as a file, so staging holds two
  entries and the wrapper goes unrecognised. That shipped once and installed
  every pack to `content/posters/<col>/<col>/`, where `get_poster_dir` finds a
  directory, reports Tier 1, and every cover 404s back to the blurry preview.

**Updating a pack whose content grew** (`version` up, `min_compatible_version`
left alone): installs stay put and Settings offers an "Update" button. Only
raise `min_compatible_version` when the pack's LAYOUT changed - that is the one
switch that makes `cleanup_stale_content_packs` delete a user's copy on the next
start, which is what the v0.2 shortcode-keyed posters needed and nothing since.
Torrent-sourced packs (`torrent_file_path`) are incremental, so this only really
bites the HTTP-hosted poster packs, which are whole-file downloads.

`list_content_packs` reconciles the ledger with the disk in BOTH directions:
a pack whose directory is gone is dropped from the ledger, or Settings shows
"Remove" for files that do not exist and offers no way back to a working
install. It also **adopts packs it finds on disk**: `factory_reset`
clears the whole config table - including the `content_packs` ledger - while
keeping `content/` unless the user asked for their game data to go. Without
adoption those kept packs came back as "not installed" and Settings offered a
30 GB re-download of files already present.

**Discovery**: content packs live in Settings, where nobody looks, and the
welcome modal fires once at first run for eXoDOS only. `PackHintBanner` closes
that gap above the Browse grid, and its trigger is what the grid is ACTUALLY
rendering - `posterDirForCollection(collection)` empty means Tier 0, which is
the only state worth a nudge. Not "is a pack downloadable": a language pack has
no poster pack of its own but resolves to eXoDOS's via `asset_fallback`, so its
covers are already sharp and offering it a 4.1 GB metadata pack was noise. It
reads `packsByCollection()` from the store rather than fetching per collection,
or it lands a frame after the grid and shifts it down. Dismissal is per
collection in the `pack_hint_dismissed` config key and sticks for both answers -
a hint that only goes quiet when accepted is not a hint.

### 11. Network mode and opt-in seeding

Two config keys, both answered during setup and changeable in Settings → Network:

- `network_mode` = `live` (default when unset) | `offline`. Offline means **no
  librqbit session is ever created**: `init_download_manager` extracts the
  bundled emulator configs and returns early, and `setup_from_local` parses the
  bundled `.torrent` files into `TorrentIndex` values for index matching but
  builds no managers. Exodium becomes a launcher for what is already on disk.
  Offline is only offered on the *import* route in setup - a from-scratch
  install has nothing to launch. Switching modes at runtime just writes the key
  and calls `init_download_manager` again; going offline drops every manager,
  which releases the last `Arc` to the session and stops all traffic.
- `seeding_enabled` = only an explicit `"1"` enables uploading. Distributing
  copyrighted game data is a legal risk in some jurisdictions, so it must never
  start without the user having seen the question (issue #1). The setup
  checkbox is pre-checked but shown with its implications, so consent is
  informed rather than silent. `apply_seeding_preference` treats anything but
  `"1"` as off.

  Pre-existing installs have no key and used to seed anyway, so their wish is
  unknown - `needsSeedingConsent` (`stores/seeding.ts`) detects that and
  `SeedingConsentDialog` asks them the same question once, rather than
  guessing. Do not turn this back into a silent flip in either direction: "keep
  seeding" keeps distributing files nobody agreed to distribute, "force off"
  takes away something they may have been happy to give. Because unset already
  reads as off, nothing uploads while the dialog is open, and offline installs
  are not asked at all (nothing uploads there either) - they get the question
  when they first switch to online.

Seeding and the user's speed limits write the SAME librqbit knob
(`ratelimits.set_upload_bps`), so they must never be applied separately -
`torrent::manager::apply_session_limits` is the only place that computes the
effective caps, and seeding-off (1 KB/s) always wins over a user limit. Both
callers go through it: `DownloadManager::apply_limits` for a running session,
`apply_transfer_preferences` for a freshly created one (a new session starts
unlimited). A second copy of that rule drifts from the first - it already did
once.

**A cap below 16 KB/s is no download at all, so user limits are raised to
it** (`MIN_LIMIT_BPS`, `user_limit_bps`; the Settings fields clamp to 16 too).
librqbit's limiter is `Quota::per_second(bps)` with a burst equal to the
rate: a 16 KiB block request above it fails outright, the error ends the peer
task, and every peer drops - which reads as "no peers", not as "slow". The
dropped peers stay in backoff after the limit is lifted; only a restart
brings them back. Seeding-off stays at 1 KB/s on purpose: by the same
mechanism that is zero upload, and raising it would start real uploads.

Rates for the top-bar badge come from `get_transfer_stats` →
`Session::stats_snapshot()`, which is session-wide. Do NOT sum per-torrent
stats for this: all four collections share one session, `handle.stats()` copies
a 15,000-entry file-progress vector plus a path String per selected file, and a
peer serving two collections would be counted twice. Per-manager `status()` is
only asked whether its torrent is live.

**librqbit is a fork (`[patch.crates-io]` in `Cargo.toml`, four commits on
`feat/lazy-file-open`), and the fork is permanent.** The first two commits
are fixes upstream has since merged: a lock order (9.0.0-rc.0 had
`update_only_files` hold the torrent's state write lock while it walked the
peer DashMap, whereas every peer task holds its DashMap shard and then takes
the state lock - a peer dying during a game download deadlocked both, and
since those are parking_lot locks taken on tokio workers, EVERY async command
hung: the Lesesaal showed it as "Preparing…" with nothing in the log, measured
with `sample`, `docs/DECISIONS.md` 2026-09-20) and the Windows sparse marking
(§21). The other two are the lazy file open below, which upstream will not
take - so the pin can never drop to a plain crates.io version, and a move to
a newer upstream means rebasing the fork and re-measuring on all three
platforms.

**The fork also opens torrent files lazily, and that one will not come from
upstream.** Stock `FilesystemStorage::init` opens every file of a torrent
read/write and keeps the handle: 14,011 fds for eXoDOS before the first byte,
which `raise_fd_limit` cannot buy on a Mac whose `kern.maxfilesperproc` is
10240 (#48, measured in the field - the add failed with "error opening … in
read/write mode" on a different zip each time). The maintainer calls one fd
per file "by design" (rqbit issue 520), so the fork's `FilePool` is ours to
keep: files are still CREATED in `init` (placeholders and
`cleanup_placeholder_files` depend on that), the handle is opened on first
access, and one process-wide pool closes the oldest idle handles at a quarter
of the soft limit (64..2048). A quarter, not half: when the torrents go live
the peer sockets burst to ~250 within a second, and under a 512 hard limit
the eXoDOS initial check ran out of fds at the `.bitv` with half (measured
2026-10-11, `docs/DECISIONS.md`). `raise_fd_limit` stays as headroom and
logs its result from `setup`, after the logger exists - before, the warning
it wrote went nowhere.

**Offline means no network at all, not "no torrent".** Everything that reaches
out has to check `is_offline` / `isOffline()`: game downloads, preview videos,
content packs (including HTTP-sourced ones), the first-run pack offer, and both
update checks. The distinction is the promise made to the user, not the
protocol - fetching a 380 MB poster pack over HTTPS while the badge says
"Offline" is exactly the bug this rule prevents.

The invariant from `collections` applies here too: **both keys must be written
before `initDownloadManager()`**, because Rust reads them there to decide
whether to start a session at all. Frontend gating lives in
`stores/network.ts` (`isOffline()`), used by `GameDetailPanel` and `GameCard`
to hide download affordances; `download_game` and torrent-sourced content-pack
installs also fail with an explicit offline message rather than a missing-manager one.

### 12. The detail panel is scoped to ONE variant

`GameDetailPanel` renders exactly one row at a time. For merged multi-language
cards a chip switcher (`variant-switcher`) picks which one, and *everything*
follows the selection: play/download/uninstall/settings target it, and the
description, manual and screenshots are loaded for it. Single-language games
are the same code path with one row - do not reintroduce a separate
multi-language branch, which is how the Manual and Settings buttons ended up
existing only for single-language games.

The GRID is the opposite: its context menu removes "the game", so uninstall
there takes every installed row of the merged card
(`performGroupUninstall`) and is gated on the GROUP's state, read from
`available_languages` - the card is backed by the English row, which for a
German-only install is the one version not installed, and gating on it hid
the entry entirely. Reset and Settings stay on the backing row: both act on
exactly one variant.

Catalogue coverage drives the fallbacks: LP rows carry a title and little else
(own description: GLP 98/648, PLP 0/238, SLP 0/642; own manual: GLP 56/648).
So `field()` falls back to the EN row per field, `descriptionSource()` falls
back to EN text with a visible "English description - no German text" note, and
the Manual button appends the language of the manual it will actually open.

Layout: the panel is an overlay on the right edge, `clamp(380px, 40vw, 560px)`
wide until the handle on its left edge is dragged. The width is stored as a
FRACTION of the window (`detail_panel_width`, `stores/detailPanel.ts`) and
applied through `--detail-panel-w`, clamped to 380px and to the window minus
the grid's 240px, snapping at 1/3, 1/2 and 2/3 (`detailPanelLayout.ts`, pure,
tested); a double-click on the handle clears the key and the CSS default is
back. A pixel value would read wrong on the next display or window size.
`detail_panel_fullscreen` puts the panel between the title bar
(`--titlebar-h`) and the player bar and switches the SAME nodes into a
two-column grid (`.is-fullscreen .game-detail-layout`: hero over the gallery grid on the left,
`.game-detail-body` with title, notes, chips, actions and text on the right).
Both are a variable and a class, never a remount - the gallery-identity guard
below covers the toggle too. Escape peels one layer at a time: lightbox or
manual, the actions menu, fullscreen, then the panel. The text column is
never narrower than the 380px panel minimum, fullscreen included, so the
field grid keeps its two columns and its viewport breakpoint; the
description is capped at `75ch`. Never give the flexible middle region `min-height: 0`
again - that let the flex solver collapse the description to an invisible 0px
and clip the gallery.

**A wide tier from 760px of panel width needs two wrappers**, because a
container cannot restyle itself from its own query: `.game-detail-frame` is
the `detail-panel` size container, `.game-detail-layout` the element that the
wide tier and fullscreen turn into a grid. The tier (drag only - the default
is at most 560px - and never in fullscreen; a stylesheet test holds both)
puts the cover beside the title block (`.game-detail-head`) and Information,
theme and "Covered in" (`.game-detail-side`) beside the description; both are
`display: contents` below it, so the narrow layout is unchanged. Size
containment makes the frame the containing block for fixed descendants, so
nothing fixed may live inside the panel - every overlay is a portaled
sibling. vitest blanks CSS imports (`?raw` too), so stylesheet tests read
`main.css` from disk.

**Closing animates, so the panel stays mounted for 200ms.** The exported
`GameDetailPanel` keeps the last game in a memo for `CLOSE_MS` (a timer, not
`animationend`) while the view slides out, or fades in fullscreen; a panel
opened in fullscreen fades in (`enters-zoom`, captured at open, so a toggle
replays nothing). Any open cancels the exit, the same game included.
Everything the unmount used to stop is stopped at the moment of closing:
`clearPreview`, the video-fetch and theme beats, the auto-requested theme;
Escape, backdrop and ✕ are guarded and `pointer-events: none` lets clicks
reach the grid. Reduced motion unmounts at once.

**Every effect in the panel keys on an id, never on `props.game`** - the grid
hands over a fresh object for the same row on every library refresh, and an
effect that hangs on the object reloads the media and takes the screenshot
strip down with it. Four fixes each moved one trigger onto an id without
leaving a guard behind; `keeps the same gallery elements when the library
refreshes the row` (`GameDetailPanel.test.tsx`) is that guard - it asserts
NODE IDENTITY, because a remounted strip decodes its images again.

**What moves the gallery is the PANEL's height, not the panel's content.**
The strip is the panel's last child, below `.game-detail-body`, whose
`.game-detail-scroll` is `flex: 1` with a `min-height: 120px` floor, so
content growing inside that region (the "On disk" row landing late, a note,
the articles block) only makes it scroll.
Anything that changes the panel's own height drags the strip instead - which
is how the player bar's 56 px (`body.has-player`) became a visible flicker
when a theme probe opened and closed it (§14, DECISIONS 2026-09-20). Measure
such a report against the panel box before suspecting a re-render.

### 13. Image performance: cache on disk, load ahead of the viewport

The metadata pack is 36k images / 5.0 GB (avg 145 KB, max 18.6 MB) rendered in
a 64x48 strip, so `scan_game_metadata` downscales each to 160 px once into
`<data_dir>/content/thumbcache/` and returns them as `GameMetadata.thumbnails`
(same order as `images`; falls back to the full path when a file can't be
decoded). The strip renders thumbnails, the lightbox keeps the originals. Cache
keys hash path + size + mtime, so a re-downloaded pack misses rather than
serving stale art, and the dir sits under `content/` which `factory_reset`
already deletes. Measured: one game's gallery 2.7 MB -> 39 KB.

Variant lookups go through `stores/variants.ts`, a shortcode-keyed promise
cache invalidated on `lastGameLibraryChange`. Every multi-language card asks
for its group from an effect, so rendering the whole catalogue used to burst
~734 `get_game_variants` calls. Pass `force` after an uninstall - install state
is baked into the cached rows.

The gallery cache is pruned at startup (`prune_gallery_cache`, 250 MB cap,
oldest first) since nothing else ever deletes from it, and thumbnails for one
game are generated across up to 4 threads - the first open of a game can mean
decoding a dozen multi-megabyte PNGs.

Covers use `nearViewport.ts` (one shared IntersectionObserver, 1200px margin),
not `loading="lazy"` - lazy starts fetching too late and pop-in was the result.
Keep the CSS rule that gives a card without `.game-card-thumb` `aspect-ratio:
3/4`: without it, unloaded cards collapse, the grid shrinks, and every card
lands inside the observer margin at once.

**Covers come in two tiers, and the grid reads only those two.** Tier 0 is
bundled (`resources/previews/<collection>/`), Tier 1 is the downloadable poster
pack (`content/posters/<collection>/`); both are `<thumbnail_key>.jpg`, and
`thumbnailCandidates` renders Tier 1 first with an `<img onError>` fallback to
Tier 0. The metadata pack is NEITHER - it holds title-named originals for the
detail-panel gallery.

Tier 0 is **120 px Q55**, not the 80 px it shipped as: the grid tile is 165 px,
so 80 px was a 2x upscale that turned every subtitle into texture (4x on
Retina). 120 px costs ~19 MB across all collections; 160 px would cost ~49 MB
for a difference only visible next to the 400 px art. The detail-panel hero
renders 380-560 px wide, so it needs Tier 1 regardless - that hero is the
reason the poster pack exists at all.

`scripts/gen_previews.py` rebuilds Tier 0 from `thumbnails/<collection>/`
without touching a metadata ZIP. Use it rather than re-running
`gen_thumbnails.py`: `thumbnails/eXoDOS` is filled by FOUR passes (eXoDOS plus
GLP/SLP/PLP, see `init-dev.sh`), so re-running only the first leaves 545 covers
without a preview, and the LP zips are 25 GB.

Two rejected alternatives, so they don't get re-proposed: deriving Tier 1
locally from an installed metadata pack only helps the few who already
downloaded 2.3 GB, and fetching single covers out of the torrent's metadata zip
costs one 8 MB piece per 221 KB image (factor 37) - `zip_range` makes that
work for 30-60 MB videos, not for cover art.

### 14. Preview videos come out of the GameData archive by seeking

eXoDOS keeps each game's extras in `Content/GameData/eXoDOS/<Title>.zip` (6,334
archives, 120 GB, up to 1.1 GB each) and files the preview as
`Videos/MS-DOS/<Title>.mp4` - though one sampled archive kept its trailer under
the game's own `Extras/`, so `find_video` accepts any playable file and only
prefers `Videos/`, capped at 64 MB for the fallback.

`torrent::zip_range` reads such an archive without downloading it: the central
directory sits at the END of a zip, and entries are independently decodable, so
it reads the tail, then seeks to the video's offset. Over librqbit's
`FileStream` (`DownloadManager::stream_file`, `AsyncRead + AsyncSeek`) those
seeks become piece requests - measured: 27 MB fetched from a 1163 MB archive.
`stream_file` adds the torrent with an EMPTY selection when needed; selecting
the file would download all of it.

`zip_range` reads zip64 (the media pack's 36 GB archives) and, through
`OffsetReader`, a STORED zip inside a zip - the shape of that pack's album
archives; `examples/media_pack_spike.rs` measures it against the live torrent.

Three things are easy to get wrong here:
- **Every localized row has a NULL `gamedata_torrent_index`** (DE 484/484, ES
  413/413, PL 56/56) - extras live in the English archive only, so
  `start_game_video` falls back to the EN sibling by shortcode, scoped to the
  row's own pack family (§1) - eXoWin3x has no GameData at all, and an
  unscoped lookup handed its games the DOS archive of a same-coded game.
- **A stream waits for pieces forever.** Both reads have deadlines (45 s for
  the index, 300 s for the video); without them one unseeded archive holds a
  fetch slot for the whole session.
- **The catalogue's `MissingVideo` is unusable** for skipping work: it said
  "true" for 15 of 17 sampled games that do have one. A completed read that
  found nothing writes a `.novideo` marker instead, so the question costs one
  piece per archive, ever.

Fetching is a background job (`VideoState`, poll `get_video_status`) because a
cold torrent takes a minute; the panel starts one on open, keeps it running
when it closes, and caps concurrency at three (each stream has its own 32 MB
lookahead and they compete for peers).

**The theme track comes out of the same archive by the same road.** About
half the eXoDOS games file one track under `Music/MS-DOS/<Title>.mp3` (or
`.ogg`; a few tracker modules the webview cannot play are not offered). The
pipeline in `media.rs` is parameterised by `MediaKind {Video, Music}` - only
the finder (`find_music`), the cache dir (`content/musiccache/`), the marker
(`.nomusic`) and the file naming differ; `MusicState` is a second job map.
A music cache file KEEPS its real extension (ServeFile derives the
Content-Type from it), so the cache lookup is by stem. The catalogue hint
`music_file` (from LaunchBox `MusicPath`/`MissingMusic`, nulled where no
GameData archive exists - Win3x says `MissingMusic=false` 1,120 times and
ships nothing) only feeds the shuffle candidates and the "is this playable"
pre-check; the archive has the last word, and the panel probes regardless.
The three fetch slots are shared between videos and music in
`stores/mediaQueue.ts` (foreground video > wanted track > everything else).
The player (`stores/music.ts`, `NowPlayingBar`) yields to an unmuted preview
and to a running game via pause reasons; `game-exited` (emitted from the
emulator reap task) withdraws the game's. Those reasons are a LEVEL, not an
edge - `pauseFor` records one whether or not anything was audible at the
time, so a track loaded while a trailer or an emulator is running stays quiet
until the reason is withdrawn; "a game launched into silence starts nothing
on exit" is `userPaused` doing that work, not the reason set. The
collection-wide shuffle only ever starts from a click, and offline it refuses
to start at all - `advance` stops the auto-walk there too, because a backend
without a torrent session answers every pick instantly. That answer is phase
`none` carrying `OFFLINE_TOKEN` in `error`, and a "none" with a non-null
error is PROVISIONAL: neither store caches it as "this game has no
music/video" (music.ts `put`, videos.ts `put`), or one offline visit would
blacklist the game for the rest of the session. A queue that walks past
`AUTO_SKIP_MAX` duds in a row stops instead of asking the backend forever.

**The hero preview has ONE `<video>` element and one owner,
`stores/heroVideo.ts`.** The panel mounts the element for its lifetime and
never sets `src` itself; the controller does (`showPreview`/`clearPreview`),
and every transition first cancels the previous one - timer, play sequence,
source. A `<video>` inside a `<Show>` is the bug this replaces: an element
removed while its `play()` was still pending kept playing detached (audible,
invisible, unreachable), and the stale ref plus the old promise's handlers
wrote into the next game's state. The "video" pause reason is claimed and
released there only, on scheduling an unmuted start (not on the first frame),
so the theme cannot start inside the cover beat. Its public transitions run
under `untrack`: they are called from effects and write the very signals they
read, which otherwise makes the caller re-run itself. A preview that becomes
ready while a game runs (`runningGameIds`) loads but stays paused on the
cover: `stopForGame` at launch only reaches what is already scheduled, and a
trailer still fetching then started with sound over the game. A backend `timed out`
(no peers yet, §14 deadlines) gets one automatic second try per game and
session in both media stores; the pill names it as such.

**Browse is the jukebox; there is no music tab and no music collection.**
Every track belongs to a game, so a second list over the same rows would be
a duplicate, and a pseudo-collection would inherit every `COLLECTION_MAP`
projection (§15). Instead the toolbar's "With theme" chip (`with_music`
filter - its OWN EXISTS over the group, not a variant condition, because the
hint sits on the EN row while a collection filter matches the LP row; the two
combined used to empty the GLP shelf) flips the session into list view
without touching `view_mode`, and `GameRow` carries a ▶. Playback started
there runs in mode `list`: the LIVE Browse list is the queue, ⏭ walks it in
the current sort, the end of a loaded page triggers `fetchMoreGames`, the end
of the list stops. `music_cache_index` (one `read_dir` of `musiccache/`,
stems split at the LAST underscore since collection ids contain `_`) tells the
rows which tracks are cached or known-missing, and `put()` keeps those sets
live so a dud row loses its ▶ without a reload. Opening the detail panel
leaves list mode - `playTheme` is theme mode by definition.

**Linux playback runs through WebKit's GStreamer, and WHICH GStreamer differs
by package.** The .deb/.rpm use the distro's WebKit, so the distro's plugins
apply and the packages declare them as dependencies. The AppImage bundles
WebKit, and linuxdeploy walks the GStreamer CORE in as its dependency - a core
that only loads plugins built against it (measured on Arch: bundled 1.20 core,
host 1.28 plugins, symbol gap in both directions - videos fetch fine and play
nothing, silently). `bundleMediaFramework` therefore bundles the build
runner's plugins next to that core (CI installs them), and
`video_playback_supported` answers from the bundle when APPDIR carries a core,
from the host otherwise. Don't strip `libgst*` from the AppImage instead: the
host's core needs the host's glib, and the bundle's older glib shadows it
(measured: `g_once_init_leave_pointer` unresolved, app aborts at startup).

**Linux serves the video over a localhost HTTP server (`media_url`, WebKitGTK
cannot play media through the asset protocol), so `http://127.0.0.1:*` must
stay in the `media-src` of both CSPs in `tauri.conf.json` - 0.12.0 shipped the
server without that entry and every preview was blocked into a silent black
frame.**

**WebKitGTK's no-DMABUF path presents no video frames at all.** Measured
2026-09-08 (host WebKitGTK 2.52.6, Xvfb, same cached H.264 file, A/B): with
`WEBKIT_DISABLE_DMABUF_RENDERER=1` the element plays - `play()` resolves,
`currentTime` advances, readyState 4 - but `requestVideoFrameCallback` fires
ZERO times in 2 s; without the flag, 60-120 frames. So a "playing" video on
that path is a frozen cover, with no error for the instrumentation to name.
The `pnpm tauri` script used to force that flag on every dev run (an
initial-commit relic that predates §17) - removed the same day; dev now takes
`choose_render_path` like production. Note what remains: §17's X11+NVIDIA arm
still chooses disable_dmabuf, so previews on that combination paint nothing -
if that setup ever matters, `video_playback_supported` is the place to say no.

**On NVIDIA, WebKit's DMABuf VIDEO sink is the broken piece - startup
disables it, and the canvas mirror is the second line.** Measured 2026-09-08
on the reference box: with the zero-copy sink active, the screen shows green
frames and `drawImage` returns real pixels only for the first moments, then
nothing (transparent) - decoder innocent (gst-launch with `nvh264dec`
produces a perfect frame; demoting it changes nothing, it is the sink).
`WEBKIT_GST_DMABUF_SINK_DISABLED=1` (found via `strings` on libwebkit2gtk)
makes WebKit fall back to its GL sink and EVERYTHING is correct again -
screen, rVFC, readback. Startup sets it next to the other render-path vars,
NVIDIA-only and respecting an already-set value: on Mesa the zero-copy sink
is the fast path and works. `videoCanvas.ts` additionally mirrors the
element into a canvas twin on exactly the same stacks
(`video_mirror_needed`, backend-answered; hero cover-fit, lightbox
contain-fit without native controls - a click on the mirror toggles
playback; the element keeps opacity 0.02, NEAR-zero so nothing suspends an
"invisible" video, and stays the audio source, clock and click target). The
mirror must never widen beyond that predicate: where the sink works,
readback is not guaranteed, and the mirror would break a healthy platform.
The media server sends CORS `*` (tokens are the guard), so canvases may read
frames back.

**Env A/B tests through `pnpm tauri dev` are VOID: the chain drops inline
env vars before they reach the app.** Measured: `WEBKIT_GST_...=1 pnpm tauri
dev` starts an exodium whose `/proc/<pid>/environ` does not contain the
variable, while plain `cargo run` (vite started separately) delivers it into
the app AND its WebProcess. An entire afternoon of "the switch changed
nothing" results came from this. Always verify with
`tr '\0' '\n' < /proc/$(pgrep -x exodium)/environ | grep <VAR>` before
trusting any env experiment - and remember `pkill -f "tauri dev"` kills the
wrapper, not the app: the window survives reparented to systemd, and the
user keeps testing yesterday's binary.

**A media fetch's % must come from the session, not the reader.** The stream's
`read_exact` parks on a whole 8 MB piece, so the chunk callback is silent for
most of the wait - measured: 53 s of "fetching" at 0.000, then ready. The
fetch task therefore runs a 1 Hz ticker publishing the archive's
`file_progress` growth (capped at 0.99; only the completed read finishes the
bar). §11's "don't poll per-torrent stats" is about the badge summing all
torrents, not this bounded per-fetch poll.

### 15. eXoWin3x is the first non-DOS collection

1,138 Windows 3.x games, 345.8 GB. Structurally the same pack shape as eXoDOS -
flat title-named zips at `eXo/eXoWin3x/<Title (Year)>.zip`, each with the
shortcode as its top-level directory, configs under `!win3x/<shortcode>/` - so
it is a `CollectionDef` entry and needs no path or emulator dispatch of its own.
What differs:

- **Its own `inner_folder`.** The torrent's internal name is `eXoWin3x`, so it
  writes to `<data_dir>/eXoWin3x/` and cannot collide with the four eXoDOS
  torrents. It is the first collection where `inner_folder != "eXoDOS"`.
- **Platform `Windows 3x`, not `MS-DOS`.** Names the media subtrees
  (`Images/Windows 3x/`, `Manuals/Windows 3x/`), so `CollectionDef.platform`
  drives `scan_game_metadata` and `gen_thumbnails.py --platform`. The XML lives
  at `xml/Windows 3x.xml` inside `XOWin3xMetadata.zip`, NOT under `xml/all/`.
- **No `Content/GameData`, no `Videos/` anywhere.** No preview videos exist for
  this pack; §14's machinery has nothing to fetch. Manuals (232 of 1,138) ship
  inside the metadata content pack instead.
- **Median game is 237 MB** versus 0.4 MB for eXoDOS. Every install is a real
  download - the "click and play in 20 seconds" story does not hold here.
- **Emulator variants come from `metadata/dosbox3x.txt`**, generated from the
  per-game launcher bats (`.\dosbox\<variant>\dosbox.exe`): ece 1096, svn 30,
  **x 11** (DOSBox-X, which we do not bundle), svn_2 1. Variant matching is
  scoped per family in `generate_db.rs` - eXoDOS and eXoWin3x share 100+ titles
  (Myst, SimCity, Civilization) and an unscoped title match gave Win3x games the
  DOS build's variant. No config imgmounts a VHD; 512 use `.cue`, 223 `.iso`.
- **Games boot Windows 3.x and launch through `win runexit <prog>`**, which
  Program Manager resolves over the DOS PATH the autoexec sets
  (`path=C:\;z:\;c:\windows\`; `RUNEXIT.EXE` ships in each game's root). That
  line is GUEST text. `patch_dosbox_conf` therefore rewrites only `.\`-relative
  HOST paths (`rewrite_host_paths`), never the whole file - the old blanket
  `replace('\\', "/")` turned the PATH into `C:/;z:/;c:/windows/`, which DOS
  does not resolve, and 1,122 of 1,138 games stopped at "Cannot find file
  'runexit'". It silently hit ~50 eXoDOS games with `path=`/`set` lines too.
  Regression test: `patch_dosbox_conf_keeps_guest_dos_paths`.
- **Two catalogue quirks** handled at import: a pack sentinel row (title
  `eXoWin3x`, `!`-prefixed SortTitle, no paths - dropped by `is_pack_sentinel`)
  and both Castle of the Winds games sharing one launcher bat, which
  `generate_db` drops down to one row because `refresh_catalog` keys on
  `application_path`.
- **An archive's folder can differ from the catalogue in case only** (Dark
  Seed II: zip `Dseed2/`, catalogue and conf `DSeed2`) - invisible on Windows
  and macOS, "unpacked, but its folder is not where the catalogue expects it"
  on Linux. `extract_game_zip` takes the catalogue's folder name from every
  caller and renames the archive's to it (`align_dir_case`), so the conf's
  mount, the install scan and the `!save` restore see one spelling; where the
  filesystem ignores case it does nothing. Not specific to this pack, and how
  many archives are affected is unknown - finding out means reading the tail
  of every zip.
- **Host paths resolve their case in every component**
  (`resolve_ignoring_case`, for confs and the game's own bats). Staging's
  `imgmount` globs case-insensitively, but a directory `mount` `stat()`s the
  path as written (0.83.0 `mount.cpp`), and some confs mount a subfolder of a
  differently-cased game folder (Capitalist Pig: `.\eXoWin3x\cappig\cd\`,
  folder `CapPig`). Fixing only the last component left those without their
  CD or floppy drive on Linux.

**Solved since the initial import:**

- **55 games enable `[ide, primary/secondary]`** (DOSBox-X syntax) so the guest
  OS booted from an HDD image reaches the CD through its own ATAPI driver
  (VIDE-CDD.SYS + MSCDEX live inside the image; after `boot` DOSBox's DOS-level
  MSCDEX shim is gone). Staging has no `[ide]` section but offers the same as
  an `-ide` flag on `imgmount ... -t cdrom|iso` - `translate_ide_for_staging`
  adds it (and normalizes DOSBox-X's `-ide 2m` slot form) whenever a
  non-comment `[ide` section is present. Measured (Masque Solitaire Antics):
  without the flag the guest boots but never sees the CD; with it the ATAPI
  drive attaches and CD playback works. 4 configs pair `[ide]` with plain
  `mount` (no image, no boot) and are correctly left alone.

**Still open** (nothing below is a blocker for shipping the collection):

- **Launch coverage is two games.** 3D Maze (PATH fix) and Masque Solitaire
  Antics (IDE translation, boots MS-DOS 6.22 + Win 3.1 from an HDD image) run
  end to end under Staging. Nothing else has been started.
- **11 games want DOSBox-X** (`dosbox3x.txt` variant `x`), which is not bundled.
  They fall back to Staging. With IDE translated and printing coming upstream
  (Staging's `jn/printing` branch), these 11 are what remains of the sidecar
  question from issue #15.

Bundled cost: `Win3x.xml.gz` 0.7 MB, `Win3x_configs.zip` 4.7 MB (the pack's own
`!Win3Xmetadata.zip` is 648 MB - stripped to `.conf`/`.bat`, as `eXoDOS_configs.zip`
is), `eXoWin3x.torrent` 1.0 MB, 1,138 Tier-0 previews 4.3 MB. All three metadata
files are regenerated by `scripts/gen_win3x_assets.py` from the two source ZIPs
(`pnpm run init-dev --win3x` fetches them); covers come from
`gen_thumbnails.py --platform "Windows 3x"`.

Cover art is NOT a given outside eXoDOS: 230 of 1,140 titles ship no box front
of any kind, so `gen_thumbnails.py` walks a chain - `Box - Front`,
`Fanart - Box - Front`, `Screenshot - Game Title`, `Screenshot - Gameplay` -
each layer filling only what the previous left empty. That reaches 1,137 of
1,137; eXoDOS barely needs past the first layer.

Cover art comes in two tiers and the metadata pack is NEITHER: `content/metadata/<col>/`
is title-named originals for the detail-panel gallery, while the grid reads
hash-keyed files from the bundled Tier 0 previews and the downloadable Tier 1
`content/posters/<col>/`. Win3x's poster pack is the same artefact
`gen_thumbnails.py` writes to `thumbnails/eXoWin3x/`, tarred (63.7 MB) -
published as `content-v4` (`posters-eXoWin3x-v1.tar.gz`, alongside the eXoDOS
v5 refresh).
It is deliberately NOT merged into the eXoDOS poster pack: packs are versioned
whole, so a merge would make `cleanup_stale_content_packs` delete every existing
user's 376 MB and re-fetch 440 MB for 64 MB of new art.

**No UI was added for it** - every collection surface is a projection of
`COLLECTION_MAP` (`get_available_collections`, which also carries a per-source
`game_count` for the shelf cards) crossed with the `collections` config: the
collection shelf (`CollectionShelf.tsx`, rendered from `Library.tsx` - box-art
covers and accent colors are per-id maps there, unknown ids get an initials-box
fallback, and an "All" card with empty id maps to the backend's
no-collection-filter), the content-pack settings (`ContentPackSettings.tsx`),
the installed-pack store. A new pack shows up by existing.

**Shipping a collection to EXISTING installs takes two steps, and one without
the other is broken.** Bumping `CATALOG_VERSION` brings the games in via
`refresh_catalog`; `enable_new_collections` (`lib.rs`, called right after a
successful refresh) appends the id to the user's `collections` config. Only the
first and the games render with a download button that can only answer "No
torrent manager for collection"; only the second and nothing is visible at all.
Note what this implies: the pack's torrent joins the session for everyone on
upgrade. There is no per-collection opt-in UI,
so this follows the existing all-collections-enabled model.

### 16. eXoWin9x boots a real Windows - VHDs, DOSBox-X and 86Box

1,443 Windows 95/98 games (Vol. 2: 1995-1997), 649 GB torrent (internal name
`95-97`, 32 MiB pieces), infohash `89b72eb60328f4c5987c49d4a6a08eb6f9dc7eba`.
Unlike every other pack these games boot an actual Windows 9x inside an
emulator; DOSBox Staging cannot do that, so this collection has its own launch
pipeline (`commands/win9x.rs`).

**The 1995-1997 pack REPLACED the 1994-1996 one under the same id** (retired
infohash `dd8a867f...`, kept in `RETIRED_INFOHASHES` in `setup.rs` so a
restored session entry is evicted). Both would have meant two cards, two
poster packs and two support trees for one collection. What changed, and what
the sections below still describe in their 1994-1996 form:

- **Launch files moved to a generic launcher.** The per-game bat is a template;
  the emulator comes from `util/win9x.txt` (`<game>:<launcher>.bat`, 1,393 x98,
  45 86Box, 4 86BoxME, 1 86BoxP2), which `gen_win9x_assets.py` turns into
  `dosbox9x.txt` (`--index`; init-dev reads it out of `utilWin9x.zip`). `Play.conf`
  is capitalised and every DOSBox-X conf now mounts G: =
  `emulators/dosbox/netboot` and runs `regedit G:\COMPNAME.REG` + `CALL
  G:\NET.BAT`. eXo's launcher writes both for every single-copy start;
  `write_solo_netboot` does the same (name `EXO-xxxxxx`, stable per install, no
  network). The `fluid.soundfont = .\emulators\dosbox\SoundCanvas.sf2` every
  conf sets comes with the support files, so Standard MIDI needs no wiring.
- **Network games share the stable x98.** eXo runs the games with a
  `Network.ps1` on a nightly (`x98_26`, ethnet); Exodium does not ship it and
  does not offer remote multiplayer for now. `win9x_multiplayer_info` keys on
  `W98-C-Net` in the conf, which no longer occurs, so no prompt appears. The
  `.ps1` files are not bundled.
- **Support files** (`WIN9X_SUPPORT`) also take `emulators/dosbox/netboot/`
  (the resolution `.reg` files 900+ confs import) and `SoundCanvas.sf2`; the
  latter is the readiness marker (`win9x_support_ready`), so an install from the
  old pack fetches the new files as a unit.
- **Confs are the launch authority, so they refresh.** `extract_bundled_configs`
  stamps its lock with the zip's size; only eXoWin9x re-extracts, and then
  overwrites (an old `W98-C-Net` conf names a parent VHD that no longer ships).
  Other collections keep "lay down only what is missing". The bundled confs lose
  their `#` lines (88% of a DOSBox-X conf): 6.1 MB instead of 38.
- **Host tokens resolve their case** (`host_token`): the confs spell one parent
  `Win98jap`, `win98jap` and `win98Jap`. The old five-name symlink list is gone.
- **Catalogue refresh drops stale rows.** `refresh_catalog` used to keep rows the
  catalogue no longer has, with torrent indices that point at other files in a
  rebuilt torrent (168 games left the pack, Win16 titles moved to eXoWin3x). It
  now deletes untouched ones and nulls the indices of those with user state.
- **Old installs are untested beyond the first step**: 496 titles exist in both
  packs but only 15 with the same size, and an old game VHD has not been started
  with the new `Play.conf`. Reset (§5) is the way out for a game that does not.
- Verified 2026-11-28 on macOS: Connect4 (1995) boots Windows 98 off the new
  conf (FluidSynth opens the pack's soundfont, child and game VHD written). The
  86Box, Windows and Linux paths of the new pack were not run.

**Layout differs from Win3x in two load-bearing ways:**

- **Year subdirectories**: games live at `eXo/eXoWin9x/<year>/<Title (Year)>.zip`
  and their launch files at `eXo/eXoWin9x/!win9x/<year>/<Title (Year)>/`
  (`play.conf` for DOSBox-X games, `play.cfg`/`Host.cfg`/`Join.cfg` for 86Box,
  plus the per-game bat and `install.bat`). `CollectionDef.year_subdirs` is the
  flag every path derivation keys off - never the id string. Torrent-index
  matching needs nothing: `find_game_files` is path-anchored on
  `/<Title (Year)>.zip` and year dirs don't disturb the suffix.
- **No shortcodes**: the title directory IS the shortcode
  (`Connect4 (1995)`). `extract_shortcode` skips a 4-digit segment only when
  another directory follows it, so eXoDOS's real shortcode `1939` survives
  (tests: `extract_shortcode_win9x_year_dir_skipped`,
  `extract_shortcode_four_digit_code_without_subdir_is_kept`). Save backups
  land at `<year>/!save/<Title (Year)>/` - the game dir's SIBLING, which is
  exactly where `extract_game_zip`'s existing restore probe already looks.

**The emulation model** (from the pack's manual + its bats, read verbatim):
C: is a DISPOSABLE differencing child of a shared parent Win9x OS image;
saves live on the game's own dynamic VHD mounted as D: (inside the game zip,
next to the original install media). So uninstall-by-rename keeps saves, and
a fresh C: per boot is by design, not waste.

- **x98 games (~most of the pack)**: DOSBox-X. All VHD work happens inside
  `play.conf`'s autoexec - the conf runs VERBATIM (§10a applies doubly: no
  `patch_dosbox_conf`, no translation), layered as
  `[x98 base conf when not eXo's own exe] play.conf → options9x.conf →
  user-override frag`, cwd `<torrent_root>/eXo`.
- **86box / 86boxME / 86boxNetHost / 86boxNetJoin games**: Exodium recreates
  the child VHD each launch (`vhd::create_differencing`, a Rust port of eXo's
  Windows-only makevhd.exe), copies the per-game cfg over
  `emulators/86Box98/play.cfg` and runs `86box -c <cfg> -P <86Box98 dir>`.
  Child/parent/cfg per variant live in `e86box_variant_files`. The VHD
  writer sets **parent timestamp 0 exactly like makevhd** - extraction
  rewrites mtimes, a real timestamp would make emulators reject the chain.
- **pcbox games**: PCBox is a Windows-only 86Box fork we don't ship;
  launching errors with a clear message and the panel shows a note.

**Engine resolution** (`resolve_dosbox_x` / `resolve_86box`): **the installer
bundles NEITHER emulator on ANY platform.** On Windows eXo's EXTWin9x.zip
carries builds of both next to the parent VHDs, and `win9x_support_ready`
refuses to launch without those VHDs - a bundled Windows build could never be
the reason a launch succeeds, and cost 68 MB of installer to never run
(measured: setup.exe 55 -> 123 MB). On macOS/Linux the emulators are CONTENT
PACKS under eXoWin9x (`dosbox-x`, `86box` - the bundled copies were 344 MB of
the macOS .app, 292 MB of that 86Box serving 29 of 662 games), installed to
`content/emulators/<pack>/` and probed by `pack_candidate` as a filesystem
check, never the ledger (factory-reset-keep-data wipes the ledger but keeps
`content/`; launching must survive until adoption re-records it). Resolution
order: Windows extracted-tree → PATH; macOS pack → old bundled resource
(transition) → PATH; Linux dosbox-x PATH-with-CAP_NET_RAW → pack → PATH →
Flatpak (`com.dosbox_x.DOSBox-X`), 86box pack → PATH. The panel's "emulator
missing" note asks the backend (`win9x_engine_available`), which answers with
the launcher's own resolver, and doubles as a "Download emulator" button; the
pack also auto-queues with the first Win9x game download (`download_game` →
`start_pack_install`, resolver-gated so a system install never pays it, and
announced to the frontend via the `content-pack-install-started` event -
frontend polling only watches jobs it knows about).

**Linux DOSBox-X is OUR OWN AppImage** - upstream publishes no Linux binaries
at all. `content-packs.yml` (manual dispatch, run only on pin bumps) compiles
the pinned tag from source in pkgforge's Arch container and packages it with
quick-sharun/uruntime (recipe adapted from pkgforge-dev/DOSBox-X-AppImage,
self-updater deliberately stripped - an emulator updating itself under the
pinned confs defeats the pin). The workflow hard-fails if libslirp/libpcap
are missing from the AppDir (67 network-parent games boot through slirp) and
gates every tarball on: stable binary path present + executable, zero
AppleDouble `._*` entries, `.app` symlinks intact. Both emulators are GPLv2 -
the source tarballs and the recipe go onto the same content release.

**The pcap/multiplayer capability stays on a SYSTEM dosbox-x, never the
pack.** A file capability puts the loader into secure-execution mode, which
ignores the `LD_LIBRARY_PATH` a sharun bundle needs - setcap on the pack's
AppImage bricks it, and a pack update would drop the grant anyway. Hence the
Linux resolver's PATH-with-cap preference (the granted binary is the one that
launches), `resolved_dosbox_x_path` is PATH-only with an explicit refusal
message, and `win9x_network_status` on Linux asks `getcap` about that binary
instead of probing AF_PACKET from Exodium's own process - the process probe
answered false even after a successful setcap, because the capability sits on
the emulator's file, not on us.

Do not re-add the Windows builds "for users without support files": that state
cannot launch a Win9x game for want of a parent VHD, so the bundle only ever
adds download size. `scripts/get-emulators.sh` is now DEV-ONLY: it fills
`src-tauri/resources/`, which release builds no longer bundle and only the
debug-build probe in `resource_candidate` (CARGO_MANIFEST_DIR fallback) still
reads.

**Support files**: parent OS VHDs + both emulators sit in the torrent's
`eXo/util/utilWin9x.zip` (2.5 GB, inner `EXTWin9x.zip` - same matryoshka as
eXoDOS's util.zip). `support_files.rs` owns that pipeline for every such
payload (`SupportPack`: util suffix, inner zip, prefixes, readiness): queued
with the first game that needs it (disk preflight +8 GB here), a watcher
extracts `emulators/dosbox/` + `emulators/86Box98/` (NOT PCBox/audio) with
staging + atomic renames, and `init_download_manager` re-arms every pack's
watcher after restarts. Readiness =
`eXo/emulators/dosbox/x98/parent` (x98) / `eXo/emulators/86Box98/parent`
(86box*) exists; `get_win9x_support_status` feeds the panel.

**Assets**: `scripts/gen_win9x_assets.py` builds `metadata/Win9x.xml.gz`,
`Win9x_configs.zip` (`.conf/.bat/.cfg` stripped from the 8.4 GB
`!Win9Xmetadata.zip`, 16.7 MB) and `metadata/dosbox9x.txt`, whose "variant"
is really WHICH `9xlaunch*.bat` the per-game bat calls (found: **x98 635,
86box 28, 86boxME 1** - no game's primary launcher is pcbox or NetHost/Join),
encoded `<title>:<slug>\dosbox.exe` so generate_db's parser is unchanged.
Variant matching keys on the launcher BAT STEM from application_path first,
title second - title-only left 88 Win9x games unmatched. NOTE: the metadata
zip has NO finished `Windows 9x.xml`; it ships per-volume body fragments
(`xml/all/*.9x`) that the script wraps in the LaunchBox root itself, exactly
like eXo's merge_9xall.bat. `init-dev.sh --win9x` fetches both Content zips
(~13 GB).

**Validated 2026-08-04** (Connect4 (1995), macOS arm64, OFFICIAL DOSBox-X
2025.02.01 build): Windows 98 boots from the parent image and the game runs.
Key finding: the per-launch C: differencing child is created by DOSBox-X's
OWN `vhdmake -f -l` inside play.conf's autoexec (plus `IMGMOUNT c/d`,
`MOUNT e <game zip>`, `BOOT -l c`) - x98 games are fully self-contained and
`vhd.rs` is needed ONLY for the 29 86Box games, whose bats call the external
makevhd.exe. Catalogue gate: 664 rows (2 multi-entry titles beyond the 662
count), 0 NULL shortcodes, 664/664 torrent indices, 664/664 variants,
662/662 covers + Tier-0 previews.

**`MOUNT` DOES reach a booted guest - via `convertdrivefat`.** 132 of 664
confs put the game's executable in a host ZIP (`MOUNT e "…CC32.zip"`) and
then `BOOT -l c`. That looks impossible - a DOSBox drive is a DOS-level
construct - but DOSBox-X's `convertdrivefat` defaults to TRUE and converts
every mounted host drive into an emulated FAT disk at boot. Measured in the
launch log: `Converting drive E: to FAT... → HDD image mounted to drive no. 4
(IDE Secondary Master)`, which Windows then lettered E: behind C: and D:.
Do not "fix" this by rewriting the mounts.

What DOES break is a zip that wraps its files in a directory: the guest then
has `E:\CC32\CCHECK11.EXE` while the desktop shortcut (baked into the game
VHD) points at `E:\CCHECK11.EXE`, and Windows answers "drive or network
connection is unavailable". eXo's convention is files at the zip ROOT
(verified against MpgDec20.zip); Chinese Checkers is a repackaging slip - the
stale ISO beside it still holds the v1.0 exe at the root. `extract_zip_mounts` therefore
extracts EVERY mounted zip once, next to itself, and mounts the directory
(its inner one when the zip wraps everything in a single folder, so the
layout matches the shortcut again).

Extracting all of them, not just the wrapped ones, is the fix for a second
bug: **a zip mount crashes DOSBox-X on exit.** The FAT conversion's teardown
reaches into PhysFS after it is gone - `PHYSFS_close <- physfsFile::Close <-
fatFromDOSDrive::~fatFromDOSDrive <- FreeBIOSDiskList`, SIGSEGV, in three of
three macOS crash reports. That aborts the teardown loop, so disks later in
the list - the game's own save VHD among them - never close cleanly. A
directory mount has no PhysFS layer (test:
`zip_mounts_become_directory_mounts`).

**Remote multiplayer needs raw packet capture, and that is the one real OS
difference.** 67 Win9x confs boot a network-enabled parent image
(`W98-C-Net` 59, `W98-C-Net2` 8); those guests dial a PPTP tunnel to a
community-run IPX gateway (an `ipxbox` instance: IPX server plus a PPTP
endpoint for Win9x clients) on startup - not eXo-operated infrastructure. PPTP rides on GRE, so
user-mode NAT (`slirp`) cannot carry it - only DOSBox-X's `pcap` backend,
which bridges the guest NIC onto a real interface, can. Windows gets that for
free (the pack's setup installs npcap); macOS needs Wireshark's ChmodBPF
helper for `/dev/bpf*`, Linux needs CAP_NET_RAW. `ne2000_override` therefore
probes at launch and picks `pcap` with the default route's interface as
`realnic` (eXo's conf names a Windows adapter, which means nothing here).

**Wi-Fi cannot be bridged on ANY platform** - DOSBox-X's own wiki says the
pcap backend "needs very low level access to your real network adapter, which
can be problematic with wireless adapters" and points at slirp instead, so
Windows/npcap is no exception. `on_wireless_link` therefore runs everywhere
(Unix via the interface check, Windows via `Get-NetAdapter`), and the detail
panel's note is about the medium, not the OS.

**The obvious Wi-Fi fix is a trap.** A station is
associated under one address and 3-address frames have no field for a second,
so a guest with its own MAC gets nothing through. Cloning the host's MAC fixes
that layer - and then the DHCP server, which keys leases on the MAC, hands the
guest THE HOST'S OWN IP; both stacks answer for one address and the host's
kernel resets every connection the guest opens. Captured on macOS Wi-Fi during
a PPTP dial: guest SYN sourced from the host's own LAN address → server
SYN-ACK → `Flags [R]` from the host. The remaining fix (a static guest IP
outside the DHCP pool) lives in eXo's Win9x image, not here, so Wi-Fi stays on
`slirp` and the UI says a wired connection is needed. Do not re-attempt MAC
cloning without solving the lease collision first.

The offer is made where the feature is missed: pressing Play on one of those
67 titles asks once (`win9x_needs_network_prompt` gates on network parent +
missing permission + no stored answer), with a "Don't ask again" that sticks
for BOTH answers. Declining still launches - single player is the normal case.
Settings → Network carries the same switch for later
(`enable_win9x_network`), always through the OS's own consent dialog - macOS installs a ChmodBPF-style
LaunchDaemon via `osascript … with administrator privileges`, Linux runs
`pkexec setcap cap_net_raw+ep` on the resolved DOSBox-X binary. Two
deliberate choices: the daemon **chowns** `/dev/bpf*` to the current user
rather than opening them to a shared `access_bpf` group (narrower, and it
applies without a re-login - a fresh group membership would leave the button
looking broken), and the row states plainly that the grant lets any of the
user's programs read network traffic. Never widen this silently; the
permission is system-wide, not app-scoped. Flatpak DOSBox-X cannot be granted
capabilities at all and says so instead of failing at launch.

**Window scaling is fixed-size.** DOSBox-X 2025.02.01 renders the guest at a
fixed size and CROPS when the window is dragged smaller - reproduced on macOS
with `opengl`, `openglpp` and `surface` (upstream issue #3661). `surface` at
least centres the whole screen instead of cropping. We therefore ship the
menu (no `-nomenu`, unlike eXo's bats) so users can reach Video → output /
fullscreen at runtime, and default to `windowresolution = 1024x768`, which
fits every common display.

**Verified end to end on macOS** (dev build and .app): x98 games incl. the
Net, Japanese and Win95DX8 parents; 86Box (Boso View Express) and 86boxME
(Wing Commander IV, the only one); download → support-file fetch → install →
launch → save → uninstall → reinstall through Exodium itself; the wrapped-zip
and zip-mount fixes; rescan and the folder-layout migration.

`posters-eXoWin9x-v1.tar.gz` (39.5 MB, 664 covers for 663 distinct thumbnail
keys - the two multi-entry titles share one) went up as **content-v5** on
2026-08-06, `--latest=false`, hash round-trip verified against the manifest.
All three poster tarballs carry macOS AppleDouble `._*` entries (one per image,
invisible to `tar tzf` but not to Python/GNU tar) and `install_content_pack`'s
blanket `.unpack()` writes them to disk. Harmless - the lookup is exact on
`<key>.jpg` - and content-v4 shipped the same, so rebuilding one pack alone
would only change its hash. Fix all three with `COPYFILE_DISABLE=1` at the next
pack bump that re-downloads anyway.

**`zip.exists()` is not "the game is downloaded".** librqbit allocates a 0-byte
placeholder per torrent file and a neighbouring download leaves piece-sized
fragments behind - measured on this pack: of 664 zips on disk, 620 were
placeholders and 29 fragments. So the launch-time auto-extract's "files not
found" arm is nearly unreachable and an undownloaded game arrives as a zip that
won't open; `extract_before_launch` (the one launch pre-step for every
collection) therefore reports `ExtractError::NotAnArchive` as "incomplete or
corrupted (torrent placeholder)" and clears `installed`, or the user hits the
same failure on every click.

**Linux verified 2026-08-07** (CachyOS x86_64): the self-built DOSBox-X AppImage
boots Windows 98 through the full conf chain, the 86Box chain works once
`launch_86box` rewrites the child VHD (eXo's shipped child has a
backslash locator minivhd cannot resolve), and `getcap` round-trips exactly
as `has_cap_net_raw` expects. The pack pipeline has shipped: `content-v6`
carries both emulators for `darwin-aarch64` and `linux-x86_64`, and
`manifest.json` holds the real URLs and hashes.

**Still open**: WINDOWS has not been run at all (extracted-tree resolution,
npcap, the PowerShell Wi-Fi probe, the parent-VHD case aliases). On Linux the
items needing an UNLOCKED desktop session are untested - resolver ORDER in the
running app (pack vs PATH-with-cap), the `win9x_network_status` row in
Settings, the Flatpak fallback, and auto-queue plus ActivityBadge end to end;
the emulator runs themselves were confirmed from logs and VHD growth behind a
lockscreen. Remote multiplayer is unverified end to end - it needs a wired
connection nobody had. The catalogue upgrade for an existing 0.11 install
(CATALOG_VERSION 6 + `enable_new_collections`) has only been exercised by
resetting the stamp by hand. NetHost/NetJoin multiplayer menus stay out of
scope (solo play.cfg only).

### 17. The Linux render path is chosen per GDK backend, not disabled wholesale

WebKit bug 262607 ("[GTK] Disable DMABuf renderer for NVIDIA proprietary
drivers") was closed WONTFIX, so WebKitGTK never degrades on its own and every
app picks its own path. `choose_render_path` in `lib.rs` does that, and the
answer differs per backend. Measured on the reference box (RTX 3080, driver
610.57.04, WebKitGTK 2.52.5, KDE/Wayland, 5120x1440) against a 300-layer
transform animation in a standalone GTK3+WebKit2 harness - same engine, no
Exodium involved:

| backend | DMA-BUF | explicit sync | result |
|---|---|---|---|
| Wayland | on | on | Gdk "Error 71" protocol error, process dies (re-measured 2026-09-08 on WebKitGTK 2.52.6: unchanged - and the driver reads `__NV_DISABLE_EXPLICIT_SYNC=0` as "not disabled", so presetting 0 is how to reproduce it) |
| Wayland | off | - | 10.6 fps, WebProcess 95% CPU, 7 nvidia fds |
| Wayland | on | off | **60.8 fps, WebProcess 14% CPU, 38 nvidia fds** |
| X11 | on | - | "Failed to create GBM buffer", 0% CPU, never paints |
| X11 | off | - | 37.9 fps, WebProcess 95% CPU |

The fast path's known cost: window RESIZE shimmers/jitters (reported on the
first dev run that took it, 2026-09-08). That is what disabling explicit sync
means on NVIDIA/Wayland - implicit sync artifacts show exactly under rapid
buffer reallocation - and the alternative is the Error 71 crash above, so it
is accepted, not a bug to fix here.

So NVIDIA needs a workaround on both backends but a DIFFERENT one, and the
blanket `WEBKIT_DISABLE_DMABUF_RENDERER=1` we used to set on all of Linux was
the expensive one: it drops accelerated compositing, and WebKit then rasterizes
every frame on the WebProcess main thread. That, not page weight alone, is what
made a 260 ms transform+opacity panel slide run at ~10 fps - the number
reproduces exactly in a page with no Exodium code in it.

Three rules follow. **Non-NVIDIA sets nothing** - the DMA-BUF path is the fast
one on Intel/AMD and disabling it would be a regression. **The backend is read
the way GTK reads it** (`GDK_BACKEND` first, then `WAYLAND_DISPLAY`), so
whatever forces that variable decides the render path with it. **An
already-set variable is left alone**, which is the escape hatch when this
guess is wrong on someone's box - which is also why the `pnpm tauri` script
must never export a render variable again: its initial-commit
`WEBKIT_DISABLE_DMABUF_RENDERER=1` silently pinned every dev run on every
platform to the software path until 2026-09-08 (10 fps hover/scroll, and no
video frames at all, §14), while release builds ran the fast path - the two
were not testing the same renderer.

**Two more things have to line up before an AppImage sees any of this, and
each one alone is worth the whole difference.** linuxdeploy's GTK hook
exported `GDK_BACKEND=x11` over Tauri issue 8541, which pinned every AppImage
to the backend NVIDIA cannot allocate a GBM buffer on; `build.yml` now strips
that export while the AppDir is open for the GPU-lib removal, and fails the
build if the line ever stops being there, since a silently skipped patch looks
exactly like a working one. And **WebKitGTK before 2.52 refuses its own
DMA-BUF renderer on NVIDIA**: `AcceleratedBackingStoreDMABuf::checkRequirements`
ends in `strstr(vendor, "NVIDIA")`, with `WEBKIT_FORCE_DMABUF_RENDERER` (any
value but `"0"`, read a few instructions earlier) as the documented override.
2.52 deleted the check and the variable both, so setting it costs nothing
there. Measured with the same harness on the same box against the AppImage's
bundled 2.50.4: unforced 12.8 fps / 97% CPU / 7 nvidia fds, forced 60.0 fps /
29% CPU / 38 fds - i.e. identical to what the host's 2.52.5 does with no
variable at all. Removing the x11 export without forcing the renderer buys
nothing on NVIDIA, and forcing it without removing the export cannot even be
reached.

The accelerated branch is guarded by a sentinel file
(`~/.local/share/com.redfox.exodium/accel-attempt`), because a user whose app
will not start is worse off than one whose app scrolls badly - and the crash
this replaces was a startup crash (commit 6dfcc2db). It is armed before an
accelerated start and cleared 6 seconds later or on `RunEvent::Exit`; finding
it at startup means the last accelerated attempt died, so that start takes the
safe path and clears it again. Do NOT clear it in `setup()`: the GDK failure
happens when the webview first paints, which is AFTER setup has run and logged,
so surviving setup proves nothing. The 6 seconds is a deliberate floor - an
ungraceful kill inside that window (SIGTERM at logout) costs the next start its
acceleration, and only that one. It also covers the AppImage's Wayland backend
now, armed even without NVIDIA: issue 8541 is not vendor-specific, and a
declined fallback would loop a non-NVIDIA user on a backend that never comes
up. Finding the marker puts `GDK_BACKEND=x11` back, so the safe path is
byte-for-byte what every AppImage did up to 0.12.1.

`WEBKIT_DISABLE_DMABUF_RENDERER=0` means "do not disable" on both 2.50 and
2.52 (`g_strcmp0(value, "0")` in each), so it is NOT a way to prove the
accelerated path is live - on a pre-2.52 build the vendor blocklist takes it
away again a few lines later, which is what makes it look like the variable
means the opposite. Read `/dev/nvidia*` fds instead: 7 is the software
rasterizer, ~38 is the GPU.

### 18. eXoScummVM: one command line per game, seven pinned ScummVM builds

832 games (v2026.1.0, Feb 2026), 264 GiB torrent, infohash
`8d490e5c405dc30161c16bd907372ac01523f5c7`. Same pack shape as eXoWin3x -
flat title-named zips at `eXo/eXoScummVM/<Title (Platform)>.zip` - and like
eXoWin9x it has no shortcodes: the zip stem IS the title directory and the
catalogue key (`shortcode_segment: "!ScummVM"`, `Launcher::ScummVm`). The
`launcher` field on `CollectionDef` is what `launch_game` and `download_game`
dispatch on; path derivation still keys on `year_subdirs`/`lang_dir`.

**There is no per-game conf.** eXo runs every title through ONE bat
(`util/launch_svm.bat`) that looks the game up in `util/scummvm.txt`
(`<dir>;<engine:gameid | target>;<build>\scummvm.exe`) and assembles a
single ScummVM command line. `commands/scummvm.rs` does the same from the
bundled copy of that index (`metadata/scummvm.txt`): none of §10a's mount
rewriting applies, and there is nothing to patch. Three things are easy to
get wrong:

- **`--no-console` is a Windows-only option.** The macOS and Linux binaries
  reject it outright ("Unrecognized option"), so it is added on Windows only.
- **Unrecognised game data does NOT fail the launch.** ScummVM logs a warning
  and opens its own launcher GUI, which from Exodium's side looks like a game
  that started. `detect()` therefore runs `--detect --path=<dir>` first and
  refuses when the expected `engine:gameid` is not among the rows; a
  placeholder or piece fragment (§16, `zip.exists()` is not "downloaded")
  lands there with an "incomplete" message instead of a blank launcher.
- **Both spawns need fork+exec on macOS.** `Command::output()` for the detect
  probe hit the same posix_spawn EBADF as the emulator spawn
  (`spawn_emulator_and_track`); the no-op `pre_exec` is not optional.
- **`--config` wants `--config=<path>`**, not two arguments.

**Seven pinned builds, and the pins are real.** eXo keeps old ScummVM
versions because games break across releases (its readme: "5 or 6 old
versions"); `metadata/dosboxsvm.txt` records the pin per game in
`dosbox_variant` (slug = eXo's build dir: `default` = the root
`scummvm.exe`, which is 2.8.0 despite its ini saying 2.6.1; `2.5`, `2.9.0`,
`2026.1.0`; and three git snapshots whose version strings carry the commit
hash - `BUILDS` in scummvm.rs maps slug to version). Distribution: 2.9.0
387 index entries, 2026.1.0 287, 2.8.0 259, the rest 20. Resolution order
(`resolve_scummvm`): eXo's own build under `eXo/emulators/scmvm/<slug>/`
(Windows, from the torrent's `utilSVM.zip` - NOT extracted yet), the
per-version content pack `content/emulators/scummvm-<version>/`
(macOS `ScummVM.app`, Linux `ScummVM.AppImage` - packs NOT published yet),
then - ONLY on a platform the manifest has no pack for - `scummvm` on PATH
and the Flatpak `org.scummvm.ScummVM`. Where a pack exists, a system copy is
ignored: the panel offers the pack and `download_game` fetches it with the
game, because a system build runs the game unpinned. The two fallbacks say
so where they apply (`scummvm_engine_info`, source `path` / `flatpak`). No official Linux binary exists (only .deb and Flatpak), so the
Linux packs will be our own builds like DOSBox-X's.

**The variant tree lives INSIDE the game zip**, not in the catalogue: one
folder per platform (`Maniac Mansion (Multi-Platform)` holds nine - Amiga,
C64, NES, DOS v1, DOS v2, Deluxe, ...), `platform.txt` gives `--platform`,
`menu.txt` marks a second level (`video.txt` = `--render-mode` for CGA/EGA/
Hercules), `sound.txt` lists the sound menu (Sound Blaster / Roland MT32 /
Sound Canvas / Tandy / CMS; the choice picks the music driver and a
`<prefix>audio.txt`), `subtitle.txt`, `audio.txt`, `note.txt`, and an
`Other Languages` folder. `select_variant` walks it the way the bat does and
takes stored choices from `game_config` (`svm_variant`, `svm_sub`,
`svm_sound`, `svm_subtitles`, `svm_aspect`), defaulting to the first entry
at every level like eXo's menu. The index lookup goes innermost dir first,
then the zip stem, exact before prefix - `findstr /b` semantics, since 122
index lines name inner variants and most variant dirs have none. MT-32 ROMs
and the SoundCanvas soundfont sit in `utilSVM.zip` (`mt32/`), so those two
sound choices fall back to Sound Blaster with a log line until that is
fetched. Variants are deliberately NOT catalogue rows: 833 would become
1,500+, one game would render as several cards, and the tree is only known
after unpacking - eXo keeps one entry per zip too.

**Saves go to `<game dir>/!saves`** (`--savepath`), so uninstall's rename
backup and Reset (§5) carry them; ScummVM's default is a per-user folder
outside the library. Each pinned build's ini (eXo's `[scummvm]` defaults plus
the target sections 44 games launch by name, e.g. `kq6-cd-win`, `lol-cd`) is
copied once from `metadata/scummvm_ini/` to `content/scummvm/<slug>.ini`,
writable, because ScummVM writes its own settings back into the file it was
started with.

**Two LaunchBox platforms, one collection.** eXo files its "may be unstable"
titles under platform `ScummVM SVN` (109 rows) beside `ScummVM` (724);
`gen_scummvm_assets.py` merges both XMLs into `ScummVM.xml.gz` - all `<Game>`
blocks first, then the rest, because the serde importer reads each element
kind as one contiguous run and rejects a `<Game>` after an `<AlternateName>`
as "duplicate field". `games.platform` keeps the original value, which is
what the panel's System tag shows and what `gen_thumbnails.py --platform`
scopes on (two passes into `thumbnails/eXoScummVM/`). The same script
re-cases the `!ScummVM\<dir>` in three rows to match their zip
(`Escape From Hell (DOS)` vs `Escape from Hell`): the extracted folder
follows the zip, the catalogue's dir is the shortcode, and installed-game
matching compares them exactly - on Linux the game would extract and still
read as not installed.

No `Content/GameData`, no videos; 68 theme tracks and 333 manuals live in
`XOScummVMMetadata.zip` (a future metadata pack), the 699 PDF/UHS extras in
`!ScummVMmetadata.zip` (7.4 GB). `gamedata_torrent_index` is NULL on every
row, so `music_file` is nulled at import (§14's pipeline has nothing to
fetch here).

**Verified 2026-09-06 on macOS** (dev build): catalog upgrade 11 -> 12 with
`enable_new_collections`, shelf card, torrent download of Maniac Mansion
Deluxe, extraction, Play -> ScummVM boots the game (official 2026.3.0 build
staged as a `scummvm-2.9.0` pack), save dir created, exit tracked.
**Variant picker (Phase 3, done):** `scummvm_variants` returns the tree of
an installed game (`list_variants`, the levels `select_variant` walks) plus
the selection a launch would use; the panel renders one chip per platform
folder (`svmVariantLabel`: the parenthesised part), and the settings dialog
swaps the DOSBox controls for Edition / Sound / Subtitles / Aspect ratio.
`set_scummvm_options` takes the FULL set and clears what is missing, so a
chip click re-sends sound/subtitles/aspect and resets only `svm_sub`. Both
are null for an uninstalled game - the tree lives in the zip.

**In-app ScummVM (Phase 2a, wired; 2b = the release):** four release packs
`scummvm-{2.5.0,2.8.0,2.9.0,2026.1.0}` in the manifest (`platforms` map,
`content/emulators/scummvm-<version>`), the three git snapshots map to the
nearest release (`pack_version`; no binary exists for a snapshot).
`download_game` queues the pack with the first game unless eXo's build or
the pack is already there - a system ScummVM does NOT stop it, because it
ignores the pin. `SCUMMVM_SUPPORT` in `support_files.rs` fetches
`utilSVM.zip` for the MT-32 ROMs (every platform) and eXo's builds
(Windows); on Windows the panel note follows that payload
(`get_scummvm_support_status`), never a pack. The packs ship as
**`content-v7`** (macOS: the official universal DMG repacked, Sparkle off;
Linux: our own AppImages from the release sources, `-fpermissive
-Wno-template-body` for the pre-GCC-15 pins) and `manifest.json` carries
their URLs and hashes. The panel note offers the pack ("Download ScummVM
2.9.0") both when nothing resolves and when a system copy would run unpinned.

`content-packs.yml` (input `packs: scummvm`, a matrix over the pins): macOS
repacks upstream's UNIVERSAL DMG - `Contents/MacOS/scummvm` is x86_64 +
arm64, so both Mac tokens point at the same tarball - with Sparkle's
auto-update disabled in the Info.plist (the framework cannot be stripped,
`scummvm` links it via `@rpath`) and an ad-hoc re-sign. Linux compiles the
release tarball (`build-scummvm-appimage.sh`) because upstream ships no
Linux binary at all. The Linux AppImages were verified under qemu-user on
the ARM64 lab guest (`--version`, engine list, features) - there is no
x86_64 Linux machine in the lab, so a native run is still owed.

Poster pack `posters-eXoScummVM-v1` (content-v7) and the torrent-sourced
metadata pack (`Content/XOScummVMMetadata.zip`) are in the manifest;
`scan_game_metadata` reads every `Images/<platform>` dir that starts with the
collection's platform name, so the `ScummVM SVN` titles get their gallery too.

**Still open:** snapshot builds from their commits; `Feria D'Arles` has no
cover (apostrophe in the image name).

### 19. The Media Pack: a reading room, not a collection

The eXoDOS **Media Pack** is its own torrent (236.8 GB, 9 files, 8 MiB pieces,
infohash `cb73d61e6b4ea5eaa793c64c1d80e6113e95de84`,
`https://www.retro-exo.com/eXoDOS%20Media%20Pack.torrent`). Three of its files
carry documents: `Content/DOSMagazines.zip` (102.0 GB), `Content/DOSBooks.zip`
(45.0 GB), `Content/DOSCatalogs.zip` (1.7 GB). 1,300 PDFs in 30 publications
plus 241 runnable disk magazines - and, from a second source, 654 German
magazines (below) - the Lesesaal, a third tab beside Browse and My Library.

**It is deliberately NOT a `CollectionDef`.** Every collection surface is a
projection of `COLLECTION_MAP` (§15), and `enable_new_collections` appends each
new id to the user's `collections` config - a Media Pack entry would hand a
237 GB torrent to every existing install on the next start, for a "collection"
in which nothing can be installed or launched. It lives in `MEDIA_SOURCES`
(`src-tauri/src/media_sources.rs`) instead, and its `DownloadManager` is
created on the FIRST issue opened, on the session the collections already run
(`ensure_manager`). Offline there is no session, hence no manager, hence no
Lesesaal downloads - browsing still works, because the catalogue is bundled.

**The first issue opened lands on a torrent that is not readable yet.**
librqbit answers `invalid state: initializing` for a moment after the add, so
`open_stream` waits it out instead of surfacing that as an error - measured in
the field, the first click failed and the second one worked. No fastresume
seed is needed for it: the initial check reports "total selected 0" and
returns in milliseconds, because this source never selects a file at all.

**A new torrent joining the shared root must re-union the cleanup keep-list.**
All torrents write into one root and `cleanup_placeholder_files` deletes what
is not on that list, so `ensure_manager` recomputes it across the collection
managers plus the new one. Without that the next cleanup sweeps the Media
Pack's files out from under a running stream.

**The catalogue is bundled, the archives are not.** `metadata/media.json.gz`
(166 KB) and `metadata/media_articles.txt` are generated by
`scripts/gen_media_assets.py` from the pack's own `Data/Platforms/*.xml` -
normal LaunchBox documents, so `Title`, `ReleaseDate`, `Publisher`, `Notes`
and `Genre` (the publication: `Magazine / PC World`, `Books / Programming`,
`Software Catalog`) come straight from eXo. `generate_db` fills
`publications`, `issues` and `game_articles`; those three are pure catalog and
`refresh_catalog` replaces them WHOLE (`copy_catalog_tables`), which is only
safe because the user's state lives in `issue_state`, keyed by `issues.key`
rather than by a row id.

**The index carries no zip offsets, and must not.** The reader has the live
central directory anyway - read once per archive per session and cached
(`ReadingState.directories`; 48,897 entries for the magazines archive, 7.2 s
over a warm swarm) - and a repack on eXo's side would invalidate baked
offsets while leaving the names correct.

**Issues stream to disk, not through memory.** `read_entry_with` caps an entry
at 512 MiB and returns a `Vec<u8>`; books run to 222 MB median and 1.49 GB
compressed at the top, 13 of them over that cap. `read_entry_to_writer` is
the Lesesaal's road: chunked, inflating as it goes, into
`content/magazinecache/<hash of key>.<ext>` via a `.part` rename. **A download
stays until the user removes it**, like a game: nothing sweeps the cache, and
`remove_issue` (reader header, grid context menu) is the only way a document
or an extracted disk magazine leaves the disk - it takes the issue's own
directory, never a series' shared `launch_dir`, and refuses a path outside the
data dir. Startup sweeps `.part` leftovers alone, or a fetch killed mid-write
is served as a truncated document forever; `reading_storage_usage` is what
Settings shows for the space. Progress comes from the session's
`file_progress`, not from the reader, for the reason in §14.

**Rendering is pdf.js, on all three platforms.** WebKitGTK has no PDF viewer
at all, so the old `<iframe>` was a blank page on the primary target (#30).
`PdfReader.tsx` renders to canvas, releases a page's bitmap when it leaves the
viewport (a magazine runs to hundreds of pages at a few MB each), and is
loaded lazily - pdf.js plus its worker are ~2.5 MB and have no business in the
startup bundle. Three CSP entries make it legal: `'wasm-unsafe-eval'` in
`script-src` (the JPX/JBIG2 decoders), `worker-src 'self' blob:` and
`http://127.0.0.1:*` in `connect-src` (Linux serves the file through the
localhost media server, §14).

**`pdfjs-dist` is pinned to 5.6.205, and the pin is about WebKit's WebAssembly,
not about pdf.js.** Internet Archive scans (every PC World, 600 dpi, two JPX
images plus a JBIG2 mask per page) decode in pdf.js's OpenJPEG WASM module,
and from 5.7 that module is built with relaxed SIMD, which JavaScriptCore
rejects (`CompileError: relaxed simd instructions not supported` - measured
on macOS 26.6 / WebKit 21624 in a bare WKWebView, so WebKitGTK is the same
engine and the same answer). pdf.js then silently loads
`openjpeg_nowasm_fallback.js`, and a page takes minutes instead of a second:
the reader shows empty page boxes forever, with no error anywhere. The
`'wasm-unsafe-eval'` CSP entry and the WASM staging fixed JBIG2 (its module
compiles on every version), which is why the white pages went away while the
JPX pages stayed blank. `scripts/copy-pdfjs-wasm.mjs` scans the staged
modules for the relaxed-SIMD opcodes and fails the build on an upgrade that
brings them back; retest with a WKWebView `WebAssembly.compile` before moving
the pin.

**A second blank-page cause, and it is WebKitGTK's, not the decoders':** pdf.js
hands decoded images from its worker to the page as OffscreenCanvas bitmaps,
and on the accelerated Linux render path (§17) those land in the page canvas
only some of the time - the page comes out pure white while pdf.js reports a
finished render and logs nothing at all, not even "Dependent image isn't ready
yet". `documentOptions` (`PdfReader.tsx`) therefore passes
`isOffscreenCanvasSupported: false` on Linux; raw pixel data is correct there
and measurably faster. Do NOT widen it to the other engines (macOS renders
these issues on the default path) and do NOT reach for
`WEBKIT_SKIA_ENABLE_CPU_RENDERING` instead - it fixes this too and costs the
whole UI its GPU path. Two things make this expensive to rediscover: only a
pixel readback sees it, since every API says success; and it does NOT
reproduce under Xvfb, where `choose_render_path` takes the disable_dmabuf arm
and the software rasterizer paints correctly. Measure canvas bugs on the
Wayland session. Guard: `PdfReader.test.tsx`.

**eXo ships the game-to-page index, and it joins on shortcode.**
`Content/DOS_linux_Magazines.zip` (2.8 MB, fetched whole) holds 910 launcher
scripts named `!dos/<shortcode>/Magazines/<Kind> <Magazine> <date> page <N>`,
each naming a PDF and a page; eXo opens SumatraPDF under Wine on it, we jump
the reader there. 486 of 487 shortcodes match `games.shortcode` exactly - the
one miss is eXo's typo `caeser2`, mapped in the generator. Kinds: Review,
Story, Preview, Walkthrough, Cheats, Hints.

**241 magazine issues are programs, not scans** (`issues.runnable`): disk
magazines with their own `dosbox.conf`, launched through the normal DOSBox
pipeline. Their files are contiguous in the archive, so a subtree is fetched
in one forward pass rather than entry by entry (`read_subtree_to_dir`: sorted
by local header offset, each entry via a `.part` rename). Big Blue Disk is one
210 MB directory for all 146 issues, selected by eXo's `CommandLine`; the
placeholder substitutions its launcher performs (`XXX`, `YYY`, `ZZZ`) are
derived from eXo's own scripts at generation time, not hardcoded.

`launch_issue` runs `<launch_dir>/dosbox.conf` through `patch_dosbox_conf`
with cwd `<game_root>/eXo`, which is where eXo's own launcher stands when it
starts DOSBox - the mounts in those confs are `.\Magazines\…` relative to it.
**The placeholders are filled into a DERIVED `run.bat`, never into the
original.** eXo substitutes in place and restores from a backup after the
emulator exits, so a crash leaves the file pinned to one issue; the pristine
text is kept as `run.exotpl` and `run.bat` is rewritten from it before every
launch.

**Disk magazines run on Staging everywhere, and that is unverified.** eXo's own
scripts pin DOSBox ECE (r4301, r4482 for the PC Gamer discs), but an issue
carries no `dosbox_variant`, so `resolve_engine(None, …)` answers Staging - on
Windows too, where a game would get ECE. Harvesting the pin is possible (the
`.bsh` names the build), but the Windows tree only ships ece4230/ece4460, so
it would resolve to a build that is not there. Nothing here has been launched
yet: the Windows `dosbox.conf` and `run.bat` were never read, only their Linux
twins.

**A size on a card is what THIS issue costs, and the series launchers make
that non-obvious.** Big Blue Disk selects one of 146 issues inside a single
210 MB directory by launcher argument, so deriving the size from `launch_dir`
gave every issue the whole series - 15.6 GB on each of the 25 Interactive
Entertainment CD issues. `issue_dir` is resolved per issue at generation time
(the subdirectory eXo's argument names, or the one whose name ends in it:
`BBD/004`, `GameBytes/gbytes14`), and an install takes that directory plus the
series' loose files, never the siblings. `generate_db` warns when a series'
issues all claim one size. What remains large is real: a book is a 200-400
page colour scan, and a PC Gamer cover disc is a CD image.

**The second source is the GLP torrent's magazine add-on, and it is a zip in
a zip.** `Content/eXoDOS_GLP_Addonpack_MagazinesGLP.zip` (60.4 GB, a fifth of
that torrent) is eXo's installer: a bat, `CHOICE.EXE`, two readmes and ONE
STORED entry, `Content/eXoDOS_GLP_Addonpack_MagazinesGLP_1.0.zip`, which holds
the 654 PDFs (9 series, 14 publications once eXo's Genre splits off the
specials - `ASM Sonderheft (DE)`, `PC Spiel Special (DE)` - median 86 MB), 654 covers, 654 LaunchBox `<Game>`
fragments under `xml/!german/magazines/` (bare elements, no XML root) and
9,697 game-to-page launcher bats - ten times the Media Pack's index, all nine
series covered. `issues.source` names the torrent, `issues.inner_zip` the
stored entry; the manager is the GLP collection's own from `TorrentState`, so
`media_sources.rs` stays the registry of non-collections. Every reading-room
stream is wrapped in an `OffsetReader` (a full-file window is the identity), and
the cached directory remembers `base`/`len`, or each fetch would re-read the
outer directory to find the inner archive. Two eXo quirks the generator
absorbs: the bats name eXo's INSTALLED path (`Magazines\!german\...`) while
the archive files the PDF under `eXo/Magazines/!german/...`, and special
issues are zero-padded in the file name but not in the title (`ASM Sonderheft
1` vs `ASM Sonderheft 01.pdf`) - the file stem is the canonical title. A
missing GLP manager while the session is up is reachable only by hand-editing
`collections` (there is no per-collection opt-in), so it is an `Err` from the
command, not a UI state; the panel's existing error path shows it and asks
again on the next open. Language is a column (`EN`/`DE`, the casing of
`games.language`), not a directory: all covers live in the one
`previews/eXoMedia/` set and resolve through `MEDIA_SOURCE`, never
`issue.source` - `previewDirs["eXoDOS_GLP"]` is the games' art.

Opening the first issue says once that reading joins a second torrent and that
seeding shares it (`media_notice_seen`) - information, not a second consent:
the seeding decision itself is §11's and lives in Settings → Network. The
gate and the dialog live in `MediaNotice.tsx` and BOTH entry points go
through it - the Reading Room and the game panel's "Covered in" links; a
user who never opens the tab must still see it once.

**Its covers are a Tier 1 pack like a collection's, in a Settings group of
their own.** `posters-eXoMedia-v1` (release `content-v8`) installs to
`content/posters/eXoMedia` and is resolved by the same
`thumbnailCandidates` walk the grids use, keyed on `MEDIA_SOURCE`. Nothing
in the pack pipeline gates on `COLLECTION_MAP`, so listing, installing and
adoption work for a source that is not a collection - but the two frontend
sweeps that enumerate collections do: `refreshInstalledPacks` appends
`MEDIA_SOURCE` to `getAvailableCollections`, and `ContentPackSettings`
appends a "Reading Room" group last rather than reading the id from the
`collections` config, which must never carry it (§15: everything in there
gets a torrent). With the store filled, `PackHintBanner` above the reading
grid fires on exactly Browse's trigger - the grid is on Tier 0 and the
poster pack is available and not installed.

### 20. Every child of the AppImage gets a cleaned environment

Tauri's AppRun and the linuxdeploy hooks export ~20 variables so the
bundled GTK, glib and GStreamer are found (`LD_LIBRARY_PATH`,
`GIO_EXTRA_MODULES`, `GSETTINGS_SCHEMA_DIR`, ...). A host binary that
inherits them loads the bundled libraries instead of its own - an emulator
hung in teardown on window close that way. `sanitize_appimage_env`
(`shell_open.rs`) drops the AppDir-only variables and strips the AppDir
entries from the prefixed ones (`PATH`, `XDG_DATA_DIRS`); every spawn goes
through it - emulators, and the system handler for documents and the log
folder (`open_with_default_app`). Do not call the opener plugin's
`open_path` directly on Linux: it spawns `xdg-open` with the inherited
environment, double-forks, nulls both output streams and reports success
once the intermediate process exits - a launcher that dies leaves no trace
anywhere (#30). `open_with_default_app` reads the exit code instead
(xdg-open documents them: 3 = no handler for the type, 4 = handler failed)
and the viewer shows the reason with the file's path.

### 21. Windows torrent files must be sparse, and the fix is in the fork

NTFS allocates every cluster between the old end and a write far past it
unless the file carries `FILE_ATTRIBUTE_SPARSE_FILE`. librqbit sets it
before the first write - but upstream (and the fork up to `b5454b9`) issued
the FSCTL as a field of a `tracing::debug!` event, and tracing evaluates
fields only when the event is enabled: at Exodium's `info` level no file was
ever marked. A Reading Room stream that reads a zip's tail then allocated
the whole archive (60 GB of zeros for the GLP magazines) or failed with
`ERROR_DISK_FULL` and put the torrent into FATAL. Fixed in the fork
(`ad57d887`, upstream ikatson/rqbit#681) with a test that runs without a
subscriber, exactly like the shipped binary; keep that commit in the pin.
`torrent::sparse::reclaim_allocated_gaps` is the migration for installs the
old build touched: once per game root (`sparse_reclaimed_root`), before the
session opens any file, every full-length non-sparse torrent file over
64 MiB is read once, marked sparse and its all-zero runs deallocated with
`FSCTL_SET_ZERO_DATA`. Zeroing an all-zero range changes nothing a reader
sees, so the fastresume ledger stays valid and real data (an imported eXo
install, a fetched tail piece) survives - which is why it scans content
instead of trusting the selection.

### 22. A network share as data dir: no full-tree walks, no blocking on the runtime

A user's eXoDOS library on an NFS share (Unraid) took ten minutes to reach
the grid and then answered no click. Measured in the vm-lab (loopback NFS,
`sync` export, 1 ms per round trip, 129k files; `jobs/exodium-nfs.sh`): the
config extraction alone was 598 s (30,859 files, ~19 ms each), the
placeholder cleanup 345 s (two walks over the whole root), the first app
start 875 s - the same passes take 3.5 s, 0.5 s and 3 s on local disk. The
install scan is cheap (0.3 s: READDIRPLUS caches attributes). Three rules
follow, and `examples/nfs_probe.rs` measures each of them:

- **Config extraction lays down only what is missing** (`extract_missing_entries`):
  presence is decided per game directory from ONE listing of its parent,
  never per file. An imported eXo tree keeps its own confs untouched.
- **Placeholder cleanup reads only the directories that hold torrent files**
  (derived from the keep list) - a placeholder never sits anywhere else, and
  a walk of the root pays one round trip per file of every extracted game.
- **Filesystem passes leave the runtime workers**: `block_in_place` around
  the scan and the extraction, `spawn_blocking` for the cleanup. Blocking a
  tokio worker is invisible on an SSD and stalls every `invoke` on a share -
  that was the "Play does nothing".

**A listing without attributes poisons the directory for the pass that
follows.** Linux's NFS client answers a plain `read_dir` with READDIR and
caches the pages; a later `is_dir()`/`metadata()` per entry then costs one
GETATTR each, because the cached pages carry none. A pass that stats as it
lists gets READDIRPLUS pages instead (the client notices and switches).
Measured: the extraction's one attribute-less listing of the game root made
the startup scan right behind it 17 s (7,600 RPCs) instead of 0.5 s. So no
pass may list a directory another pass is about to stat through - the
extraction now writes eXo's one shallow file unconditionally rather than
listing `eXo/eXoDOS` to decide it.

After the three: extraction 0.2 s, cleanup 0.1 s, first start 3 s on the
same share. Not addressed: a game directory counts as complete once it
exists, so an extraction that died halfway is not resumed.


### 23. eXoAppleIIGS: eXo's batch logic as data, GSplus 1.38 off Windows

460 Apple IIGS games (eXoAppleIIGS 1.0, Oct 2022), 9.4 GB torrent, 1 MiB
pieces, infohash `11f181e384641fabd2dc1fd92eaa6444a05dcdbe`. Same pack shape
as eXoScummVM: flat `eXo/eXoAppleIIGS/<Title (Year)>.zip`, each holding one
folder with `Game.po`/`.2mg`/`.hdv` (and a `config.txt` for GSport games);
the zip stem is the directory and the shortcode (`shortcode_segment:
"!appleiigs"`, `Launcher::AppleIigs`). eXo's per-game bats and configs sit in
`!appleiigs/<dir>/`, inside a 2.1 GB `!AppleIIGSmetadata.zip` that is almost
all Extras PDFs.

**eXo decides per game in batch files; `metadata/appleiigs.json` is that
decision as data, and the launcher never runs or parses a bat.**
`util/appleIIGS.txt` names the emulator (GSplus 376, MAME 74, GSport 10);
`exception.bat` sets MAME's disks (`DISK1..3`), `SPEED` (MAME's 7 MHz ZipGS
cfg), another `CONFIGTXT`, a console menu over several programs on one disk
(10 games, picked by chip in the panel, stored as `iigs_option`) and hint
text. `gen_iigs_assets.py` reads it all; `AppleIIGS_configs.zip` is the
`!appleiigs` tree without the Extras.

**Windows runs eXo's own builds, macOS and Linux run GSplus 1.38 for every
game.** `appleiigs::resolve` is the only place that decides - panel, download
queue and launcher ask it. Windows: `eXo/emulators/{GSPlus,GSPort,MAME}` out
of `utilAppleIIGS.zip` (GSplus 0.14 cygwin, GSport, MAME 0.245 with eXo's
cfg and nvram, the command line copied from `Launch_IIGS.bat`). Elsewhere the
`gsplus` content pack: GSplus 1.38.0 is the KEGS 1.38 core with SDL3
(GPL-3.0), revived in June 2026; macOS repacks upstream's universal DMG,
Linux is our own AppImage because upstream's tarball needs a system SDL3
(`build-gsplus-appimage.sh`, x86_64 + aarch64). KEGS and GSplus 0.14 share
the config format, so eXo's `config.txt` runs unchanged apart from paths. A
MAME game gets a config built from its disks the way MAME mounts them
(`-hard1/-hard2` on the CFFA2 → `s7d1/s7d2`, `-flop3` → `s5d1`), ROM 03,
2.8 MHz or Zip at 8 MHz, and eXo's most common BRAM block. Whether a
substituted game works is data too: `scripts/iigs_playtest.tsv` (ok /
issues / broken + note) feeds the index, absent means untested, and the
panel says which.

Measured, and each one a launch that would otherwise fail quietly:

- **`-cfg`, not `-config`.** 1.38 takes `-cfg <file>`, eXo's 0.14 took
  `-config`. 1.38 also rewrites the file at once (new header and all) and
  changes into its directory, so every launch writes a fresh copy to
  `content/iigs-run/<dir>/` with ABSOLUTE disk and ROM paths. Not
  `content/appleiigs/`: the torrent carries an empty FILE `Content/AppleIIGS`,
  and where the game root is the data dir (§2) a case-insensitive filesystem
  makes the two one path.
- **eXo's disk names ignore case** (298 configs say `game.po` for a
  `Game.po`; one reaches into another game's folder for its character disk).
  `resolve_case_insensitive` reads the listing instead of asking `exists()`,
  which a case-insensitive filesystem answers yes for the wrong spelling.
  Six configs name a disk eXo never shipped; the emulator skips that drive,
  on Windows too.
- **eXo's ROM path points nowhere** (`..\..\..\GSPlus\ROM1` from the game
  folder); 0.14 found the ROM by its own search beside the exe. The derived
  config names `eXo/emulators/GSPlus/ROM1` or `ROM3`.
- **1.38 draws four debug lines under the screen** unless the config says
  `g_status_enable = 0`.
- **GSport takes no options** and reads `config.txt` from its working
  directory, so Windows runs it from `content/iigs-run/<dir>/`; it cannot
  start fullscreen (F11).
- **Printing is GSplus 0.14's virtual ImageWriter** (Print Shop IIGS and its
  Companion, `g_parallel = 1`). KEGS has no printer, so off Windows the panel
  says printing is Windows-only (#15 is the general answer).
- **Saves live inside the disk image.** §5's archive compare already moves a
  changed `Game.po` to `!save` on uninstall, and Reset restores the pristine
  one - nothing IIGS-specific.

**The ROMs come from the torrent, never from Exodium.** `APPLEIIGS_SUPPORT`
takes `utilAppleIIGS.zip` (148 MB) with the first game: ROM1/ROM3 off
Windows, plus the three emulators on Windows - MAME only as far as its
command line reads (not the 245 MB of `mame.sym` and software lists). Play
queues it too when it is missing, so a game adopted from disk is not stuck.

**Extras** (reference cards, maps, manual scans for 70 games) are listed in
the index and read one entry at a time out of `!AppleIIGSmetadata.zip`,
exactly like a Lesesaal issue (`open_game_extra`, `content/extrascache/`,
kept until removed); an imported eXo tree that already holds them is read
in place. **Magazines**: `Mag!AppleIIGS.zip` holds GS+ and the
Apple IIGS Buyer's Guide, the third Lesesaal source (`source =
eXoAppleIIGS`). eXo catalogues one row per SERIES, an index PDF whose links
point at other files, so the issues and their dates come from the file names
(GS+ Vol 1 No 1 = Sep/Oct 1989, bimonthly); `publications.platform` labels
them.

**Verified 2026-10-17 on macOS** (MARU, GSplus 1.38.0 universal): all 476
launch configs (460 games, menu entries counted), derived by the app's own
code through `examples/iigs_sweep.rs`, boot under GSplus to a title screen,
menu, prompt or the GS/OS Finder - within 40 s, three of them only after
100 s. That is a boot check, not a playtest: input, sound and saving of the
84 substituted MAME/GSport titles still need hands. The dev app refreshed a
v15 install to v16, enabled the collection, laid the configs down and
adopted the pack; the UI itself was not driven (screen locked). The Linux and
Windows labs (both ARM64) are green on build, tests and E2E; no IIGS game has
been launched on Linux.

**Windows, 2026-10-19** (lab, Windows 11 ARM64 under x86/x64 emulation,
`examples/iigs_launch_probe.rs` = Play's own command line): the support
extraction lays down all three emulators and both ROMs; GSport and MAME 0.245
boot their games (MAME headless with `-video none` - the lab has no GPU);
eXo's GSplus 0.14 runs the derived config under SDL's dummy video driver but
crashes in SDL's video init in a session without a desktop, so its window on
a real desktop is still unverified.

### 24. Playlists as files, and "Download playlist" (#43)

`commands/playlist_io.rs` reads a `.txt` (one title per line, `#` comments)
or `.csv` (`title`, optional `collection` and `year`; header optional, `;`
accepted as Excel writes it in many locales; UTF-8 or Windows-1252) and
matches every line per GROUP, over every variant's title - a German title
finds the merged card. Case, typographic quotes, whitespace and a leading or
trailing "The" do not count; when nothing has the title, the part before a
subtitle is tried ("Commander Keen 4"), then a trailing "(1994)" as a year.
**Matching is exact after that, never fuzzy**: a near miss lists as "not
found" with its line number instead of quietly adding a different game.

**About 700 English titles exist in more than one collection** (Phantasmagoria
in four), so a title alone is often ambiguous. The preview dialog shows those
rows with one chip per collection, eXoDOS preselected, plus Skip. A named
collection (id, display name, platform, or the grid's badge label `DOS`/
`Win3x`/...) that has none of the candidates leaves the row unmatched; a year
narrows only when it leaves something. Export writes the same CSV with the
FAMILY id (a GLP row exports as `eXoDOS`) and reads back to the same groups -
a test holds that round trip.

**"Download playlist"** sits in a playlist shelf's menu and in Browse's
playlist header, so eXo's curated lists get it too (the largest, MT-32 with
893 games, plans in a quarter second). Both entry points ask
`playlist_missing_count` first (unpriced, EN semantics) and are disabled with
a hint when it answers 0. **It picks one variant per group** (`pick_variant`): `EN` means
"whatever the user has", so a game installed in any language is skipped;
any other language counts only its own variant and falls back to EN where the
game has none. Prices are `get_game_variants`' own - overlay base included,
bytes the session holds deducted (`deduct_held_bytes`, shared). The queue is
frontend-only (`stores/batchDownloads.ts`, at most four running): every
download polls once a second and every start re-selects the torrent's files.
Waiting games are downloads-store entries with `queued: true`, so the card
says "Queued" and Cancel drops them without asking the backend; the store's
transitions are the queue's clock. A restart drops what has not started -
started downloads resume as always.

**Pausing takes a game out of its torrent's selection and keeps it in the
library** (`pause_download`): the archive, and the shared GameData unless an
active sibling still fetches it, are deselected; `in_library` stays; the
`game_config` key `download_paused` records the intent, because librqbit
persists only the selection and a paused game would otherwise come back from
a restart as a half-done download indistinguishable from a cancelled one.
`pending_downloads` reports such rows as `paused`, the store restores them
without a poll, and `download_game` - which IS resume - clears the key. Only a
game that is really transferring can pause (`isPausable`): once the archive is
complete the poll is what extracts, and stopping it would strand the file.
Resuming goes through the queue's FRONT (`resumeGameDownloads`), so it never
exceeds four running; a queued entry the backend still holds carries `held`
and is cancelled there too, while a plain queued one is dropped locally. The
global pause (`pauseAllDownloads`) also halts the queue; "Cancel all" empties
the queue first - each cancelled slot would otherwise start the next game.
Torrent-level pause and a zero rate limit were rejected: both stop preview
streams, the Reading Room and seeding with the downloads.

### 25. Multi-select works on ONE list at a time

`stores/selection.ts` holds the selected cards of exactly one list - scope
`browse` (grid or list, the same rows) or `shelf:<key>` for a My Library
shelf (`recent`, `favorites`, `installed`, `pl-<id>`). A game can sit in
several shelves at once, and a selection spanning them would act on rows the
user cannot see together, so picking in another list starts over; a tab or
Browse-filter change clears it. Cmd/Ctrl-click toggles, Shift-click takes the
range from the last single pick in on-screen order, and in Select mode every
click does - otherwise a click still opens the panel (`onPick` returns true
when it consumed the click). The selection keeps `GameRef`s, not ids, so the
bar can tell what to download and whether "Favorite" or "Unfavorite" applies;
a rendered card's group state comes from its language map, because the card's
own row may be the one variant not installed.

**"Select all" in Browse asks the backend** (`get_game_refs`): the same
`build_where_clause` as `get_games`, without paging, so it selects exactly
what the grid would page through - a filter that matched a German title still
selects the merged card. A frame (`components/marquee.ts`) only ever sees
rendered cards: it starts on free space inside a `[data-select-zone]`,
measures every `[data-game-id]` of that zone once in content coordinates and
scrolls at the edges without re-measuring. Bulk writes are one transaction
each (`set_playlist_membership_many`, `set_favorites`); favorites are SET,
never toggled - toggling a mixed selection flips it instead of unifying it.
Cards track their favorite flag themselves, so a bulk change is announced
(`favoriteChange`) rather than waiting for a refetch.

**My Library shelves fold from their header** (`LibraryShelf.tsx`,
`stores/shelves.ts`). `collapsed_shelves` stores the FOLDED keys, so a new
playlist starts open, and `deletePlaylist` drops its key - without
AUTOINCREMENT SQLite hands the highest id to the next playlist, which would
start folded. Alt/Option-click applies the new state to every shelf key,
rendered or not. A search shows every shelf with hits open and never writes;
folds made meanwhile end with the query. A fold clears a selection in that
shelf's scope, whatever caused it. Shelf bodies wait for the stored state (no
open-then-fold flash), and a click before it arrived writes nothing - it
would replace the stored list.

### 26. Kids mode: one door, held shut in the backend

With kids mode on, every start is locked (`commands/kids.rs`, the static
`LOCKED`, set in `setup` from `kids_mode`) and the shell renders only
`KidsScreen`: the installed games of ONE user playlist (`kids_playlist`, a
normal playlist marked by a config key, so menus, shelves, import and
"Download playlist" all work on it unchanged), a click starts one, Unlock asks
for the PIN. The screen has no tabs, search, top bar, panel or menus - a
blocklist of controls would have to grow with every feature, a screen that
shows nothing else does not. The backend holds the same line:
`ensure_unlocked()` heads every command that downloads, deletes, writes
settings or user state, or changes the setup (the startup scan runs locked,
adoption does not), `set_config` refuses every `kids_*` key, and `launch_game`
starts only kids-playlist games while locked - a control the screen forgot to
hide still does nothing. The download queue (`batchDownloads.ts`) starts
nothing while locked and goes on when the lock lifts; what is already
running finishes, which is why the kids screen reloads on library changes. Release builds have no devtools, so the frontend is not
the hole; the guards are for our own mistakes.

Each merged card starts the `kids_language` variant if installed, else
English, else any installed one (`launch_variant`); not-installed games are
not shown. The PIN (4-8 digits) is stored as `salt$sha256(salt||pin)` and is
a child lock, not security: anyone with the DB can turn the mode off, and a
digit PIN is brute-forced offline in no time. What makes guessing in the UI
pointless is the wait after the fifth miss (`backoff_secs`: 30 s, doubling,
at most 15 min), persisted in `kids_failures`/`kids_retry_at` so a restart
does not reset it. A forgotten PIN is `--reset-kids-mode` (README); a running
instance only hears it through the single-instance callback, which emits
`kids-mode-reset`. Deleting the kids playlist turns the mode off - it cannot
stay locked onto a list that is gone.

Settings → Kids Mode is a status row with dialogs. Every user playlist's ⋯
menu offers "Use for kids mode…", which opens that page through the same
handler as its playlist select (`requestKidsPlaylist`, taken once):
preselected while off, switched at once while on. Turn on asks for the PIN
twice and locks immediately - Settings closes first, because the locked shell
unmounts it without resetting `showSettings` and the next unlock would reopen
it. All four PIN prompts are `PinDialog.tsx`, and every check (unlock, change,
turn off) goes through `try_pin`, so all count toward the one wait. Unlock and
Turn off submit by themselves once the field holds as many digits as the PIN
(`kids_pin_length`, written with the PIN, and learned at the first right entry
of a PIN stored without it); a wrong one is one try like any other. Checking
at every length from 4 to 8 instead would make each keystroke a counted miss.
Change PIN has three fields and waits for Enter. The kids
screen shows the latest-played group first (any variant's `last_played`), the
never played in playlist order, and reloads on `game-exited`.

## Conventions

- **Every Tauri command that touches the DB, filesystem, or network MUST be
  `async fn`.** Non-async commands execute on the NATIVE MAIN THREAD - a
  sync command waiting on the DbState mutex (or extracting a ZIP, walking a
  dir, parsing a torrent) freezes all input while the webview keeps
  painting. This shipped as a systemic bug through v0.8.0 (launch_game did
  zip extraction on main). Only pure in-memory getters may stay sync.
- **Tauri invoke args are camelCase in JS**, snake_case in Rust. `getGames(page, perPage)` → `invoke("get_games", { page, perPage })`. This is in memory as `feedback_tauri_args`.
- **SolidJS**: use `createSignal` + derived getters, not `createMemo` unless the computation is expensive. Stores for cross-component state.
- **Don't add comments to untouched code.** Only comment genuinely non-obvious logic in code you're changing.
- **Comments state the contract and the invariant, not the history.** A
  function doc is at most four lines; measurements, incidents and rejected
  alternatives go to `docs/DECISIONS.md` or the numbered sections of this
  file, referenced as `(§N)`. No "used to", "an earlier version", "observed".
- **Small, focused edits.** Don't refactor beyond the ask. The codebase has been iterated on heavily and most choices are deliberate.
- **When in doubt about a design decision, check this file first** - most recurring questions are answered above.
