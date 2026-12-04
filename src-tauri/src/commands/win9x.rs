//! eXoWin9x: launch pipeline for games that boot Windows 95/98 from VHDs.
//! The support payload (parent OS images + emulators) is `WIN9X_SUPPORT`
//! in `support_files.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;

use tauri::{AppHandle, Manager, State};

use super::TorrentState;
use crate::models::Game;

/// Support files a game of the given dosbox_variant needs before launch.
/// x98 (DOSBox-X) games read the x98 tree; every 86Box flavor reads 86Box98.
/// The soundfont is the marker of the 1995-1997 layout (netboot folder, new
/// x98 build): an install from the 1994-1996 pack lacks it, and its support
/// files are fetched again as a unit.
pub(crate) fn win9x_support_ready(torrent_root: &Path, variant: Option<&str>) -> bool {
    let layout_current = torrent_root.join("eXo/emulators/dosbox/SoundCanvas.sf2").exists();
    let parent = match variant {
        Some(v) if v.starts_with("86box") => "eXo/emulators/86Box98/parent",
        _ => "eXo/emulators/dosbox/x98/parent",
    };
    layout_current && torrent_root.join(parent).exists()
}

/// A `.\`-relative HOST token of a play.conf as DOSBox-X can open it on a
/// case-sensitive filesystem: the confs spell one parent VHD `Win98jap`,
/// `win98jap` and `win98Jap`. A file that does not exist yet (vhdmake creates
/// it) takes its directory's spelling. `None` leaves the token as authored.
fn host_token(exo_dir: &Path, body: &str) -> Option<String> {
    let target = exo_dir.join(body.replace('\\', "/"));
    let found = super::games::resolve_ignoring_case(&target).or_else(|| {
        let parent = super::games::resolve_ignoring_case(target.parent()?)?;
        let leaf = target.file_name()?;
        parent.is_dir().then(|| parent.join(leaf))
    })?;
    let rel = found.strip_prefix(exo_dir).ok()?;
    Some(format!("./{}", rel.to_string_lossy().replace('\\', "/")))
}

/// The one rewrite in a verbatim play.conf, plus the G: folder it reads.
fn patch_play_conf(content: &str, exo_dir: &Path) -> Result<String, String> {
    if content.to_ascii_lowercase().contains("netboot") {
        write_solo_netboot(exo_dir)?;
    }
    let patched = super::games::rewrite_host_paths(content, &|body| {
        host_token(exo_dir, body).unwrap_or_else(|| format!(".\\{}", body))
    });
    Ok(extract_zip_mounts(&patched, exo_dir))
}

// ── Launch ───────────────────────────────────────────────────────────────────

/// How a resolved engine is invoked: a binary on disk, or DOSBox-X's Flatpak
/// on Linux (no official Linux binaries exist for DOSBox-X).
pub(crate) enum EngineCmd {
    Direct(PathBuf),
    Flatpak(&'static str),
}

impl EngineCmd {
    /// Build a Command; `grant` is a directory the Flatpak sandbox must see.
    pub(crate) fn command(&self, grant: &Path) -> (Command, PathBuf) {
        match self {
            EngineCmd::Direct(bin) => (Command::new(bin), bin.clone()),
            EngineCmd::Flatpak(id) => {
                let mut cmd = Command::new("flatpak");
                cmd.arg("run")
                    .arg(format!("--filesystem={}", grant.display()))
                    .arg(id);
                (cmd, PathBuf::from("flatpak"))
            }
        }
    }
}

/// A Command for console helpers (`where`, `powershell`) that does not flash
/// a console window under a GUI-subsystem exe.
pub(crate) fn hidden_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub(crate) fn binary_exists_on_path(name: &str) -> bool {
    let checker = if cfg!(windows) { "where" } else { "which" };
    hidden_command(checker)
        .arg(name)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Bundled-resource probe: <resource_dir>/<sub>, falling back to the dev
/// tree's src-tauri/resources/<sub> (same convention as resolve_dosbox).
fn resource_candidate(app: &AppHandle, sub: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(res) = app.path().resource_dir() {
        candidates.push(res.join(sub));
    }
    if let Some(res) = crate::commands::paths::RESOURCE_DIR.get() {
        candidates.push(res.join(sub));
    }
    // Dev builds: the emulators are no longer in bundle.resources, so tauri
    // does not stage them into target/debug - probe the dev tree directly
    // (get-emulators.sh fills src-tauri/resources/).
    if cfg!(debug_assertions) {
        candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("resources").join(sub));
    }
    candidates.into_iter().find(|p| p.exists())
}

/// `<data_dir>/content/emulators/<sub>` if present. A filesystem check, not
/// the ledger: a factory reset keeps `content/` but clears the ledger.
pub(crate) fn pack_candidate(data_dir: &str, sub: &str) -> Option<PathBuf> {
    if data_dir.is_empty() {
        return None;
    }
    let p = Path::new(data_dir).join("content/emulators").join(sub);
    p.exists().then_some(p)
}

/// Resolve a possibly bare command name to its absolute PATH location.
#[cfg(target_os = "linux")]
fn absolutize_on_path(bin: &Path) -> Option<PathBuf> {
    if bin.is_absolute() {
        return Some(bin.to_path_buf());
    }
    let out = Command::new("which").arg(bin).output().ok()?;
    let resolved = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!resolved.is_empty()).then(|| PathBuf::from(resolved))
}

/// Does this binary carry CAP_NET_RAW? Asked of the file, not our process:
/// the capability sits on the emulator, and Exodium itself never has it.
#[cfg(target_os = "linux")]
fn has_cap_net_raw(bin: &Path) -> bool {
    let Some(abs) = absolutize_on_path(bin) else { return false };
    // getcap lives in /usr/sbin on Debian-family systems, which is not on a
    // desktop user's PATH. Missing everywhere = treat as "no capability".
    ["getcap", "/usr/sbin/getcap", "/sbin/getcap"].iter().any(|g| {
        Command::new(g)
            .arg(&abs)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains("cap_net_raw"))
            .unwrap_or(false)
    })
}

/// A system DOSBox-X holding CAP_NET_RAW, the only binary pcap can run
/// through: a file capability on the pack's AppImage breaks its bundled
/// libraries (secure-execution mode) and dies with the next pack update.
#[cfg(target_os = "linux")]
fn path_dosbox_x_with_cap() -> Option<PathBuf> {
    let abs = absolutize_on_path(Path::new("dosbox-x"))?;
    has_cap_net_raw(&abs).then_some(abs)
}

