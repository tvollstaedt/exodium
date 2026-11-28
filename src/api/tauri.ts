import { invoke } from "@tauri-apps/api/core";

export interface Game {
  id: number | null;
  title: string;
  sort_title: string | null;
  platform: string;
  developer: string | null;
  publisher: string | null;
  release_date: string | null;
  year: number | null;
  genre: string | null;
  series: string | null;
  play_mode: string | null;
  rating: number | null;
  rating_votes: number | null;
  /** MobyGames' Moby Score (0-10) and game id, from metadata/mobygames.csv. */
  moby_score: number | null;
  moby_id: number | null;
  description: string | null;
  notes: string | null;
  source: string | null;
  application_path: string | null;
  dosbox_conf: string | null;
  status: string | null;
  region: string | null;
  max_players: number | null;
  language: string;
  shortcode: string | null;
  available_languages: string | null;
  /** Titles of the other language variants, unit-separated. Present only on
   *  merged multi-language rows; lets a local search match a localized title. */
  variant_titles: string | null;
  torrent_source: string | null;
  in_library: boolean;
  installed: boolean;
  favorited: boolean;
  game_torrent_index: number | null;
  gamedata_torrent_index: number | null;
  download_size: number | null;
  has_thumbnail: boolean;
  dosbox_variant: string | null;
  /** SHA-256(normalized title)[:16] - filename stem for the bundled or
   *  content-pack thumbnail. Null when no title was available at DB-build
   *  time (very rare). Frontend builds `<preview_dir>/${thumbnail_key}.jpg`. */
  thumbnail_key: string | null;
  manual_path: string | null;
  last_played: string | null;
  /** Catalogue hint that the GameData archive holds a theme track, with its
   *  file name. A hint only - the archive decides; null means "not expected". */
  music_file: string | null;
  /** This localized variant is a patch: the English game installs with it. */
  requires_base?: boolean;
  /** Installed translations that sit on this English row, comma-joined. */
  installed_with?: string | null;
}

export interface GameList {
  games: Game[];
  total: number;
}

export async function getGames(
  page?: number,
  perPage?: number,
  query?: string,
  genre?: string,
  sortBy?: string,
  collection?: string,
  favoritesOnly?: boolean,
  playlistId?: number | null,
  withMusic?: boolean
): Promise<GameList> {
  return invoke("get_games", { page, perPage, query, genre, sortBy, collection, favoritesOnly, playlistId, withMusic });
}

export async function toggleFavorite(id: number): Promise<boolean> {
  return invoke("toggle_favorite", { id });
}

/** A card as a selection keeps it; `installed`/`in_library` cover the group. */
export interface GameRef {
  id: number;
  title: string;
  torrent_source: string | null;
  thumbnail_key: string | null;
  installed: boolean;
  in_library: boolean;
  favorited: boolean;
}

/** Every card the Browse filter matches, in the grid's order. */
export async function getGameRefs(
  query?: string,
  genre?: string,
  sortBy?: string,
  collection?: string,
  favoritesOnly?: boolean,
  playlistId?: number | null,
  withMusic?: boolean,
): Promise<GameRef[]> {
  return invoke("get_game_refs", { query, genre, sortBy, collection, favoritesOnly, playlistId, withMusic });
}

export async function setFavorites(ids: number[], favorited: boolean): Promise<void> {
  return invoke("set_favorites", { ids, favorited });
}

/** Localized variants cancelled along with the English game they needed. */
export interface CancelledDependent { id: number; title: string }

export async function cancelDownload(id: number): Promise<CancelledDependent[]> {
  return invoke("cancel_download", { id });
}

/** Takes the game's files out of the selection; `downloadGame` resumes it. */
export async function pauseDownload(id: number): Promise<void> {
  return invoke("pause_download", { id });
}

export async function getGenres(collection?: string): Promise<string[]> {
  return invoke("get_genres", { collection });
}

export async function getSectionKeys(
  sortBy?: string,
  query?: string,
  genre?: string,
  collection?: string,
  favoritesOnly?: boolean,
  playlistId?: number | null,
  withMusic?: boolean,
): Promise<string[]> {
  return invoke("get_section_keys", { sortBy, query, genre, collection, favoritesOnly, playlistId, withMusic });
}

// ── Playlists ────────────────────────────────────────────────────────────────

export interface Playlist {
  id: number;
  name: string;
  /** "curated" (shipped with the catalog, read-only) or "user". */
  kind: "curated" | "user";
  description: string | null;
  game_count: number;
}

