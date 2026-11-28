//! Catalogue-wide path-compatibility sweep over every archive's real file list.
//! Not part of the normal run (needs the listings `examples/archive_listings`
//! harvests from the torrents):
//!
//!   EXODIUM_LISTINGS=<dir with *.jsonl> cargo test path_sweep -- --ignored --nocapture
//!
//! Every finding goes to `$EXODIUM_SWEEP_OUT` (default `target/path_sweep.tsv`),
//! a per-class summary to stdout. Run it on Linux: the emulators' `stat()` is
//! case-sensitive there, and `resolve_ignoring_case` only has work to do on a
//! case-sensitive filesystem.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use super::collections::{collection_game_prefix, collection_lang_dir, collection_rel_zip};
use super::games::patch_dosbox_conf;

struct Listing {
    files: Vec<String>,
    dirs: Vec<String>,
}

struct Finding {
    class: &'static str,
    pack: String,
    game: String,
    detail: String,
}

fn load_listings(dir: &Path) -> HashMap<String, Listing> {
    let mut out = HashMap::new();
    for entry in fs::read_dir(dir).expect("EXODIUM_LISTINGS is not a directory").flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let pack = path.file_stem().unwrap().to_string_lossy().into_owned();
        for line in fs::read_to_string(&path).unwrap().lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            let strings = |key: &str, nested: bool| -> Vec<String> {
                v[key]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|e| if nested { e[0].as_str() } else { e.as_str() })
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let zip = v["zip"].as_str().unwrap_or_default();
            out.insert(format!("{pack}|{zip}"), Listing { files: strings("entries", true), dirs: strings("dirs", false) });
        }
    }
    out
}

// ── Archive-name hazards (every collection, listing only) ───────────────────

const RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// What breaks when this archive is extracted on a platform that is not the
/// one it was packed on. One finding per class and archive.
fn name_hazards(pack: &str, zip: &str, listing: &Listing, out: &mut Vec<Finding>) {
    let mut seen: BTreeMap<&'static str, (usize, String)> = BTreeMap::new();
    let mut note = |class: &'static str, example: &str| {
        let slot = seen.entry(class).or_insert((0, example.to_string()));
        slot.0 += 1;
    };
    let mut folded: HashMap<String, &str> = HashMap::new();
    let zip_parent = zip.rsplit_once('/').map(|(p, _)| p.len()).unwrap_or(0);
    for name in listing.files.iter().map(String::as_str).chain(listing.dirs.iter().map(|d| d.trim_end_matches('/'))) {
        if name.contains('\\') {
            note("BACKSLASH_IN_NAME", name);
        }
        for comp in name.split('/') {
            if comp.chars().any(|c| "<>:\"|?*".contains(c) || (c as u32) < 0x20) {
                note("WIN_ILLEGAL_CHAR", name);
            }
            if comp.ends_with(' ') || comp.ends_with('.') {
                note("WIN_TRAILING_SPACE_OR_DOT", name);
            }
            let stem = comp.split('.').next().unwrap_or("").to_ascii_lowercase();
            if RESERVED.contains(&stem.as_str()) {
                note("WIN_RESERVED_NAME", name);
            }
            if comp.len() > 255 {
                note("COMPONENT_OVER_255_BYTES", name);
            }
        }
        // 60 = a typical data dir, which the long-path form copes with; the
        // finding names what Explorer and most tools still cannot open.
        if 60 + zip_parent + 1 + name.len() > 259 {
            note("OVER_MAX_PATH", name);
        }
        let key = name.to_lowercase();
        match folded.get(key.as_str()) {
            Some(first) if *first != name => note("CASE_COLLISION", &format!("{first} | {name}")),
            Some(_) => {}
            None => {
                folded.insert(key, name);
            }
        }
    }
    for (class, (count, example)) in seen {
        out.push(Finding { class, pack: pack.into(), game: zip.into(), detail: format!("{count}x, e.g. {example}") });
    }
}

// ── Exact-case path resolution ───────────────────────────────────────────────