/// Is the DOSBox-X Flatpak installed? (Linux fallback of last resort.)
fn flatpak_dosbox_x_available() -> bool {
    Command::new("flatpak")
        .args(["info", "com.dosbox_x.DOSBox-X"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// DOSBox-X for x98 games: eXo's own build on Windows; elsewhere the
/// emulator pack, then the old bundled copy, then PATH, then Flatpak (§16).
fn resolve_dosbox_x(app: &AppHandle, torrent_root: &Path, data_dir: &str) -> Option<EngineCmd> {
    if cfg!(windows) {
        let exo_build = torrent_root.join("eXo/emulators/dosbox/x98/dosbox-x.exe");
        if exo_build.exists() {
            return Some(EngineCmd::Direct(exo_build));
        }
    }
    // A system copy already holding CAP_NET_RAW outranks the pack: the user
    // set it up for pcap multiplayer, and the pack's AppImage cannot carry
    // the capability (see path_dosbox_x_with_cap).
    #[cfg(target_os = "linux")]
    if let Some(bin) = path_dosbox_x_with_cap() {
        return Some(EngineCmd::Direct(bin));
    }
    let packed = if cfg!(target_os = "macos") {
        pack_candidate(data_dir, "dosbox-x/dosbox-x.app/Contents/MacOS/dosbox-x")
    } else if cfg!(target_os = "linux") {
        pack_candidate(data_dir, "dosbox-x/DOSBox-X.AppImage")
    } else {
        None
    };
    if let Some(bin) = packed {
        return Some(EngineCmd::Direct(bin));
    }
    let bundled = if cfg!(target_os = "macos") {
        resource_candidate(app, "dosbox-x/dosbox-x.app/Contents/MacOS/dosbox-x")
    } else {
        None
    };
    if let Some(bin) = bundled {
        return Some(EngineCmd::Direct(bin));
    }
    if binary_exists_on_path("dosbox-x") {
        return Some(EngineCmd::Direct(PathBuf::from("dosbox-x")));
    }
    if cfg!(target_os = "linux") && flatpak_dosbox_x_available() {
        return Some(EngineCmd::Flatpak("com.dosbox_x.DOSBox-X"));
    }
    None
}

/// 86Box for 86box* games: eXo's own build on Windows, the pack elsewhere,
/// PATH as fallback. Nothing is bundled (§16).
fn resolve_86box(app: &AppHandle, torrent_root: &Path, data_dir: &str) -> Option<EngineCmd> {
    if cfg!(windows) {
        let exo_build = torrent_root.join("eXo/emulators/86Box98/86Box.exe");
        if exo_build.exists() {
            return Some(EngineCmd::Direct(exo_build));
        }
    }
    let sub = if cfg!(target_os = "macos") {
        Some("86box/86Box.app/Contents/MacOS/86Box")
    } else if cfg!(target_os = "linux") {
        Some("86box/86Box.AppImage")
    } else {
        None
    };
    if let Some(sub) = sub {
        if let Some(bin) = pack_candidate(data_dir, sub) {
            return Some(EngineCmd::Direct(bin));
        }
        if let Some(bin) = resource_candidate(app, sub) {
            return Some(EngineCmd::Direct(bin));
        }
    }
    if binary_exists_on_path("86Box") {
        return Some(EngineCmd::Direct(PathBuf::from("86Box")));
    }
    None
}

/// Which emulator pack a variant needs (auto-queue and panel button). None
/// for pcbox (not shipped) and on Windows (eXo's payload carries both).
pub(crate) fn emulator_pack_for_variant(variant: Option<&str>) -> Option<&'static str> {
    match variant {
        Some("pcbox") => None,
        Some(v) if v.starts_with("86box") => Some("86box"),
        _ => Some("dosbox-x"),
    }
}

/// Would launching this variant find its emulator right now? Wraps the same
/// resolvers `launch_win9x_game` uses, so the auto-queue and the panel note
/// can never disagree with what launch would actually do.
pub(crate) fn win9x_engine_resolvable(
    app: &AppHandle,
    torrent_root: &Path,
    data_dir: &str,
    variant: Option<&str>,
) -> bool {
    match variant {
        Some("pcbox") => false,
        Some(v) if v.starts_with("86box") => resolve_86box(app, torrent_root, data_dir).is_some(),
        _ => resolve_dosbox_x(app, torrent_root, data_dir).is_some(),
    }
}

/// Per-variant 86Box wiring, from eXo's 9xlaunch86Box*.bat files: which
/// disposable child VHD to recreate, off which parent, and which per-game
/// cfg to copy into the emulator dir.
fn e86box_variant_files(variant: &str) -> (&'static str, &'static str, &'static str) {
    match variant {
        "86boxME" => ("ME-C.vhd", "ME-P.vhd", "play.cfg"),
        "86boxP2" => ("W98-C.vhd", "W98-P2.vhd", "play.cfg"),
        "86boxNetHost" => ("W98-Host.vhd", "W98-NetHost.vhd", "Host.cfg"),
        "86boxNetJoin" => ("W98-Join.vhd", "W98-NetJoin.vhd", "Join.cfg"),
        _ => ("W98-C.vhd", "W98-P.vhd", "play.cfg"),
    }
}

/// The two files eXo's launcher writes into the G: folder before every
/// single-copy start (Start-9xGame.ps1): a computer name for regedit and a
/// NET.BAT with no network setup. The conf reads both there; without them
/// Windows boots with whatever name the last run left behind. The name is
/// stable per install, like eXo's, which hashes the machine GUID.
fn solo_netboot_files(seed: &str) -> (String, String) {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(seed.as_bytes());
    let name = format!("EXO-{:02X}{:02X}{:02X}", digest[0], digest[1], digest[2]);
    let reg = format!(
        "REGEDIT4\r\n\r\n\
         [HKEY_LOCAL_MACHINE\\System\\CurrentControlSet\\Control\\ComputerName\\ComputerName]\r\n\
         \"ComputerName\"=\"{name}\"\r\n\r\n\
         [HKEY_LOCAL_MACHINE\\System\\CurrentControlSet\\Services\\VxD\\VNETSUP]\r\n\
         \"ComputerName\"=\"{name}\"\r\n"
    );
    (reg, "@echo off\r\nrem single-player game - no network\r\n".to_string())
}

fn write_solo_netboot(exo_dir: &Path) -> Result<(), String> {
    let dir = exo_dir.join("emulators/dosbox/netboot");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
    let (reg, bat) = solo_netboot_files(&exo_dir.to_string_lossy());
    for (name, body) in [("COMPNAME.REG", reg), ("NET.BAT", bat)] {
        std::fs::write(dir.join(name), body).map_err(|e| format!("Failed to write {name}: {e}"))?;
    }
    Ok(())
}

/// Case-insensitive lookup of a file name inside a directory (the conf dirs
/// mix "play.cfg"/"Play.cfg" and the pack was authored case-insensitively).
fn find_file_ci(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.exists() {
        return Some(direct);
    }
    let lower = name.to_ascii_lowercase();
    std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok()).find_map(|e| {
        (e.file_name().to_string_lossy().to_ascii_lowercase() == lower).then(|| e.path())
    })
}

/// The one top-level directory a zip wraps everything in, if any. eXo's
/// convention is files at the root; a wrapped zip (Chinese Checkers) mounts
/// them a level too deep for the guest's desktop shortcut.
fn zip_wrapper_dir(zip_path: &Path) -> Option<String> {
    let file = std::fs::File::open(zip_path).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut wrapper: Option<String> = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).ok()?;
        let name = entry.name().replace('\\', "/");
        let top = name.split('/').next()?.to_string();
        if !name[top.len()..].starts_with('/') {
            return None;
        }
        match &wrapper {
            Some(w) if *w != top => return None,
            Some(_) => {}
            None => wrapper = Some(top),
        }
    }
    wrapper
}