export async function getPlaylists(): Promise<Playlist[]> {
  return invoke("get_playlists");
}

export async function createPlaylist(name: string): Promise<number> {
  return invoke("create_playlist", { name });
}

export async function renamePlaylist(id: number, name: string): Promise<void> {
  return invoke("rename_playlist", { id, name });
}

export async function deletePlaylist(id: number): Promise<void> {
  return invoke("delete_playlist", { id });
}

export async function setPlaylistMembership(
  playlistId: number,
  gameId: number,
  member: boolean,
): Promise<void> {
  return invoke("set_playlist_membership", { playlistId, gameId, member });
}

export async function setPlaylistMembershipMany(playlistId: number, gameIds: number[], member: boolean): Promise<void> {
  return invoke("set_playlist_membership_many", { playlistId, gameIds, member });
}

export async function getGamePlaylists(gameId: number): Promise<number[]> {
  return invoke("get_game_playlists", { gameId });
}

/** A game an imported line could mean; `collection` is the pack family. */
export interface ImportCandidate {
  game_id: number;
  title: string;
  collection: string;
  year: number | null;
}

export interface ImportRow {
  line: number;
  title: string;
  /** Empty: not found. One: matched. Several: the user picks (eXoDOS first). */
  candidates: ImportCandidate[];
}

export interface ImportPreview {
  /** The file's name, proposed for the playlist. */
  name: string;
  rows: ImportRow[];
}

export async function importPlaylistPreview(path: string): Promise<ImportPreview> {
  return invoke("import_playlist_preview", { path });
}

export async function createPlaylistFrom(name: string, gameIds: number[]): Promise<number> {
  return invoke("create_playlist_from", { name, gameIds });
}

export async function exportPlaylist(id: number, path: string): Promise<void> {
  return invoke("export_playlist", { id, path });
}

export interface PlanItem {
  game_id: number;
  title: string;
  size_bytes: number;
  torrent_source: string | null;
  thumbnail_key: string | null;
}

export interface DownloadPlan {
  items: PlanItem[];
  total_bytes: number;
  /** Games skipped as installed / already downloading. */
  present: number;
  in_progress: number;
  /** Languages the playlist's games come in, EN first. */
  languages: string[];
  free_bytes: number | null;
}

export async function playlistMissingCount(id: number): Promise<number> {
  return invoke("playlist_missing_count", { id });
}

export async function playlistDownloadPlan(id: number, language: string): Promise<DownloadPlan> {
  return invoke("playlist_download_plan", { id, language });
}

export async function getGameVariants(shortcode: string, collection: string): Promise<Game[]> {
  return invoke("get_game_variants", { shortcode, collection });
}

export async function getInstalledGames(): Promise<Game[]> {
  return invoke("get_installed_games");
}

/** Changes whenever the Library shelves' lists would; cheap to ask. */
export async function getLibraryFingerprint(): Promise<string> {
  return invoke("get_library_fingerprint");
}

export async function getRecentlyPlayed(limit?: number): Promise<Game[]> {
  return invoke("get_recently_played", { limit });
}

export interface GameSettings {
  /** "staging" forces DOSBox Staging for an ECE game; null = eXo's choice. */
  engine: string | null;
  glshader: string | null;
  fullscreen: string | null;
  cycles: string | null;
  custom_conf: string | null;
}

export async function getGameSettings(id: number): Promise<GameSettings> {
  return invoke("get_game_settings", { id });
}

export async function setGameSettings(
  id: number,
  engine: string | null,
  glshader: string | null,
  fullscreen: string | null,
  cycles: string | null,
  customConf: string | null,
): Promise<void> {
  return invoke("set_game_settings", { id, engine, glshader, fullscreen, cycles, customConf });
}

export async function getGame(id: number): Promise<Game | null> {
  return invoke("get_game", { id });
}


export async function launchGame(id: number): Promise<string> {
  return invoke("launch_game", { id });
}

/** The game wants eXo's virtual printer and the engine that would run is
 *  Staging, which has none. Decided by the backend's own engine selection. */
export async function gamePrintingUnavailable(id: number): Promise<boolean> {
  return invoke("game_printing_unavailable", { id });
}