#[derive(Debug, PartialEq, Clone, Copy)]
enum Found {
    Exact,
    CaseOnly,
    Missing,
}

/// Walk `path` the way a case-sensitive `stat()` would, reporting whether it
/// only resolves through a case difference.
fn lookup(path: &Path) -> (Found, PathBuf) {
    let mut cur = PathBuf::new();
    let mut result = Found::Exact;
    for comp in path.components() {
        let Component::Normal(name) = comp else {
            cur.push(comp);
            continue;
        };
        let dir = if cur.as_os_str().is_empty() { Path::new(".") } else { cur.as_path() };
        let names: Vec<_> = fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.file_name()).collect()).unwrap_or_default();
        if names.iter().any(|n| n == name) {
            cur.push(name);
        } else if let Some(n) = names.iter().find(|n| n.to_string_lossy().eq_ignore_ascii_case(&name.to_string_lossy())) {
            result = Found::CaseOnly;
            cur.push(n);
        } else {
            return (Found::Missing, path.to_path_buf());
        }
    }
    (result, cur)
}

// ── Patched-conf checks (DOS family and eXoWin3x) ────────────────────────────

fn tokenize(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quoted, mut any) = (String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// `(is_imgmount, drive, path arguments)` of a mount line.
fn mount_args(line: &str) -> Option<(bool, char, Vec<String>)> {
    let tokens = tokenize(line);
    let cmd = tokens.first()?.to_ascii_lowercase();
    if cmd != "mount" && cmd != "imgmount" {
        return None;
    }
    let drive = tokens.get(1)?.chars().next()?.to_ascii_lowercase();
    let mut paths = Vec::new();
    let mut it = tokens[2..].iter();
    while let Some(tok) = it.next() {
        if let Some(opt) = tok.strip_prefix('-') {
            if ["t", "fs", "size", "freesize", "label", "o"].contains(&opt.to_ascii_lowercase().as_str()) {
                it.next();
            }
            continue;
        }
        paths.push(tok.clone());
    }
    Some((cmd == "imgmount", drive, paths))
}

fn autoexec_lines(conf: &str) -> Vec<String> {
    let Some(body) = conf.split("[autoexec]").nth(1) else { return Vec::new() };
    body.lines()
        .map(|l| l.trim().trim_start_matches('@').trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

/// Mount arguments of the patched conf against the real tree.
fn check_mounts(patched: &str, root: &Path, found: &mut Vec<(&'static str, String)>) {
    let root_str = root.to_string_lossy().replace('\\', "/");
    for line in autoexec_lines(patched) {
        let Some((img, _drive, paths)) = mount_args(&line) else { continue };
        if root_str.contains(' ') {
            if let Some(pos) = line.find(&root_str) {
                if !line[..pos].ends_with('"') {
                    found.push(("UNQUOTED_SPACE_IN_MOUNT", line.clone()));
                }
            }
        }
        for p in paths {
            if p.starts_with(".\\") || p.starts_with("./") {
                found.push(("RELATIVE_HOST_PATH_LEFT", line.clone()));
                continue;
            }
            if !p.replace('\\', "/").starts_with(&root_str) {
                continue; // guest-side path
            }
            if !img && (p.ends_with('/') || p.ends_with('\\')) {
                found.push(("TRAILING_SEPARATOR_ON_MOUNT", line.clone()));
            }
            let (state, _) = lookup(Path::new(p.trim_end_matches(['/', '\\'])));
            match (state, img) {
                (Found::Exact, _) => {}
                (Found::CaseOnly, false) => found.push(("MOUNT_TARGET_ONLY_IN_OTHER_CASE", line.clone())),
                (Found::CaseOnly, true) => found.push(("IMAGE_ONLY_IN_OTHER_CASE", line.clone())),
                (Found::Missing, false) => found.push(("MOUNT_TARGET_MISSING", line.clone())),
                (Found::Missing, true) => found.push(("IMAGE_MISSING", line.clone())),
            }
        }
    }
}

const INTERNAL: &[&str] = &[
    "aspect", "mixer", "keyb", "config", "set", "path", "cls", "echo", "pause", "rem", "mode", "ver", "mem", "type",
    "dir", "del", "copy", "ren", "md", "mkdir", "rd", "choice", "if", "for", "goto", "label", "vol", "date", "time",
    "cycles", "intro", "speed", "imgmount", "mount", "exit", "lfn", "ipx", "ipxnet", "serial", "call",
];

/// Follow the autoexec's `cd` chain on the patched mounts and require the
/// first command that names a file to exist. Heuristic: a miss is a lead, not
/// a verdict (eXo utilities live on the guest PATH).
fn check_launch(patched: &str) -> Option<(&'static str, String)> {
    let mut mounts: HashMap<char, PathBuf> = HashMap::new();
    let mut cwd: HashMap<char, PathBuf> = HashMap::new();
    let mut drive = 'z';
    let ci_child = |dir: &Path, name: &str| -> Option<PathBuf> {
        fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name()).find(|n| n.to_string_lossy().eq_ignore_ascii_case(name)).map(|n| dir.join(n))
    };
    let mut path_dirs: Vec<PathBuf> = Vec::new();
    for line in autoexec_lines(patched) {
        let lower = line.to_ascii_lowercase();
        if let Some((_, d, paths)) = mount_args(&line) {
            if let Some(p) = paths.first() {
                let (state, real) = lookup(Path::new(p.trim_end_matches(['/', '\\'])));
                if state != Found::Missing && real.is_dir() {
                    mounts.insert(d, real.clone());
                    cwd.insert(d, real);
                }
            }
            continue;
        }
        let path_value = lower.strip_prefix("set path=").or_else(|| lower.strip_prefix("path=")).or_else(|| lower.strip_prefix("path "));
        if let Some(value) = path_value {
            path_dirs.clear();
            for entry in value.split(';').filter(|e| !e.is_empty()) {
                let (d, rest) = match entry.split_once(':') {
                    Some((d, r)) if d.len() == 1 => (d.chars().next().unwrap(), r),
                    _ => continue,
                };
                let Some(root) = mounts.get(&d) else { continue };
                let mut at = root.clone();
                let mut ok = true;
                for part in rest.split('\\').filter(|p| !p.is_empty()) {
                    match ci_child(&at, part) {
                        Some(next) => at = next,
                        None => {
                            ok = false;
                            break;
                        }
                    }
                }
                if ok {
                    path_dirs.push(at);
                }
            }
            continue;
        }
        if lower.len() == 2 && lower.ends_with(':') {
            drive = lower.chars().next().unwrap();
            continue;
        }
        let (cmd, arg) = match lower.split_once(|c: char| c.is_whitespace()) {
            Some((c, _)) => (c.to_string(), line[c.len()..].trim().to_string()),
            None => (lower.clone(), String::new()),
        };
        // `cd..` and `cd\x` carry the argument in the command token.
        let is_cd = cmd == "cd" || cmd == "chdir" || cmd.starts_with("cd.") || cmd.starts_with("cd\\");
        if is_cd {
            let target = if cmd == "cd" || cmd == "chdir" { arg } else { line[2..].trim().to_string() };
            let Some(root) = mounts.get(&drive).cloned() else { continue };
            let mut dir = if target.starts_with('\\') || target.starts_with('/') { root.clone() } else { cwd.get(&drive).cloned().unwrap_or(root.clone()) };
            // A failing `cd` leaves the directory as it was and the conf runs
            // on: eXo's Win3x template does it on purpose (`cd AchtungS`
            // inside the game dir itself).
            let mut moved = dir.clone();
            let mut ok = true;
            for part in target.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".") {
                if part == ".." {
                    if moved != root {
                        moved.pop();
                    }
                } else if let Some(next) = ci_child(&moved, part) {
                    moved = next;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok {
                dir = moved;
            }
            cwd.insert(drive, dir);
            continue;
        }
        if cmd == "win" {
            let tok = arg.split_whitespace().find(|t| !t.eq_ignore_ascii_case("runexit") && !t.starts_with('/')).unwrap_or("");
            let has_ext = tok.rsplit(['\\', '/', ':']).next().is_some_and(|leaf| leaf.contains('.'));
            if has_ext && !tok.starts_with('.') && !mounts.is_empty() {
                let missing = if tok.contains('\\') || tok.contains(':') {
                    let (d, rest) = match tok.split_once(':') {
                        Some((d, p)) if d.len() == 1 => (d.chars().next().unwrap().to_ascii_lowercase(), p),
                        _ => (drive, tok),
                    };
                    mounts.get(&d).is_some_and(|root| {
                        let mut at = root.clone();
                        rest.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".").any(|part| match ci_child(&at, part) {
                            Some(next) => {
                                at = next;
                                false
                            }
                            None => true,
                        })
                    })
                } else {
                    // Found through the guest PATH, which names the game's
                    // own folders: anywhere under a mount counts.
                    !mounts.values().any(|root| contains_ci(root, tok, 6))
                };
                if missing {
                    return Some(("LAUNCH_TARGET_MISSING", line));
                }
            }
            continue;
        }
        let first = if ["loadfix", "lh", "loadhigh", "call"].contains(&cmd.as_str()) {
            arg.split_whitespace().find(|t| !t.starts_with('-')).unwrap_or("").to_string()
        } else {
            cmd.clone()
        };
        if first.is_empty() || first.contains('=') || first.starts_with("echo") || (cmd != "call" && INTERNAL.contains(&first.as_str())) {
            continue;
        }
        if cmd == "boot" || first == "boot" {
            return None;
        }
        let Some(base) = cwd.get(&drive).cloned() else { continue };
        let named_file = cmd == "call" || first.contains('.') || first.contains('\\');
        let mut dir = base;
        let mut parts: Vec<&str> = first.split(['\\', '/']).filter(|p| !p.is_empty() && *p != ".").collect();
        let leaf = parts.pop().unwrap_or("");
        if first.starts_with('\\') {
            if let Some(root) = mounts.get(&drive) {
                dir = root.clone();
            }
        }
        let mut walked = true;
        for part in parts {
            match ci_child(&dir, part) {
                Some(next) => dir = next,
                None => {
                    walked = false;
                    break;
                }
            }
        }
        let leaf_l = leaf.to_ascii_lowercase();
        let has_file = |dir: &Path| {
            fs::read_dir(dir).ok().is_some_and(|rd| {
                rd.flatten().any(|e| {
                    let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                    let stem = n.rsplit_once('.').map(|(s, _)| s).unwrap_or(&n);
                    let ext = n.rsplit_once('.').map(|(_, x)| x).unwrap_or("");
                    n == leaf_l || (stem == leaf_l && ["bat", "exe", "com"].contains(&ext))
                })
            })
        };
        // A bare name is also looked up along the guest PATH.
        let bare = !first.contains('\\') && !first.contains('/');
        let hit = (walked && has_file(&dir)) || (bare && path_dirs.iter().any(|d| has_file(d)));
        if hit {
            return None;
        }
        if named_file {
            return Some(("LAUNCH_TARGET_MISSING", line));
        }
    }
    None
}

fn contains_ci(dir: &Path, name: &str, depth: u32) -> bool {
    let Ok(rd) = fs::read_dir(dir) else { return false };
    for e in rd.flatten() {
        if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return true;
        }
        if depth > 0 && e.path().is_dir() && contains_ci(&e.path(), name, depth - 1) {
            return true;
        }
    }
    false
}

// ── The sweep ─────────────────────────────────────────────────────────────────

fn pack_of(source: &str) -> Option<&'static str> {
    Some(match source {
        "eXoDOS" => "exodos",
        "eXoDOS_GLP" => "glp",
        "eXoDOS_SLP" => "slp",
        "eXoDOS_PLP" => "plp",
        "eXoWin3x" => "win3x",
        _ => return None,
    })
}

fn read_conf(archives: &mut [zip::ZipArchive<fs::File>], rel: &str) -> Option<String> {
    for archive in archives {
        if let Ok(mut f) = archive.by_name(rel) {
            let mut bytes = Vec::new();
            f.read_to_end(&mut bytes).ok()?;
            return Some(bytes.iter().map(|&b| b as char).collect());
        }
    }
    None
}

#[test]
#[ignore = "needs EXODIUM_LISTINGS, see the module doc"]
fn path_sweep() {
    let Some(listing_dir) = std::env::var_os("EXODIUM_LISTINGS") else {
        eprintln!("EXODIUM_LISTINGS not set");
        return;
    };
    let listings = load_listings(Path::new(&listing_dir));
    eprintln!("{} archive listings loaded", listings.len());
    let mut findings: Vec<Finding> = Vec::new();

    for (key, listing) in &listings {
        let (pack, zip) = key.split_once('|').unwrap();
        name_hazards(pack, zip, listing, &mut findings);
    }

    let meta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../metadata");
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("catalog.db");
    std::io::copy(
        &mut flate2::read::GzDecoder::new(fs::File::open(meta.join("exodium.db.gz")).unwrap()),
        &mut fs::File::create(&db_path).unwrap(),
    )
    .unwrap();
    let mut confs: Vec<_> = ["eXoDOS_configs.zip", "GLP_configs.zip", "SLP_configs.zip", "PLP_configs.zip", "Win3x_configs.zip"]
        .iter()
        .map(|n| zip::ZipArchive::new(fs::File::open(meta.join(n)).unwrap()).unwrap())
        .collect();

    let conn = rusqlite::Connection::open(&db_path).unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT title, torrent_source, application_path, dosbox_conf, shortcode FROM games \
             WHERE dosbox_conf IS NOT NULL AND shortcode IS NOT NULL",
        )
        .unwrap();
    let rows: Vec<(String, String, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .flatten()
        .collect();

    // eXo's own list of language variants that are patches, and the English
    // trees they sit on, by lowercase top folder.
    let mut overlay_stems: HashMap<String, std::collections::HashSet<String>> = HashMap::new();
    for lang in ["!german", "!spanish", "!polish"] {
        let text = fs::read_to_string(meta.join(format!("multilanguage_{}.txt", lang.trim_start_matches('!')))).unwrap_or_default();
        overlay_stems.insert(lang.to_string(), text.lines().map(|l| l.trim().to_ascii_lowercase()).filter(|l| !l.is_empty()).collect());
    }
    let english: HashMap<String, &Listing> = listings
        .iter()
        .filter(|(k, _)| k.starts_with("exodos|"))
        .filter_map(|(_, l)| Some((l.files.first()?.split('/').next()?.to_ascii_lowercase(), l)))
        .collect();

    // A root with a space: the quoting rule is part of what is checked.
    let root = tmp.path().join("My Games");
    let working = root.join("eXo");
    let (mut swept, mut no_listing) = (0usize, 0usize);
    for (title, source, app, conf_rel, shortcode) in rows {
        let Some(pack) = pack_of(&source) else { continue };
        let stem = app.replace('\\', "/").rsplit('/').next().unwrap_or("").trim_end_matches(".bat").to_string();
        let zip = collection_rel_zip(&source, &stem, Some(&app));
        let Some(listing) = listings.get(&format!("{pack}|{zip}")) else {
            no_listing += 1;
            continue;
        };
        let rel = conf_rel.replace('\\', "/");
        let rel = super::collections::with_canonical_prefix(&rel).unwrap_or(rel);
        let Some(conf) = read_conf(&mut confs, &rel) else {
            findings.push(Finding { class: "CONF_NOT_IN_BUNDLE", pack: pack.into(), game: title, detail: rel });
            continue;
        };

        let prefix = collection_game_prefix(&source);
        let lang = collection_lang_dir(&source);
        let mut dest = root.join(prefix);
        if let Some(ld) = lang {
            dest = dest.join(ld);
        }
        let game_dir = dest.join(&shortcode);

        // Same extraction `extract_game_zip` does: the archive's folder takes
        // the catalogue's spelling when it differs in case only.
        let mut tops: Vec<&str> = listing.files.iter().map(|f| f.split('/').next().unwrap_or("")).collect();
        tops.sort_unstable();
        tops.dedup();
        if tops.iter().any(|t| !t.eq_ignore_ascii_case(&shortcode)) {
            findings.push(Finding {
                class: "ARCHIVE_FOLDER_NOT_THE_SHORTCODE",
                pack: pack.into(),
                game: title.clone(),
                detail: format!("{} vs {}", tops.join(","), shortcode),
            });
        } else if tops.iter().any(|t| *t != shortcode) {
            findings.push(Finding { class: "ARCHIVE_FOLDER_DIFFERS_IN_CASE", pack: pack.into(), game: title.clone(), detail: format!("{} vs {}", tops.join(","), shortcode) });
        }
        let realign = |name: &str| -> String {
            if name.eq_ignore_ascii_case(&shortcode) {
                return shortcode.clone();
            }
            match name.split_once('/') {
                Some((first, rest)) if first.eq_ignore_ascii_case(&shortcode) => format!("{shortcode}/{rest}"),
                _ => name.to_string(),
            }
        };
        // An overlay variant (§10a) is the English tree plus the patch.
        let base = lang
            .filter(|ld| overlay_stems.get(*ld).is_some_and(|set| set.contains(&stem.to_ascii_lowercase())))
            .and_then(|_| english.get(&shortcode.to_ascii_lowercase()).copied());
        let _ = fs::create_dir_all(&working);
        for l in base.into_iter().chain([listing]) {
            let parents = l.files.iter().map(|f| f.rsplit_once('/').map(|(d, _)| d).unwrap_or(""));
            for d in l.dirs.iter().map(|d| d.trim_end_matches('/')).chain(parents) {
                if !d.is_empty() {
                    let _ = fs::create_dir_all(dest.join(realign(d)));
                }
            }
            for f in &l.files {
                let _ = fs::File::create(dest.join(realign(f)));
            }
        }
        let conf_path = root.join(&rel);
        fs::create_dir_all(conf_path.parent().unwrap()).unwrap();
        fs::write(&conf_path, conf.as_bytes()).unwrap();

        let game_folder = prefix.split('/').nth(1).unwrap_or("eXoDOS");
        let lp_info = lang.map(|ld| (shortcode.as_str(), ld, game_folder, game_dir.as_path()));
        match patch_dosbox_conf(&conf_path, &working, lp_info, true) {
            Err(e) => findings.push(Finding { class: "PATCH_ERROR", pack: pack.into(), game: title.clone(), detail: e }),
            Ok(patched_path) => {
                let patched = fs::read_to_string(&patched_path).unwrap_or_default();
                let mut found = Vec::new();
                check_mounts(&patched, &working, &mut found);
                if let Some(f) = check_launch(&patched) {
                    found.push(f);
                }
                for (class, detail) in found {
                    findings.push(Finding { class, pack: pack.into(), game: title.clone(), detail });
                }
            }
        }
        let _ = fs::remove_dir_all(&root);
        swept += 1;
    }
    eprintln!("{swept} games swept, {no_listing} without a listing");

    let out = std::env::var_os("EXODIUM_SWEEP_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/path_sweep.tsv"));
    findings.sort_by(|a, b| (a.class, &a.pack, &a.game).cmp(&(b.class, &b.pack, &b.game)));
    let mut tsv = String::new();
    let mut summary: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for f in &findings {
        tsv.push_str(&format!("{}\t{}\t{}\t{}\n", f.class, f.pack, f.game, f.detail.replace('\n', " ")));
        *summary.entry((f.class, f.pack.as_str())).or_default() += 1;
    }
    fs::write(&out, tsv).unwrap();
    for ((class, pack), n) in summary {
        eprintln!("{n:>6}  {class:<36} {pack}");
    }
    eprintln!("report: {}", out.display());
}