/// Rewrite `MOUNT <letter> "<...>.zip"` to mount an extracted copy beside the
/// zip: a zip mount crashes DOSBox-X in teardown (PhysFS after it is gone),
/// which leaves the save VHD unclosed, and a wrapped zip (`zip_wrapper_dir`)
/// mounts a level too deep (§16).
fn extract_zip_mounts(conf: &str, exo_dir: &Path) -> String {
    let mount_target = |line: &str| -> Option<(String, String)> {
        let trimmed = line.trim_start();
        let rest = trimmed.strip_prefix("MOUNT ").or_else(|| trimmed.strip_prefix("mount "))?;
        let (letter, target) = rest.trim_start().split_once(char::is_whitespace)?;
        let target = target.trim().trim_matches('"');
        target
            .to_ascii_lowercase()
            .ends_with(".zip")
            .then(|| (letter.trim().to_string(), target.to_string()))
    };

    conf.lines()
        .map(|line| {
            let Some((letter, target)) = mount_target(line) else {
                return line.to_string();
            };
            let zip_path = if Path::new(&target).is_absolute() {
                PathBuf::from(&target)
            } else {
                exo_dir.join(target.trim_start_matches("./"))
            };
            let dest = zip_path.with_extension("exodium_mount");
            let inner = match zip_wrapper_dir(&zip_path) {
                Some(wrapper) => dest.join(wrapper),
                None => dest.clone(),
            };
            if !inner.is_dir() {
                let Ok(file) = std::fs::File::open(&zip_path) else {
                    return line.to_string();
                };
                let extracted = zip::ZipArchive::new(file)
                    .and_then(|mut a| a.extract(&dest))
                    .is_ok();
                if !extracted || !inner.is_dir() {
                    let _ = std::fs::remove_dir_all(&dest);
                    return line.to_string();
                }
                log::info!("Extracted {} for mounting as a directory", zip_path.display());
            }
            format!("MOUNT {} \"{}\"", letter, inner.display())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Can this process capture raw packets? Remote multiplayer dials PPTP (GRE),
/// which only DOSBox-X's `pcap` bridge carries; on macOS that needs readable
/// `/dev/bpf*` (§16).
#[cfg(all(unix, not(target_os = "linux")))]
fn can_capture_packets() -> bool {
    (0..4).any(|i| {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!("/dev/bpf{i}"))
            .is_ok()
    })
}

/// Can the emulator we would launch capture? macOS: a child inherits our
/// `/dev/bpf*` access, so probing here answers. Linux: CAP_NET_RAW sits on
/// the emulator FILE, so ask `getcap` about the PATH binary we would run.
#[cfg(unix)]
fn host_can_bridge() -> bool {
    #[cfg(target_os = "linux")]
    {
        path_dosbox_x_with_cap().is_some()
    }
    #[cfg(not(target_os = "linux"))]
    {
        can_capture_packets()
    }
}

/// Can the interface carry a second MAC? Wi-Fi cannot (a station is
/// associated under one address), so the guest's DHCP request is dropped.
#[cfg(unix)]
fn is_wired_interface(name: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Ok(out) = Command::new("networksetup")
            .arg("-listallhardwareports")
            .output()
        else {
            return false;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let mut port = "";
        for line in text.lines() {
            if let Some(p) = line.strip_prefix("Hardware Port:") {
                port = p.trim();
            } else if line.strip_prefix("Device:").map(str::trim) == Some(name) {
                let p = port.to_ascii_lowercase();
                return !["wi-fi", "airport", "bluetooth", "iphone", "thunderbolt bridge"]
                    .iter()
                    .any(|w| p.contains(w));
            }
        }
        false
    }
    #[cfg(not(target_os = "macos"))]
    {
        let base = std::path::Path::new("/sys/class/net").join(name);
        base.exists() && !base.join("wireless").exists() && !base.join("phy80211").exists()
    }
}

/// The host interface to bridge onto, i.e. the one carrying the default route.
/// eXo's confs name a Windows adapter (`realnic = Rea…`), which means nothing
/// here, so pcap needs an explicit local answer.
#[cfg(unix)]
fn default_interface() -> Option<String> {
    let (prog, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
        ("route", &["-n", "get", "default"])
    } else {
        ("ip", &["-o", "route", "get", "1.1.1.1"])
    };
    let out = Command::new(prog).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    if cfg!(target_os = "macos") {
        text.lines()
            .find_map(|l| l.trim().strip_prefix("interface:"))
            .map(|s| s.trim().to_string())
    } else {
        let mut parts = text.split_whitespace();
        while let Some(word) = parts.next() {
            if word == "dev" {
                return parts.next().map(|s| s.to_string());
            }
        }
        None
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Win9xNetworkStatus {
    /// True once the host lets us bridge the guest onto a real interface.
    pub enabled: bool,
    /// False where nothing can be done from inside the app (Flatpak DOSBox-X,
    /// missing PolicyKit) - the UI then shows `manual_hint` instead of a button.
    pub can_enable: bool,
    /// Platform-specific one-liner for what enabling actually grants.
    pub detail: String,
    /// Command to run by hand when `can_enable` is false.
    pub manual_hint: Option<String>,
}

/// Whether eXo's remote-multiplayer titles can reach their IPX gateway, and
/// whether Exodium can obtain that permission for the user.
#[tauri::command]
pub async fn win9x_network_status() -> Result<Win9xNetworkStatus, String> {
    #[cfg(unix)]
    {
        let captures = host_can_bridge();
        let wired = default_interface().is_some_and(|n| is_wired_interface(&n));
        // Only a PATH copy can hold the capability (`path_dosbox_x_with_cap`).
        #[cfg(target_os = "linux")]
        let system_bin = binary_exists_on_path("dosbox-x");
        #[cfg(not(target_os = "linux"))]
        let system_bin = true;
        #[cfg(target_os = "linux")]
        let tool = binary_exists_on_path("pkexec");
        #[cfg(not(target_os = "linux"))]
        let tool = true;
        Ok(Win9xNetworkStatus {
            enabled: captures && wired,
            can_enable: !captures && wired && tool && system_bin,
            detail: match (captures, wired) {
                (true, true) => "Enabled.".into(),
                (_, false) => "Online play needs a wired connection - Wi-Fi cannot bridge \
                               the emulated network card."
                    .into(),
                (false, true) if !system_bin => {
                    "Multiplayer needs a system-installed DOSBox-X - the downloaded \
                     emulator pack cannot hold packet-capture permission. Install \
                     DOSBox-X from your distribution's packages."
                        .into()
                }
                (false, true) => "Needs packet access, like Wireshark.".into(),
            },
            manual_hint: (!captures && wired && system_bin && !tool)
                .then(|| "sudo setcap cap_net_raw+ep $(which dosbox-x)".to_string()),
        })
    }
    #[cfg(not(unix))]
    {
        Ok(Win9xNetworkStatus {
            enabled: true,
            can_enable: false,
            detail: "Multiplayer uses npcap, which ships with the eXoWin9x support files."
                .into(),
            manual_hint: None,
        })
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Win9xMultiplayerInfo {
    /// The game boots one of eXo's network parent images (67 titles).
    pub multiplayer: bool,
    /// "ready" | "needs_permission" | "needs_wired" | "unknown"
    pub state: String,
    /// Whether Play should offer the one-time setup before launching.
    pub prompt: bool,
}

/// Is the default route on a wireless link? None when unknown. Checked on
/// every platform: pcap over Wi-Fi fails with npcap too.
fn on_wireless_link() -> Option<bool> {
    #[cfg(unix)]
    {
        default_interface().map(|n| !is_wired_interface(&n))
    }
    #[cfg(windows)]
    {
        let out = hidden_command("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "$i=(Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | \
                 Select-Object -First 1).InterfaceIndex; \
                 (Get-NetAdapter -InterfaceIndex $i).PhysicalMediaType",
            ])
            .stdin(std::process::Stdio::null())
            .output()
            .ok()?;
        let media = String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase();
        if media.is_empty() {
            return None;
        }
        Some(media.contains("802.11") || media.contains("wireless"))
    }
}

/// Online-play state for the panel: Wi-Fi gets a note (nothing to grant), a
/// missing permission gets the offer on Play.
#[tauri::command]
pub async fn win9x_multiplayer_info(
    db_state: State<'_, super::DbState>,
    id: i64,
) -> Result<Win9xMultiplayerInfo, String> {
    let not_multiplayer = Win9xMultiplayerInfo {
        multiplayer: false,
        state: "unknown".into(),
        prompt: false,
    };
    let (game, data_dir, asked) = {
        let conn = db_state.lock()?;
        let game = crate::db::queries::fetch_game_by_id(&conn, id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Game {id} not found"))?;
        let data_dir = crate::db::queries::get_config(&conn, "data_dir")
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let asked = crate::db::queries::get_config(&conn, "win9x_network_prompt")
            .map_err(|e| e.to_string())?;
        (game, data_dir, asked)
    };
    let source = game.torrent_source.as_deref().unwrap_or("eXoDOS");
    if !crate::commands::collections::collection_def(source)
        .is_some_and(|c| c.launcher == crate::commands::collections::Launcher::Win9x)
    {
        return Ok(not_multiplayer);
    }
    let Some(app_path) = game.application_path.as_deref() else {
        return Ok(not_multiplayer);
    };
    let torrent_root = crate::commands::paths::game_root(&data_dir);
    let Some(conf_dir) = app_path
        .replace('\\', "/")
        .rsplit_once('/')
        .map(|(dir, _)| torrent_root.join(dir))
    else {
        return Ok(not_multiplayer);
    };
    let Some(play_conf) = find_file_ci(&conf_dir, "play.conf") else {
        return Ok(not_multiplayer);
    };
    let conf = std::fs::read_to_string(&play_conf).unwrap_or_default();
    if !conf.to_ascii_lowercase().contains("w98-c-net") {
        return Ok(not_multiplayer);
    }

    // Wireless is the one answer that holds on every platform. Everything
    // else differs: Unix has to be granted raw capture, Windows gets it from
    // the npcap that ships with eXo's support files.
    let state = match on_wireless_link() {
        Some(true) => "needs_wired",
        _ => {
            #[cfg(unix)]
            {
                if bridgeable_interface().is_some() {
                    "ready"
                } else {
                    "needs_permission"
                }
            }
            #[cfg(not(unix))]
            {
                "ready"
            }
        }
    };
    Ok(Win9xMultiplayerInfo {
        multiplayer: true,
        prompt: state == "needs_permission" && asked.as_deref() != Some("off"),
        state: state.into(),
    })
}

/// Remember that the user does not want to be asked about multiplayer again.
#[tauri::command]
pub async fn dismiss_win9x_network_prompt(
    db_state: State<'_, super::DbState>,
) -> Result<(), String> {
    super::kids::ensure_unlocked()?;
    let conn = db_state.lock()?;
    crate::db::queries::set_config(&conn, "win9x_network_prompt", "off").map_err(|e| e.to_string())
}

/// Ask the operating system - not the user's shell - for the permission that
/// bridging needs. macOS shows its own authentication sheet; Linux shows
/// PolicyKit's. Nothing here runs without that dialog being accepted.
#[tauri::command]
pub async fn enable_win9x_network(app: AppHandle) -> Result<Win9xNetworkStatus, String> {
    super::kids::ensure_unlocked()?;
    #[cfg(target_os = "macos")]
    {
        let _ = &app;
        install_bpf_daemon_macos().await?;
    }
    #[cfg(target_os = "linux")]
    {
        let _ = &app;
        grant_cap_net_raw_linux().await?;
    }
    #[cfg(windows)]
    {
        let _ = &app;
    }
    win9x_network_status().await
}

/// Give the permission back. Same consent dialog, opposite direction - a
/// grant the user cannot revoke from the same place they made it is a trap.
#[tauri::command]
pub async fn disable_win9x_network(app: AppHandle) -> Result<Win9xNetworkStatus, String> {
    super::kids::ensure_unlocked()?;
    #[cfg(target_os = "macos")]
    {
        let _ = &app;
        let label = "com.redfox.exodium.bpf";
        let dest = format!("/Library/LaunchDaemons/{label}.plist");
        run_privileged_macos(&format!(
            "#!/bin/sh\n\
             launchctl unload '{dest}' 2>/dev/null || true\n\
             rm -f '{dest}'\n\
             chown root:wheel /dev/bpf* && chmod 600 /dev/bpf*\n"
        ))
        .await?;
    }
    #[cfg(target_os = "linux")]
    {
        let _ = &app;
        let bin = resolved_dosbox_x_path()?;
        let status = Command::new("pkexec")
            .arg("setcap")
            .arg("-r")
            .arg(&bin)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() && status.code() != Some(126) {
            return Err(format!("could not revoke packet access on {}", bin.display()));
        }
    }
    #[cfg(windows)]
    {
        let _ = &app;
    }
    win9x_network_status().await
}

/// A boot-time LaunchDaemon that chowns `/dev/bpf*` to this user - narrower
/// than ChmodBPF's group and effective without a re-login.
#[cfg(target_os = "macos")]
async fn install_bpf_daemon_macos() -> Result<(), String> {
    let user = std::env::var("USER").map_err(|_| "cannot determine the current user")?;
    if !user.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)) {
        return Err(format!("unexpected user name: {user}"));
    }
    let label = "com.redfox.exodium.bpf";
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{label}</string>
  <key>RunAtLoad</key><true/>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string><string>-c</string>
    <string>chown {user} /dev/bpf* &amp;&amp; chmod 600 /dev/bpf*</string>
  </array>
</dict>
</plist>
"#
    );
    let tmp_dir = std::env::temp_dir().join(format!("exodium_bpf_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let tmp_plist = tmp_dir.join("daemon.plist");
    std::fs::write(&tmp_plist, plist).map_err(|e| e.to_string())?;

    let dest = format!("/Library/LaunchDaemons/{label}.plist");
    let script = tmp_dir.join("install.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nset -e\n\
             cp '{}' '{dest}'\n\
             chown root:wheel '{dest}'\n\
             chmod 644 '{dest}'\n\
             launchctl unload '{dest}' 2>/dev/null || true\n\
             launchctl load -w '{dest}'\n\
             chown {user} /dev/bpf* && chmod 600 /dev/bpf*\n",
            tmp_plist.display()
        ),
    )
    .map_err(|e| e.to_string())?;

    run_privileged_macos_script(&script).await
}

/// Run a script as root through macOS's authentication sheet. Null stdio plus
/// fork+exec: the posix_spawn EBADF from `spawn_emulator_and_track` applies.
#[cfg(target_os = "macos")]
async fn run_privileged_macos_script(script: &Path) -> Result<(), String> {
    let tmp_dir = script.parent().ok_or("bad script path")?.to_path_buf();
    let applescript = tmp_dir.join("prompt.applescript");
    std::fs::write(
        &applescript,
        format!(
            "do shell script \"/bin/sh {}\" with administrator privileges\n",
            script.display()
        ),
    )
    .map_err(|e| e.to_string())?;

    let err_file = tmp_dir.join("stderr.txt");
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(format!(
            "osascript '{}' 2>'{}'",
            applescript.display(),
            err_file.display()
        ))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| Ok(()));
        }
    }
    let status = cmd.status().map_err(|e| e.to_string())?;
    let stderr = std::fs::read_to_string(&err_file).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&tmp_dir);
    if !status.success() {
        // -128 is the user dismissing the authentication sheet.
        if stderr.contains("-128") || stderr.contains("User canceled") {
            return Err("cancelled".into());
        }
        return Err(format!(
            "the helper could not be changed: {}",
            stderr.trim().lines().last().unwrap_or("unknown error")
        ));
    }
    Ok(())
}