export interface GameEngineInfo {
  /** Could ECE run this game here at all? Decides whether the emulator choice
   *  is worth offering. Deliberately blind to the user's override, or the
   *  control would disappear the moment they pick Staging. */
  ece_available: boolean;
  /** What will actually run it, override included: engine label, shader note,
   *  printing note. ECE has no shader pipeline, so a CRT setting on an ECE
   *  game is dropped at launch rather than applied. */
  uses_ece: boolean;
}

/** Same engine selection launch_game acts on, so it answers false on Windows
 *  until the ECE build has been extracted, and always false elsewhere. */
export async function gameEngineInfo(id: number): Promise<GameEngineInfo> {
  return invoke("game_engine_info", { id });
}

export interface ScummVmEngineInfo {
  available: boolean;
  /** The ScummVM version eXo pins this game to. */
  pinned_version: string;
  /** Where the binary that would run comes from: eXo's own build (Windows),
   *  the per-version pack, or a system copy of some other version. */
  source: "exo" | "pack" | "path" | "flatpak" | null;
  /** The content pack that would supply the pinned build here; null on
   *  Windows, where eXo's own builds come out of the support payload. */
  pack_id: string | null;
}

/** Which ScummVM would run an eXoScummVM game here - the launcher's own
 *  resolver, so the panel note can never disagree with an actual launch. */
export async function scummvmEngineInfo(id: number): Promise<ScummVmEngineInfo> {
  return invoke("scummvm_engine_info", { id });
}

export interface SvmSub {
  name: string;
  sounds: string[];
  has_subtitles: boolean;
}

export interface SvmVariant {
  name: string;
  platform: string | null;
  subs: SvmSub[];
  /** The sound menu at this level; a sub's own list wins when non-empty. */
  sounds: string[];
  has_subtitles: boolean;
}

export interface SvmSelection {
  variant: string | null;
  sub: string | null;
  sound: string | null;
  subtitles: boolean;
  aspect: boolean;
}

export interface ScummVmVariants {
  variants: SvmVariant[];
  /** eXo's note.txt for the game. */
  note: string | null;
  /** What a launch would use right now, defaults filled in. */
  selected: SvmSelection;
}

/** The variant tree of an installed eXoScummVM game; null for any other
 *  collection and before the game is unpacked. */
export async function scummvmVariants(id: number): Promise<ScummVmVariants | null> {
  return invoke("scummvm_variants", { id });
}

/** The full set of ScummVM choices; a missing or null field is cleared. */
export interface SvmOptions {
  variant?: string | null;
  sub?: string | null;
  sound?: string | null;
  subtitles?: boolean | null;
  aspect?: boolean | null;
}

export async function setScummvmOptions(id: number, options: SvmOptions): Promise<void> {
  return invoke("set_scummvm_options", { id, options });
}

export type IigsEngine = "gsplus" | "gsport" | "mame";

export interface IigsExtra {
  name: string;
  size: number;
  /** Already fetched into the extras cache. */
  cached: boolean;
  /** Already in the game tree, as in an imported eXo install. */
  on_disk: boolean;
}

/** What the panel shows for an eXoAppleIIGS game, from the launcher's own
 *  resolver. */
export interface AppleIigsInfo {
  /** The emulator eXo runs the game with. */
  exo_engine: IigsEngine;
  /** The emulator that runs it here; null when nothing resolves. */
  engine: IigsEngine | null;
  source: "exo" | "pack" | "path" | null;
  /** The pack that supplies GSplus here; null on Windows. */
  pack_id: string | null;
  /** eXo's notes for the game and the selected program. */
  note: string | null;
  /** The programs of a multi-program disk; Play starts `selected`. */
  options: string[];
  selected: string | null;
  /** Set when the game runs under another emulator than eXo's:
   *  "untested" | "ok" | "issues" | "broken". */
  substitute: string | null;
  substitute_note: string | null;
  /** The game prints through GSplus 0.14's virtual printer... */
  printing: boolean;
  /** ...which only Windows runs. */
  printing_unavailable: boolean;
  capslock: boolean;
  extras: IigsExtra[];
}

export async function appleiigsInfo(id: number): Promise<AppleIigsInfo | null> {
  return invoke("appleiigs_info", { id });
}

export async function setAppleiigsOption(id: number, option: string | null): Promise<void> {
  return invoke("set_appleiigs_option", { id, option });
}

export async function getAppleiigsSupportStatus(): Promise<SupportStatus> {
  return invoke("get_appleiigs_support_status");
}

/** Fetch one of a game's extras; poll `getIssueStatus(extraJobKey(id, name))`
 *  until the path is set. */
export async function openGameExtra(id: number, name: string): Promise<ReadingStatus> {
  return invoke("open_game_extra", { id, name });
}

export const extraJobKey = (id: number, name: string) => `extra:${id}:${name}`;

export async function removeGameExtra(id: number, name: string): Promise<void> {
  return invoke("remove_game_extra", { id, name });
}

/** Whether the emulator a Win9x game needs (DOSBox-X / 86Box) is resolvable
 *  on this machine. Backend answers with the launcher's own resolver, so the
 *  panel note can never disagree with an actual launch. */
export async function win9xEngineAvailable(variant: string | null): Promise<boolean> {
  return invoke("win9x_engine_available", { variant });
}

export interface LayoutMigration {
  /** Folder names still holding games, relative to the data dir. */
  folders: string[];
  bytes: number;
  /** False once declined - Settings still offers the merge. */
  prompt: boolean;
}

/** Old per-collection folders that should be merged into the single root. */
export async function pendingLayoutMigration(): Promise<LayoutMigration | null> {
  return invoke("pending_layout_migration");
}

export interface MergeTally {
  moved: number;
  deduped: number;
  skipped: number;
}

/** Moves them into the single root; reports what it did. */
export async function migrateLayout(): Promise<MergeTally> {
  return invoke("migrate_layout");
}

/** Remembers that the user declined the merge. */
export async function skipLayoutMigration(): Promise<void> {
  return invoke("skip_layout_migration");
}

export interface Win9xNetworkStatus {
  enabled: boolean;
  can_enable: boolean;
  detail: string;
  manual_hint: string | null;
}

/** Whether eXo's remote-multiplayer titles can reach their IPX gateway. */
export async function win9xNetworkStatus(): Promise<Win9xNetworkStatus> {
  return invoke("win9x_network_status");
}

export interface Win9xMultiplayerInfo {
  multiplayer: boolean;
  state: "ready" | "needs_permission" | "needs_wired" | "unsupported";
  prompt: boolean;
}

/** What online play looks like for this game on this machine. */
export async function win9xMultiplayerInfo(id: number): Promise<Win9xMultiplayerInfo> {
  return invoke("win9x_multiplayer_info", { id });
}

/** Remembers that the multiplayer question should not be asked again. */
export async function dismissWin9xNetworkPrompt(): Promise<void> {
  return invoke("dismiss_win9x_network_prompt");
}

/** Asks the OS for packet-capture permission via its own auth dialog. */
export async function enableWin9xNetwork(): Promise<Win9xNetworkStatus> {
  return invoke("enable_win9x_network");
}

/** Hands the permission back - same dialog, opposite direction. */
export async function disableWin9xNetwork(): Promise<Win9xNetworkStatus> {
  return invoke("disable_win9x_network");
}

/** Where a collection's support payload (its util zip) stands. */
export interface SupportStatus {
  phase: "ready" | "downloading" | "missing" | "failed";
  progress: number;
  /** Size of the util zip; 0 when the torrent index is unavailable. */
  total_bytes: number;
}
export type Win9xSupportStatus = SupportStatus;

/** utilSVM.zip: MT-32 ROMs everywhere, and on Windows eXo's pinned ScummVM builds. */
export async function getScummVmSupportStatus(): Promise<SupportStatus> {
  return invoke("get_scummvm_support_status");
}

/** State of the shared Win9x support files (OS parent images + emulators),
 *  scoped to the tree the given variant boots from when one is passed. */
export async function getWin9xSupportStatus(variant?: string | null): Promise<Win9xSupportStatus> {
  return invoke("get_win9x_support_status", { variant });
}

export async function getConfig(key: string): Promise<string | null> {
  return invoke("get_config", { key });
}

export async function setConfig(key: string, value: string): Promise<void> {
  return invoke("set_config", { key, value });
}

/** The host's MIDI output ports by name; the emulators match on the name. */
export async function listMidiOutputs(): Promise<string[]> {
  return invoke("list_midi_outputs");
}

// Opens a manual in the system viewer. Path validation happens in Rust
// (must be under the data dir), so no broad opener capability is needed.
export async function openDocument(path: string): Promise<void> {
  return invoke("open_document", { path });
}

export async function setSeedingEnabled(enabled: boolean): Promise<void> {
  return invoke("set_seeding_enabled", { enabled });
}