/// Write `body` to a temp script and run it as root.
#[cfg(target_os = "macos")]
async fn run_privileged_macos(body: &str) -> Result<(), String> {
    let tmp_dir = std::env::temp_dir().join(format!("exodium_priv_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let script = tmp_dir.join("run.sh");
    std::fs::write(&script, body).map_err(|e| e.to_string())?;
    run_privileged_macos_script(&script).await
}

/// The DOSBox-X a capability may be granted to: a PATH install only (see
/// `path_dosbox_x_with_cap`); Flatpak cannot carry one.
#[cfg(target_os = "linux")]
fn resolved_dosbox_x_path() -> Result<PathBuf, String> {
    if let Some(bin) = absolutize_on_path(Path::new("dosbox-x")) {
        return Ok(bin);
    }
    if flatpak_dosbox_x_available() {
        return Err(
            "The Flatpak build of DOSBox-X cannot be granted packet access. Install \
             DOSBox-X from your distribution's packages to use multiplayer."
                .into(),
        );
    }
    Err(
        "Multiplayer needs a system-installed DOSBox-X - the emulator pack Exodium \
         downloads cannot hold packet-capture permission. Install DOSBox-X from your \
         distribution's packages."
            .into(),
    )
}

/// Put CAP_NET_RAW on the DOSBox-X binary the launcher actually resolves.
#[cfg(target_os = "linux")]
async fn grant_cap_net_raw_linux() -> Result<(), String> {
    let bin = resolved_dosbox_x_path()?;
    // Null stdio for the same reason as the macOS path: a GUI process must
    // not hand parent descriptors to a privileged child.
    let status = Command::new("pkexec")
        .arg("setcap")
        .arg("cap_net_raw+ep")
        .arg(&bin)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        // 126 is PolicyKit's "the dialog was dismissed".
        if status.code() == Some(126) {
            return Err("cancelled".into());
        }
        return Err(format!(
            "could not grant packet access to {} (exit {})",
            bin.display(),
            status.code().unwrap_or(-1)
        ));
    }
    Ok(())
}

/// The interface pcap can bridge onto: the default route's, wired only.
/// Do not retry MAC cloning for Wi-Fi - the guest then gets the host's own
/// DHCP lease and the host's kernel resets its connections (§16).
#[cfg(unix)]
fn bridgeable_interface() -> Option<String> {
    if !host_can_bridge() {
        return None;
    }
    default_interface().filter(|nic| is_wired_interface(nic))
}

/// Network-backend fragment for every DOSBox-X launch: eXo's `pcap` setup on
/// Windows; elsewhere pcap when the host can capture, slirp otherwise.
fn ne2000_override() -> String {
    #[cfg(unix)]
    {
        if let Some(nic) = bridgeable_interface() {
            log::info!("Win9x networking: bridging the guest NIC onto {nic} (pcap)");
            return format!("[ne2000]\nbackend = pcap\n[ethernet, pcap]\nrealnic = {nic}\n");
        }
        "[ne2000]\nbackend = slirp\n".to_string()
    }
    #[cfg(not(unix))]
    {
        String::new()
    }
}

pub(crate) async fn launch_win9x_game(
    app: &AppHandle,
    game: Game,
    id: i64,
    data_dir: &str,
    fullscreen: bool,
    midi: &super::midi::MidiPrefs,
    per_game_config: &std::collections::HashMap<String, String>,
) -> Result<String, String> {
    let source = game.torrent_source.as_deref().unwrap_or("eXoWin9x");
    let torrent_root = crate::commands::paths::game_root(data_dir);
    let variant = game.dosbox_variant.clone().unwrap_or_else(|| "x98".to_string());
    let variant = variant.as_str();

    // Per-game fullscreen override, same tri-state the Staging path honors
    // ("" = global default). This path used to read only the global flag, so
    // the Game Settings toggle silently did nothing for Win9x games.
    let fullscreen = match per_game_config.get("fullscreen").map(String::as_str) {
        Some("true") => true,
        Some("false") => false,
        _ => fullscreen,
    };

    if variant == "pcbox" {
        return Err(format!(
            "'{}' needs PCBox, a Windows-only emulator Exodium does not ship yet.",
            game.title
        ));
    }

    if !win9x_support_ready(&torrent_root, Some(variant)) {
        // Play is the remedy, as for the Apple IIGS: an install from the
        // 1994-1996 pack has the old util zip on disk, which nothing else
        // would ever replace for a game that is already installed.
        let manager = app.state::<TorrentState>().0.read().await.get(source).cloned();
        return Err(match manager {
            Some(mgr) => {
                crate::support_files::ensure_queued(&crate::support_files::WIN9X_SUPPORT, &mgr).await;
                "Downloading the Windows 9x support files (OS images + emulators) - press Play \
                 again once they are in."
            }
            None => "The Windows 9x support files (OS images + emulators) are not on disk, and they \
                     download only online. Go online in Settings → Network, then press Play again.",
        }
        .to_string());
    }

    let app_path = game
        .application_path
        .as_deref()
        .ok_or_else(|| format!("'{}' has no launcher path in the catalogue", game.title))?;
    // Conf dir: eXo/eXoWin9x/!win9x/<year>/<TitleDir>/ - the parent of the
    // per-game launcher bat.
    let rel_conf_dir = app_path
        .replace('\\', "/")
        .rsplit_once('/')
        .map(|(dir, _)| dir.to_string())
        .ok_or_else(|| format!("Unexpected launcher path: {}", app_path))?;
    let conf_dir = torrent_root.join(&rel_conf_dir);
    if !conf_dir.exists() {
        return Err(format!(
            "Game config folder not found: {}\nRe-install the game to restore it.",
            conf_dir.display()
        ));
    }

    if game.shortcode.as_deref().is_some_and(|s| !s.is_empty()) {
        super::install::extract_before_launch(app, &game, id, source, &torrent_root).await?;
    }

    // Working dir is <torrent_root>/eXo - every relative path in the confs
    // and eXo's own launch bats resolves from there.
    let exo_dir = torrent_root.join("eXo");

    if variant.starts_with("86box") {
        launch_86box(
            app,
            game,
            id,
            data_dir,
            &torrent_root,
            &exo_dir,
            &conf_dir,
            variant,
            fullscreen,
        )
    } else {
        launch_dosbox_x(
            app,
            game,
            id,
            data_dir,
            &torrent_root,
            &exo_dir,
            &conf_dir,
            fullscreen,
            midi,
            per_game_config,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn launch_dosbox_x(
    app: &AppHandle,
    game: Game,
    id: i64,
    data_dir: &str,
    torrent_root: &Path,
    exo_dir: &Path,
    conf_dir: &Path,
    fullscreen: bool,
    midi: &super::midi::MidiPrefs,
    per_game_config: &std::collections::HashMap<String, String>,
) -> Result<String, String> {
    let Some(engine) = resolve_dosbox_x(app, torrent_root, data_dir) else {
        return Err(if cfg!(target_os = "linux") {
            "DOSBox-X is required for Windows 9x games but is not installed. \
             Download it from this game's page or Settings → Content Packs, \
             or install it via your package manager / Flatpak \
             (com.dosbox_x.DOSBox-X)."
                .to_string()
        } else {
            "DOSBox-X is required for Windows 9x games but is not installed. \
             Download it from this game's page or Settings → Content Packs."
                .to_string()
        });
    };

    let play_conf = find_file_ci(conf_dir, "play.conf")
        .ok_or_else(|| format!("play.conf not found in {}", conf_dir.display()))?;
    let options_conf = exo_dir.join("emulators/dosbox/options9x.conf");
    let base_conf = exo_dir.join("emulators/dosbox/x98/dosbox-x.conf");

    // The one rewrite in a verbatim conf: `.\` HOST tokens become `./`,
    // because DOSBox-X on POSIX cannot CREATE files through backslash paths
    // (vhdmake wrote nothing). Only tokens whose target, or parent for
    // files vhdmake creates, exists under eXo/.
    let play_conf = {
        let content = std::fs::read_to_string(&play_conf)
            .map_err(|e| format!("Failed to read {}: {}", play_conf.display(), e))?;
        let patched = patch_play_conf(&content, exo_dir)?;
        let patched_path =
            super::paths::launch_conf_dir(app)?.join(format!("win9x_play_{}.conf", id));
        std::fs::write(&patched_path, &patched)
            .map_err(|e| format!("Failed to write patched play.conf: {e}"))?;
        patched_path
    };

    let (mut cmd, bin) = engine.command(torrent_root);
    cmd.current_dir(exo_dir);
    // eXo's own x98 exe runs in portable mode and auto-loads the base conf
    // sitting next to it; any other build needs it passed explicitly, FIRST,
    // so play.conf layers on top exactly as authored.
    let is_exo_build = matches!(
        &engine,
        EngineCmd::Direct(b) if b.starts_with(exo_dir)
    );
    if !is_exo_build && base_conf.exists() {
        cmd.arg("-conf").arg(&base_conf);
    }
    cmd.arg("-conf").arg(&play_conf);
    if options_conf.exists() {
        cmd.arg("-conf").arg(&options_conf);
    }

    // User overrides, applied last. 1024x768 fits every common display
    // (eXo's 1280x960 overflows a MacBook); opengl windows are resizable.
    let mut frag = format!(
        "[sdl]\nfullscreen = {}\nwindowresolution = 1024x768\noutput = opengl\n{}",
        fullscreen,
        ne2000_override()
    );
    // Every play.conf says `mididevice = default`, so only the General MIDI
    // output applies here (§9).
    let exo_soundfont = exo_dir.join("mt32/SoundCanvas.sf2");
    frag.push_str(&super::midi::dosbox_frag(
        super::midi::DosboxEngine::DosboxX,
        None,
        midi,
        exo_soundfont.is_file().then_some(exo_soundfont.as_path()),
    ));
    if let Some(custom) = per_game_config.get("custom_conf") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            frag.push('\n');
            frag.push_str(trimmed);
            frag.push('\n');
        }
    }
    let frag_path = super::paths::launch_conf_dir(app)?.join(format!("win9x_overrides_{}.conf", id));
    std::fs::write(&frag_path, &frag).map_err(|e| format!("Failed to write override conf: {e}"))?;
    cmd.arg("-conf").arg(&frag_path);

    // Menu kept (eXo passes -nomenu): DOSBox-X crops a shrunk window
    // (upstream #3661), and Video > output/fullscreen is the escape hatch.
    if cfg!(windows) {
        cmd.arg("-noconsole");
    }
    // Same belt-and-braces as launch_86box: the pack's own AppImage uses
    // uruntime (no FUSE needed, var ignored), but a user-supplied AppImage on
    // PATH may not.
    if cfg!(target_os = "linux") {
        cmd.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }

    log::info!(
        "Launching Win9x game {} via DOSBox-X ({})",
        game.title,
        bin.display()
    );
    super::games::spawn_emulator_and_track(
        app,
        cmd,
        &bin,
        &super::games::running_game_key(&game),
        &game.title,
        id,
    )
}

/// Disk and image paths of a per-game 86Box cfg as a non-Windows host opens
/// them: eXo spells some with backslashes (6 of 50 cfgs), which 86Box treats
/// as part of the file name there, and the case is resolved like a play.conf
/// token. Relative values are relative to the emulator dir.
fn patch_86box_cfg(content: &str, emul_dir: &Path) -> String {
    let mut out = String::with_capacity(content.len() + 256);
    for line in content.lines() {
        let path_value = line.split_once('=').and_then(|(key, value)| {
            let (key, value) = (key.trim(), value.trim());
            let is_path = key.ends_with("_fn") || key.ends_with("_image_path");
            (is_path && !value.is_empty()).then_some((key, value))
        });
        match path_value {
            Some((key, value)) => {
                let path = value.replace('\\', "/");
                let path = super::games::resolve_ignoring_case(&emul_dir.join(&path))
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or(path);
                out.push_str(&format!("{key} = {path}"));
            }
            None => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn launch_86box(
    app: &AppHandle,
    game: Game,
    id: i64,
    data_dir: &str,
    torrent_root: &Path,
    exo_dir: &Path,
    conf_dir: &Path,
    variant: &str,
    fullscreen: bool,
) -> Result<String, String> {
    let Some(engine) = resolve_86box(app, torrent_root, data_dir) else {
        return Err(if cfg!(windows) {
            // Nothing is bundled here, so the extracted support tree is the
            // only source - and it passed the readiness gate, meaning the
            // parent VHDs arrived but 86Box.exe did not.
            "86Box is required for this game but is missing from the Windows 9x \
             support files (expected eXo\\emulators\\86Box98\\86Box.exe). Place \
             86Box on your PATH, or re-download the support files."
                .to_string()
        } else {
            "86Box is required for this game but is not installed. Download it \
             from this game's page or Settings → Content Packs, or place 86Box \
             on your PATH."
                .to_string()
        });
    };

    let emul_dir = exo_dir.join("emulators/86Box98");
    let (child_name, parent_name, cfg_name) = e86box_variant_files(variant);

    // Recreate the disposable C: drive: a fresh differencing child of the
    // shared parent OS image, exactly what eXo's makevhd.exe does per launch.
    // Saves are unaffected - they live on the game's own VHD (drive D:).
    let child = emul_dir.join(child_name);
    if child.exists() {
        std::fs::remove_file(&child).map_err(|e| e.to_string())?;
    }
    let parent = emul_dir.join("parent").join(parent_name);
    crate::vhd::create_differencing(&child, &parent, &format!(r".\parent\{}", parent_name))?;

    // The per-game cfg is copied over the emulator's play.cfg (it references
    // the child VHD and the game's own VHD by relative path).
    let game_cfg = find_file_ci(conf_dir, cfg_name)
        .ok_or_else(|| format!("{} not found in {}", cfg_name, conf_dir.display()))?;
    let active_cfg = emul_dir.join("play.cfg");
    if cfg!(windows) {
        std::fs::copy(&game_cfg, &active_cfg).map_err(|e| e.to_string())?;
    } else {
        let content = std::fs::read(&game_cfg).map_err(|e| e.to_string())?;
        let patched = patch_86box_cfg(&String::from_utf8_lossy(&content), &emul_dir);
        std::fs::write(&active_cfg, patched).map_err(|e| e.to_string())?;
    }

    let (mut cmd, bin) = engine.command(exo_dir);
    cmd.current_dir(exo_dir)
        .arg("-c")
        .arg(&active_cfg)
        // vmpath: where 86Box keeps/finds nvr state and (since v4) also
        // looks for roms/ - the extracted 86Box98 tree ships both.
        .arg("-P")
        .arg(&emul_dir);
    if fullscreen {
        cmd.arg("-F");
    }
    // AppImages need FUSE; the env var makes them self-extract when the
    // host has none (common in containers/minimal distros).
    if cfg!(target_os = "linux") {
        cmd.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }

    log::info!(
        "Launching Win9x game {} via 86Box ({}, variant {})",
        game.title,
        bin.display(),
        variant
    );
    super::games::spawn_emulator_and_track(
        app,
        cmd,
        &bin,
        &super::games::running_game_key(&game),
        &game.title,
        id,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_zip(path: &Path, entries: &[&str]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts: zip::write::FileOptions<'_, ()> = zip::write::FileOptions::default();
        for name in entries {
            if name.ends_with('/') {
                zip.add_directory(name.trim_end_matches('/'), opts).unwrap();
            } else {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(b"x").unwrap();
            }
        }
        zip.finish().unwrap();
    }

    #[test]
    fn solo_netboot_files_are_dos_text_with_a_stable_name() {
        let (reg, bat) = solo_netboot_files("/data/eXo");
        assert_eq!(solo_netboot_files("/data/eXo").0, reg);
        assert!(reg.starts_with("REGEDIT4\r\n"));
        assert!(reg.lines().filter(|l| l.contains("ComputerName\"=\"EXO-")).count() == 2, "{reg}");
        assert!(reg.ends_with("\r\n") && !reg.replace("\r\n", "").contains('\n'));
        assert!(bat.starts_with("@echo off\r\n") && bat.contains("no network"));
    }

    /// eXoWin9x 1995-1997 conf shape: vhdmake child, game VHD and CD image by
    /// host path, G: netboot folder, parent spelled in a different case.
    #[test]
    fn play_conf_host_paths_resolve_and_netboot_is_written() {
        let dir = std::env::temp_dir().join(format!("exodium_playconf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let game = dir.join("eXoWin9x/1996/3 Skulls (1996)");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(dir.join("emulators/dosbox/x98/parent")).unwrap();
        std::fs::write(dir.join("emulators/dosbox/x98/parent/W98-C.vhd"), b"x").unwrap();
        std::fs::write(game.join("3 Skulls (1996).vhd"), b"x").unwrap();
        std::fs::write(game.join("TOLTECS.cue"), b"x").unwrap();

        let conf = [
            "[autoexec]",
            r"vhdmake -f -l .\emulators\dosbox\x98\parent/w98-c.vhd .\emulators\dosbox\x98\W98-C.vhd",
            r"IMGMOUNT c .\emulators\dosbox\x98\W98-C.vhd",
            r#"IMGMOUNT d ".\eXoWin9x\1996\3 Skulls (1996)\3 Skulls (1996).vhd""#,
            r"MOUNT g .\emulators\dosbox\netboot",
            r"C:\Windows\regedit /L:C:\Windows\SYSTEM.DAT G:\COMPNAME.REG",
            "BOOT -l c",
        ]
        .join("\n");
        let out = patch_play_conf(&conf, &dir).unwrap();

        assert!(out.contains("vhdmake -f -l ./emulators/dosbox/x98/parent/"), "{out}");
        assert!(out.to_ascii_lowercase().contains("./emulators/dosbox/x98/parent/w98-c.vhd ./emulators/dosbox/x98/w98-c.vhd"), "{out}");
        assert!(out.contains(r#"IMGMOUNT d "./eXoWin9x/1996/3 Skulls (1996)/3 Skulls (1996).vhd""#), "{out}");
        assert!(out.contains("MOUNT g ./emulators/dosbox/netboot"), "{out}");
        // Guest-side text is untouched.
        assert!(out.contains(r"C:\Windows\regedit /L:C:\Windows\SYSTEM.DAT G:\COMPNAME.REG"), "{out}");
        assert!(dir.join("emulators/dosbox/netboot/NET.BAT").is_file());
        assert!(dir.join("emulators/dosbox/netboot/COMPNAME.REG").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Rebel Moon Rising's cfg shape: backslash separators, and an image name
    /// in another case than the file on disk.
    #[test]
    fn cfg_disk_paths_open_off_windows() {
        let dir = std::env::temp_dir().join(format!("exodium_86boxcfg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let emul = dir.join("emulators/86Box98");
        let game = dir.join("eXoWin9x/1997/Rebel Moon Rising (1997)");
        std::fs::create_dir_all(&emul).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(emul.join("W98-C.vhd"), b"x").unwrap();
        std::fs::write(game.join("Rebel Moon Rising (1997).vhd"), b"x").unwrap();
        std::fs::write(game.join("Rebel Moon Rising WERTA.cue"), b"x").unwrap();

        let cfg = [
            "[Hard disks]",
            "hdd_01_fn = W98-C.vhd",
            r"hdd_02_fn = ../../eXoWin9x\1997\Rebel Moon Rising (1997)\Rebel Moon Rising (1997).vhd",
            "hdd_02_speed = 1997_5400rpm",
            "",
            "[Storage controllers]",
            r"cdrom_01_image_path = ../../eXoWin9x\1997\Rebel Moon Rising (1997)\rebel moon rising werta.cue",
        ]
        .join("\r\n");
        let out = patch_86box_cfg(&cfg, &emul);
        let value = |key: &str| {
            out.lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix(" = "))
                .unwrap_or_else(|| panic!("{key} missing in {out}"))
                .to_string()
        };

        for key in ["hdd_01_fn", "hdd_02_fn", "cdrom_01_image_path"] {
            assert!(Path::new(&value(key)).is_file(), "{key}: {out}");
        }
        assert!(out.contains("hdd_02_speed = 1997_5400rpm\n\n[Storage controllers]\n"), "{out}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_tokens_take_the_spelling_on_disk() {
        let dir = std::env::temp_dir().join(format!("exodium_hosttoken_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("emulators/dosbox/x98/parent")).unwrap();
        std::fs::write(dir.join("emulators/dosbox/x98/parent/win98Jap.vhd"), b"x").unwrap();

        // The conf's spelling differs from the file's; the token must name
        // the file that exists.
        let got = host_token(&dir, r"emulators\dosbox\x98\parent/Win98jap.vhd").unwrap();
        assert!(got.eq_ignore_ascii_case("./emulators/dosbox/x98/parent/win98Jap.vhd"), "{got}");
        if cfg!(not(any(windows, target_os = "macos"))) {
            assert_eq!(got, "./emulators/dosbox/x98/parent/win98Jap.vhd");
        }

        // A file vhdmake will create: its folder is found in any case.
        let child = host_token(&dir, r"Emulators\dosbox\X98\W98-C.vhd").unwrap();
        assert!(child.ends_with("/W98-C.vhd") && child.to_ascii_lowercase().starts_with("./emulators/dosbox/x98/"), "{child}");

        // Neither the file nor its folder: left as authored.
        assert_eq!(host_token(&dir, r"emulators\nowhere\x.vhd"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_mounts_become_directory_mounts() {
        let dir = std::env::temp_dir().join(format!("exodium_zipmount_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // One top-level dir: the game's files sit one level too deep for the
        // desktop shortcut, so the mount is redirected at the inner dir.
        let wrapped = dir.join("CC32.zip");
        write_zip(&wrapped, &["CC32/", "CC32/CCHECK11.EXE"]);
        let out = extract_zip_mounts(&format!("MOUNT e \"{}\"", wrapped.display()), &dir);
        let expected = format!("{}\"", dir.join("CC32.exodium_mount").join("CC32").display());
        assert!(out.ends_with(&expected), "{out}");
        assert!(dir.join("CC32.exodium_mount/CC32/CCHECK11.EXE").is_file());

        // A zip laid out eXo's way is extracted too - mounting the zip
        // itself is what crashes DOSBox-X on exit - but keeps its root layout.
        let flat = dir.join("MpgDec20.zip");
        write_zip(&flat, &["license.txt", "MPGDEC.DLL"]);
        let out = extract_zip_mounts(&format!("MOUNT e \"{}\"", flat.display()), &dir);
        assert!(out.ends_with("MpgDec20.exodium_mount\""), "{out}");
        assert!(dir.join("MpgDec20.exodium_mount/MPGDEC.DLL").is_file());

        // Non-zip mounts and other lines are never touched.
        let conf = "IMGMOUNT c ./x.vhd\nMOUNT e \"./games\"\nBOOT -l c";
        assert_eq!(extract_zip_mounts(conf, &dir), conf);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub type Win9xSupportStatus = crate::support_files::SupportStatus;

/// Is the emulator a Win9x game needs resolvable here? Answered by the
/// launcher's own resolver, so the panel never disagrees with a launch.
#[tauri::command]
pub async fn win9x_engine_available(
    app: AppHandle,
    db_state: State<'_, super::DbState>,
    variant: Option<String>,
) -> Result<bool, String> {
    let variant = variant.unwrap_or_else(|| "x98".to_string());
    if variant == "pcbox" {
        return Ok(false);
    }
    let data_dir = {
        let conn = db_state.lock()?;
        crate::db::queries::get_config(&conn, "data_dir")
            .map_err(|e| e.to_string())?
            .unwrap_or_default()
    };
    let torrent_root = crate::commands::paths::game_root(&data_dir);
    Ok(win9x_engine_resolvable(&app, &torrent_root, &data_dir, Some(variant.as_str())))
}

/// Support-payload state for the panel. `variant` scopes readiness to the
/// tree the game boots from, like `download_game`'s queue gate.
#[tauri::command]
pub async fn get_win9x_support_status(
    torrent_state: State<'_, TorrentState>,
    variant: Option<String>,
) -> Result<Win9xSupportStatus, String> {
    use crate::support_files::{status_for, WIN9X_SUPPORT};
    Ok(status_for(&torrent_state, &WIN9X_SUPPORT, |root| match variant.as_deref() {
        Some(v) => win9x_support_ready(root, Some(v)),
        None => win9x_support_ready(root, None) && win9x_support_ready(root, Some("86box")),
    })
    .await)
}