export interface TransferStats {
  download_bps: number;
  upload_bps: number;
  uploaded_bytes: number;
  /** Connected peers across all collections - the readout that shows liveness
   *  when the rates are zero. */
  peers: number;
  /** False when no torrent is live - distinct from a live 0 B/s. */
  active: boolean;
}

export async function getTransferStats(): Promise<TransferStats> {
  return invoke("get_transfer_stats");
}

/** Transfer caps in KB/s; `null` means unlimited. */
export async function setRateLimits(upKbps: number | null, downKbps: number | null): Promise<void> {
  return invoke("set_rate_limits", { upKbps, downKbps });
}

export interface TorrentInfo {
  name: string;
  file_count: number;
  total_size: number;
  metadata_size: number;
}

export interface DownloadProgress {
  file_index: number;
  file_name: string;
  downloaded_bytes: number;
  total_bytes: number;
  progress: number;
  finished: boolean;
  installed: boolean;
  error: string | null;
  /** "initializing" while librqbit hashes existing on-disk files; on Windows
   *  with thousands of placeholders this can take 5–10 minutes for a 250GB+
   *  torrent before any pieces transfer. */
  torrent_state?: string | null;
  /** 0..1 of whole-torrent progress. During init = validation pass; once live
   *  = cumulative download. Used for the "Validating…" UI status. */
  torrent_progress?: number | null;
  /** 0..1 progress of the game's extras (GameData: manuals, videos, music) -
   *  they keep downloading after the game itself is installed. */
  extras_progress?: number | null;
  extras_done?: boolean | null;
  /** The archive is here, but the install waits on this other game's files. */
  waiting_for?: string | null;
}

export interface SetupStatus {
  phase: string;
  metadata_progress: DownloadProgress | null;
  dosbox_metadata_progress: DownloadProgress | null;
  games_imported: number;
  ready: boolean;
}

export async function getDefaultDataDir(): Promise<string> {
  return invoke("get_default_data_dir");
}

/** True when a folder holds nothing Exodium would recognise as game data.
 *  Used to catch the "I meant to move my library" misreading of Change. */
export async function dataDirIsEmpty(path: string): Promise<boolean> {
  return invoke("data_dir_is_empty", { path });
}

export async function getTorrentInfo(): Promise<TorrentInfo> {
  return invoke("get_torrent_info");
}

export async function setupStart(dataDir: string): Promise<string> {
  return invoke("setup_start", { dataDir });
}

export async function getSetupStatus(): Promise<SetupStatus> {
  return invoke("get_setup_status");
}

export async function setupImport(): Promise<number> {
  return invoke("setup_import");
}

export async function setupFromLocal(exodosPath: string): Promise<number> {
  return invoke("setup_from_local", { exodosPath });
}

export interface ExodosValidation {
  valid: boolean;
  hint: string;
}

export async function validateExodosDir(path: string): Promise<ExodosValidation> {
  return invoke("validate_exodos_dir", { path });
}

export async function initDownloadManager(): Promise<boolean> {
  return invoke("init_download_manager");
}

export async function factoryReset(deleteGameData: boolean): Promise<void> {
  return invoke("factory_reset", { deleteGameData });
}

export async function uninstallGame(id: number): Promise<string> {
  return invoke("uninstall_game", { id });
}

/** Discard saves and every in-game change, then unpack the ZIP again. */
export interface ResetOutcome {
  message: string;
  /** The archive was dropped after install: the game directory is wiped and
   *  the caller starts the download that unpacks a fresh copy. */
  redownload: boolean;
}

export async function resetGameData(id: number): Promise<ResetOutcome> {
  return invoke("reset_game_data", { id });
}

export interface ArchiveUsage { count: number; bytes: number }

/** Archives still on disk beside unpacked games (allocated size). */
export async function archiveUsage(): Promise<ArchiveUsage> {
  return invoke("archive_usage");
}

export async function removeInstalledArchives(): Promise<ArchiveUsage> {
  return invoke("remove_installed_archives");
}

export interface GameDiskUsage {
  game_bytes: number;
  archive_bytes: number;
  save_bytes: number;
}

export async function gameDiskUsage(id: number): Promise<GameDiskUsage> {
  return invoke("game_disk_usage", { id });
}

export type StorageCategoryId =
  | "games" | "archives" | "extras" | "saves" | "support" | "packs"
  | "pack_archives" | "reading" | "caches" | "configs" | "other";

export interface StorageCategory { id: StorageCategoryId; bytes: number; items: number }

export interface StorageOverview {
  folder: string;
  free_bytes: number;
  total_bytes: number;
  used_bytes: number;
  /** The rest of the volume, root reserve included. */
  other_bytes: number;
  categories: StorageCategory[];
}

/** Walks the whole data folder - seconds on a large library, so ask once
 *  per visit and cache. */
export async function storageOverview(): Promise<StorageOverview> {
  return invoke("storage_overview");
}

export interface GameStorage {
  id: number;
  title: string;
  collection: string;
  language: string;
  game_bytes: number;
  archive_bytes: number;
  save_bytes: number;
  last_played: string | null;
}

export async function installedGamesStorage(): Promise<GameStorage[]> {
  return invoke("installed_games_storage");
}

export interface Freed { items: number; bytes: number }

export async function clearMediaCaches(): Promise<Freed> {
  return invoke("clear_media_caches");
}

export async function deleteSaveBackups(): Promise<Freed> {
  return invoke("delete_save_backups");
}

export async function downloadGame(id: number): Promise<string> {
  return invoke("download_game", { id });
}

export async function getDownloadProgress(id: number): Promise<DownloadProgress | null> {
  return invoke("get_download_progress", { id });
}

/** Downloads the torrent session still owns after a restart. */
export async function listActiveDownloads(): Promise<{
  id: number; title: string; torrent_source: string; thumbnail_key: string | null; installed: boolean; complete: boolean;
  /** Paused by the user: no poll until it is resumed. */
  paused: boolean;
}[]> {
  return invoke("list_active_downloads");
}

export interface CollectionInfo {
  id: string;
  display_name: string;
  torrent_file: string;
  /** Catalogue rows in this collection - shown on the collection shelf. */
  game_count: number;
}

export async function getAvailableCollections(): Promise<CollectionInfo[]> {
  return invoke("get_available_collections");
}

/** `adopt` lets archives on disk ADD games to the library: Rescan and a
 *  data-dir change only, never the startup scan (§4). */
export async function scanInstalledGames(adopt = false): Promise<number> {
  return invoke("scan_installed_games", { adopt });
}

export async function getLogDir(): Promise<string> {
  return invoke("get_log_dir");
}

export async function openLogFolder(): Promise<void> {
  return invoke("open_log_folder");
}

// ── Content Packs ────────────────────────────────────────────────────────────

export interface ContentPackStatus {
  id: string;
  display_name: string;
  description: string;
  size_bytes: number;
  version: number;
  supersedes: string[];
  available: boolean;
  installed: boolean;
  installed_version?: number;
}

export interface ContentPackProgress {
  phase: string;
  downloaded_bytes: number;
  total_bytes: number;
  progress: number;
  finished: boolean;
  installed: boolean;
  error: string | null;
}

export async function listContentPacks(collection: string): Promise<ContentPackStatus[]> {
  return invoke("list_content_packs", { collection });
}

export async function installContentPack(collection: string, packId: string): Promise<void> {
  return invoke("install_content_pack", { collection, packId });
}

export async function uninstallContentPack(collection: string, packId: string): Promise<void> {
  return invoke("uninstall_content_pack", { collection, packId });
}

export async function getContentPackProgress(
  collection: string,
  packId: string,
): Promise<ContentPackProgress | null> {
  return invoke("get_content_pack_progress", { collection, packId });
}

export async function cancelContentPackInstall(collection: string, packId: string): Promise<void> {
  return invoke("cancel_content_pack_install", { collection, packId });
}

export async function getPreviewDir(collection: string): Promise<string> {
  return invoke("get_preview_dir", { collection });
}

export async function getPosterDir(collection: string): Promise<string> {
  return invoke("get_poster_dir", { collection });
}

export interface GameMetadata {
  manual_path: string | null;
  manual_kind: "pdf" | "txt" | "html" | null;
  /** Full-resolution paths - what the lightbox opens. */
  images: string[];
  /** Cached 160px copies, aligned 1:1 with `images` - what the strip renders.
   *  An entry equals its `images` counterpart when no thumbnail could be made. */
  thumbnails: string[];
}

export interface VideoStatus {
  /** "fetching" | "ready" | "none" | "error" */
  phase: string;
  /** 0..1 while fetching. */
  progress: number;
  total_bytes: number;
  path: string | null;
  error: string | null;
}

/** False where mounting a <video> would wedge WebKit (Linux without a
 *  GStreamer audio sink). */
export async function videoPlaybackSupported(): Promise<boolean> {
  return invoke("video_playback_supported");
}

/** End a running game's emulator (the Play button's "Stop game"). */
export async function stopGame(id: number): Promise<void> {
  return invoke("stop_game", { id });
}

/** True where the frontend must paint video frames itself
 *  (Linux + proprietary NVIDIA, videoCanvas.ts). */
export async function videoMirrorNeeded(): Promise<boolean> {
  return invoke("video_mirror_needed");
}

export async function startGameVideo(id: number): Promise<VideoStatus> {
  return invoke("start_game_video", { id });
}

export async function getVideoStatus(id: number): Promise<VideoStatus | null> {
  return invoke("get_video_status", { id });
}

export async function cancelGameVideo(id: number): Promise<void> {
  return invoke("cancel_game_video", { id });
}

/** Theme tracks come out of the same archive as the video and report the
 *  same shape: phase / progress / path. */
export type MediaStatus = VideoStatus;

export async function startGameMusic(id: number): Promise<MediaStatus> {
  return invoke("start_game_music", { id });
}

export async function getMusicStatus(id: number): Promise<MediaStatus | null> {
  return invoke("get_music_status", { id });
}

export async function cancelGameMusic(id: number): Promise<void> {
  return invoke("cancel_game_music", { id });
}

export interface MusicSupport {
  mp3: boolean;
  ogg: boolean;
}

/** Which theme formats the webview can play; per format, so a missing vorbis
 *  decoder only skips the .ogg tracks. Always true outside Linux. */
export async function musicPlaybackSupported(): Promise<MusicSupport> {
  return invoke("music_playback_supported");
}

export interface MusicCandidate {
  id: number;
  title: string;
  torrent_source: string | null;
  thumbnail_key: string | null;
  music_file: string;
}

/** Random games expected to carry a playable theme, for the shuffle queue. */
export async function musicShuffleCandidates(count: number): Promise<MusicCandidate[]> {
  return invoke("music_shuffle_candidates", { count });
}

export interface MusicCacheIndex {
  /** Game ids whose theme track is already in the music cache. */
  cached: number[];
  /** Game ids a finished probe found no theme for (`.nomusic` marker). */
  none: number[];
}

/** What the cache already knows, so the list can render its play affordances
 *  without a probe per row. */
export async function musicCacheIndex(): Promise<MusicCacheIndex> {
  return invoke("music_cache_index");
}

/** Playable URL for a media file. Linux answers with a localhost HTTP URL
 *  (WebKitGTK cannot play media through the asset protocol); macOS/Windows
 *  answer null - use convertFileSrc there. */
export async function mediaUrl(path: string): Promise<string | null> {
  return invoke("media_url", { path });
}

export async function getGameMetadata(
  collection: string,
  title: string,
  shortcode: string | null,
  manualPath: string | null,
): Promise<GameMetadata> {
  return invoke("get_game_metadata", { collection, title, shortcode, manualPath });
}

// ── Lesesaal (§19) ───────────────────────────────────────────────────────────

/** A magazine series, a book category or the catalog shelf. */
export interface Publication {
  id: number;
  /** "magazine" | "book" | "catalog" */
  kind: string;
  name: string;
  issue_count: number;
  first_year: number | null;
  last_year: number | null;
  cover_key: string | null;
  /** "EN" | "DE" */
  language: string;
  /** The system the series covers: "MS-DOS" | "Apple IIGS". */
  platform: string;
}

export interface Issue {
  id: number;
  key: string;
  publication_id: number;
  publication: string;
  kind: string;
  title: string;
  sort_title: string | null;
  year: number | null;
  release_date: string | null;
  publisher: string | null;
  developer: string | null;
  notes: string | null;
  /** Which torrent carries the archive: "eXoMedia" | "eXoDOS_GLP". */
  source: string;
  zip_file: string;
  /** A STORED archive inside `zip_file` that holds the entries (§19); null when
   *  `zip_file` is the archive itself. */
  inner_zip: string | null;
  /** Entry inside the archive; null for a runnable disk magazine. */
  entry_path: string | null;
  /** "pdf" | "image" | null */
  entry_kind: string | null;
  size_bytes: number;
  cover_key: string | null;
  runnable: boolean;
  launch_dir: string | null;
  issue_dir: string | null;
  launch_bat: string | null;
  command_line: string | null;
  /** eXo's run.bat placeholders for this issue, as a JSON object. */
  substitutions: string | null;
  /** "EN" | "DE" */
  language: string;
  /** Cover-disc videos filed with the issue; counted, not shown. */
  extras_count: number;
  /** The publication's platform: "MS-DOS" | "Apple IIGS". */
  platform: string;
  favorited: boolean;
  installed: boolean;
  last_page: number | null;
  last_opened: string | null;
}

/** eXo's "this game was covered in" link, page included. */
export interface Article {
  kind: string;
  page: number;
  issue_key: string;
  issue_title: string;
  publication: string;
  year: number | null;
  /** The issue's language, "EN" | "DE". */
  language: string;
}

/** Same shape as VideoStatus - one issue fetch, polled. */
export interface ReadingStatus {
  /** "fetching" | "ready" | "none" | "error" */
  phase: string;
  progress: number;
  total_bytes: number;
  path: string | null;
  error: string | null;
}

export async function listPublications(kind?: string): Promise<Publication[]> {
  return invoke("list_publications", { kind: kind ?? null });
}

export async function listIssues(
  kind?: string | null,
  publicationId?: number | null,
  query?: string | null,
): Promise<Issue[]> {
  return invoke("list_issues", {
    kind: kind ?? null,
    publicationId: publicationId ?? null,
    query: query ?? null,
  });
}

export async function getIssue(key: string): Promise<Issue | null> {
  return invoke("get_issue", { key });
}

export async function gameArticles(id: number): Promise<Article[]> {
  return invoke("game_articles", { id });
}

export async function setIssueFavorited(key: string, favorited: boolean): Promise<void> {
  return invoke("set_issue_favorited", { key, favorited });
}

export async function setIssuePage(key: string, page: number): Promise<void> {
  return invoke("set_issue_page", { key, page });
}

/** Start (or join) the fetch of one issue out of its Media Pack archive. */
export async function openIssue(key: string): Promise<ReadingStatus> {
  return invoke("open_issue", { key });
}

/** Issue keys whose document is already on disk. */
export async function readingCacheIndex(): Promise<string[]> {
  return invoke("reading_cache_index");
}

/** Delete one issue's document, or an extracted disk magazine's directory. */
export async function removeIssue(key: string): Promise<void> {
  return invoke("remove_issue", { key });
}

/** What the reading room occupies: downloaded issues and their total size. */

export async function getIssueStatus(key: string): Promise<ReadingStatus | null> {
  return invoke("get_issue_status", { key });
}

export async function cancelIssueFetch(key: string): Promise<void> {
  return invoke("cancel_issue_fetch", { key });
}

/** Fetch a disk magazine's files into the game root. Polled like openIssue. */
export async function installIssue(key: string): Promise<ReadingStatus> {
  return invoke("install_issue", { key });
}

export async function launchIssue(key: string): Promise<string> {
  return invoke("launch_issue", { key });
}

// ── Kids mode (§26) ──────────────────────────────────────────────────────────

export interface KidsStatus {
  enabled: boolean;
  locked: boolean;
  playlist_id: number | null;
  language: string;
  /** Seconds until the next PIN may be tried. */
  retry_in: number;
  pin_length: number | null;
}

/** A wrong PIN carries the wait the backend set; every PIN check shares it. */
export interface PinResult {
  ok: boolean;
  retry_in: number;
}

export async function kidsStatus(): Promise<KidsStatus> {
  return invoke("kids_status");
}

/** `playlistId` null finds or creates the "Kids" playlist. */
export async function kidsEnable(pin: string, playlistId: number | null, language: string): Promise<KidsStatus> {
  return invoke("kids_enable", { pin, playlistId, language });
}

export async function kidsUpdate(playlistId: number, language: string): Promise<KidsStatus> {
  return invoke("kids_update", { playlistId, language });
}

export async function kidsChangePin(oldPin: string, newPin: string): Promise<PinResult> {
  return invoke("kids_change_pin", { oldPin, newPin });
}

export async function kidsDisable(pin: string): Promise<PinResult> {
  return invoke("kids_disable", { pin });
}

export async function kidsUnlock(pin: string): Promise<PinResult> {
  return invoke("kids_unlock", { pin });
}

export async function kidsLock(): Promise<KidsStatus> {
  return invoke("kids_lock");
}

export async function kidsGames(): Promise<Game[]> {
  return invoke("kids_games");
}
