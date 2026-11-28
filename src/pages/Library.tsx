import { onMount, onCleanup, For, Show, createSignal, createMemo, createEffect, on } from "solid-js";
import { Portal } from "solid-js/web";
import {
  games, loading, error, hasMore, totalGames,
  fetchGames, fetchMoreGames, fetchAllGames,
  searchQuery,
  hasFetched,
  genreFilter, setGenreFilter,
  sortBy, setSortBy,
  collectionFilter, setCollectionFilter,
  playlistFilter, setPlaylistFilter,
  withMusic, setWithMusic,
  getFavoriteGames,
  lastGameLibraryChange,
} from "../stores/games";
import {
  playlists, userPlaylists, curatedPlaylists, loadPlaylists,
  setPlaylistDialog, deletePlaylist,
} from "../stores/playlists";
import { PackHintBanner } from "../components/PackHintBanner";
import { getGame, getGenres, getInstalledGames, getLibraryFingerprint, getRecentlyPlayed, getConfig, getAvailableCollections, getSectionKeys, getGames, importPlaylistPreview, exportPlaylist, playlistMissingCount, getGameRefs, type CollectionInfo, type Game, type ImportPreview, type Playlist } from "../api/tauri";
import { open as openFileDialog, save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import { GameCard } from "../components/GameCard";
import { IconEmptySearch, IconEmptyLibrary } from "../components/icons";
import { GameRow } from "../components/GameRow";
import { viewMode, applyViewMode, loadViewMode, setViewModeTransient, type ViewMode } from "../stores/view";
import { GameDetailPanel } from "../components/GameDetailPanel";
import { PlaylistNameDialog } from "../components/PlaylistNameDialog";
import { PlaylistImportDialog } from "../components/PlaylistImportDialog";
import { DownloadAllDialog } from "../components/DownloadAllDialog";
import { cancelQueued, queuedCount } from "../stores/batchDownloads";
import { SelectionBar } from "../components/SelectionBar";
import { attachMarquee } from "../components/marquee";
import {
  clearSelection, exitSelection, refOf, selectedRefs, selectionCount, selectionScope, selectMode, selectRange,
  selectRefs, setSelectMode, toggleSelected,
} from "../stores/selection";
import { CollectionShelf } from "../components/CollectionShelf";
import { LibraryShelf } from "../components/LibraryShelf";
import { endShelfSearch, ensureShelvesLoaded, isShelfCollapsed } from "../stores/shelves";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { Button } from "../components/Button";
import { Select } from "../components/Select";
import { showToast } from "../stores/toasts";
import { openGameRequest, setOpenGameRequest, musicUnsupported, refreshMusicIndex } from "../stores/music";
import { matchesLibraryQuery, jumpBarDisplayLabel, jumpBarIsWide, mobySectionKey } from "../util";
import { createLibraryPoll } from "../libraryPoll";
import { ReadingRoom } from "../components/ReadingRoom";
import { ViewToggle } from "../components/ViewToggle";
import { activeKidsPlaylist } from "../stores/kids";

type Tab = "library" | "browse" | "reading";

/** Merge fresh rows into a shelf list, keeping the object of every game
 *  whose state did not change so `<For>` does not remount its card. */
function mergeShelfList(prev: Game[], fresh: Game[]): Game[] {
  const prevById = new Map(prev.map(g => [g.id, g]));
  return fresh.map(f => {
    const old = prevById.get(f.id);
    // available_languages counts: a sibling variant's state lives there.
    if (old
      && old.installed === f.installed
      && old.in_library === f.in_library
      && old.favorited === f.favorited
      && old.available_languages === f.available_languages) {
      return old;
    }
    return f;
  });
}

type Section = { label: string; games: Game[]; index: number };

const sortOptions = [
  { value: "title", label: "Title A\u2013Z" },
  { value: "title_desc", label: "Title Z\u2013A" },
  { value: "year_desc", label: "Newest first" },
  { value: "year_asc", label: "Oldest first" },
  { value: "rating", label: "Top rated (LaunchBox)" },
  { value: "moby", label: "Top rated (MobyGames)" },
  { value: "genre", label: "Genre A\u2013Z" },
];

/** List-view columns (#21). `asc`/`desc` are order_clause arms; a column
 *  without `desc` sorts one way only (rating's bucket order is descending by
 *  design, genre mirrors the grid's sort select). Status is display-only. */
const listColumns: { label: string; cls: string; asc?: string; desc?: string; title?: string }[] = [
  { label: "Title", cls: "row-title", asc: "title", desc: "title_desc" },
  { label: "Year", cls: "row-year", asc: "year_asc", desc: "year_desc" },
  { label: "Genre", cls: "row-genre", asc: "genre" },
  { label: "Developer", cls: "row-dev", asc: "developer", desc: "developer_desc" },
  { label: "Publisher", cls: "row-pub", asc: "publisher", desc: "publisher_desc" },
  { label: "Rating", cls: "row-rating", asc: "rating", title: "LaunchBox community rating" },
  { label: "Moby", cls: "row-moby", asc: "moby", title: "MobyGames score" },
  { label: "Size", cls: "row-size", asc: "size", desc: "size_desc" },
  { label: "Status", cls: "row-status" },
];

export function Library(props: { onUseForKids: (playlistId: number) => void }) {
  let sentinelRef: HTMLDivElement | undefined;
  let libraryRef: HTMLDivElement | undefined;
  // The jump bar is a layout column beside the scroller, never an overlay:
  // a bar of publication names is wider than any gutter the grid could
  // reserve. Every tab's bar portals into this one slot.
  const [jumpBarSlot, setJumpBarSlot] = createSignal<HTMLDivElement>();
  const [sectionLabels, setSectionLabels] = createSignal<string[]>([]);
  const [activeTab, setActiveTab] = createSignal<Tab>("browse");
  // Direction of the last tab switch - "right" means new content slides in
  // from the right (forward), "left" from the left (backward). Drives the
  // CSS animation on the freshly mounted tab pane.
  const [tabSlideDir, setTabSlideDir] = createSignal<"right" | "left">("right");
  // The directional class carries `will-change`; drop it after the slide
  // (#24). animationend bubbles, hence the `target` check.
  const [tabSlideDone, setTabSlideDone] = createSignal(false);
  const tabPaneClass = () => tabSlideDone() ? "tab-pane" : `tab-pane tab-pane-${tabSlideDir()}`;
  const onTabSlideEnd = (e: AnimationEvent) => {
    if (e.target === e.currentTarget) { setTabSlideDone(true); }
  };
  const TAB_ORDER: Record<Tab, number> = { browse: 0, library: 1, reading: 2 };
  const switchTab = (tab: Tab) => {
    if (tab === activeTab()) { return; }
    setTabSlideDir(TAB_ORDER[tab] > TAB_ORDER[activeTab()] ? "right" : "left");
    setTabSlideDone(false);
    setActiveTab(tab);
    // The scroll container is shared between tabs - without the reset a
    // back-to-top button made visible in one tab sat orphaned on the other.
    setShowBackToTop(false);
    lastScrollTop = libraryRef?.scrollTop ?? 0;
  };
  const [genres, setGenres] = createSignal<string[]>([]);
  const [recentGames, setRecentGames] = createSignal<Game[]>([]);
  const [installedGames, setInstalledGames] = createSignal<Game[]>([]);
  const [favoriteGames, setFavoriteGames] = createSignal<Game[]>([]);
  const [collections, setCollections] = createSignal<{id: string, label: string, count: number, sub?: string}[]>([]);
  const [detailGame, setDetailGame] = createSignal<Game | null>(null);

  // The player bar's cover asks for the game behind the track it plays.
  createEffect(() => {
    const id = openGameRequest();
    if (id == null) { return; }
    setOpenGameRequest(null);
    getGame(id).then((fresh) => { if (fresh) { setDetailGame(fresh); } }).catch(() => {});
  });

  // Keep detailGame in sync with the games store so installed/in_library flags stay current
  createEffect(() => {
    const dg = detailGame();
    if (!dg?.id) { return; }
    const updated = games().find(g => g.id === dg.id);
    if (updated && (updated.installed !== dg.installed || updated.in_library !== dg.in_library)) {
      setDetailGame(updated);
    }
  });

  // Library change: refresh the shelves (separate queries) and re-fetch
  // the detail panel's row by id. `on`, so `detailGame` is read untracked:
  // the `setDetailGame(fresh)` below would otherwise re-run this effect
  // and every fetch round-trip became another refresh, forever (#40).
  createEffect(on(lastGameLibraryChange, (change) => {
    if (!change) { return; }
    void refreshShelves();
    // Playlist shelf cards show installed/in_library state too.
    refreshPlaylistShelves();
    const dg = detailGame();
    if (dg?.id === change.id) {
      getGame(change.id).then((fresh) => {
        if (fresh && detailGame()?.id === change.id) {
          setDetailGame(fresh);
        }
      }).catch(() => {});
    }
  }));

  // "Back to top" on upward scroll only, below the shelf; a delta filter
  // against trackpad jitter.
  const [showBackToTop, setShowBackToTop] = createSignal(false);
  let lastScrollTop = 0;
  const onLibraryScroll = () => {
    if (!libraryRef) { return; }
    const top = libraryRef.scrollTop;
    const delta = top - lastScrollTop;
    if (Math.abs(delta) > 2) {
      setShowBackToTop(top > 600 && delta < 0);
      lastScrollTop = top;
    }
  };

  const scrollToGame = (gameId: number) => {
    requestAnimationFrame(() => {
      const el = document.querySelector<HTMLElement>(`[data-game-id="${gameId}"]`);
      el?.scrollIntoView({ behavior: "smooth", block: "center" });
    });
  };

  // Compute separator label for a game based on current sort
  const groupKey = (game: Game): string => {
    switch (sortBy()) {
      case "title":
      case "title_desc": {
        const first = (game.sort_title ?? game.title)[0]?.toUpperCase() ?? "";
        return /[A-Z]/.test(first) ? first : "#";
      }
      case "year_asc":
      case "year_desc":
        return game.year != null ? String(game.year) : "Unknown";
      case "rating": {
        if (game.rating == null) { return "Unrated"; }
        const n = Math.round(game.rating);
        return "★".repeat(Math.max(0, n)) + "☆".repeat(Math.max(0, 5 - n));
      }
      case "moby":
        return mobySectionKey(game.moby_score);
      case "genre": {
        // Parent of the FIRST genre entry ("Sports / Baseball" -> Sports),
        // same as get_section_keys server-side.
        const raw = game.genre ?? "";
        const first = raw.split(";")[0].trim();
        const parent = first.split(" / ")[0].trim();
        return parent || "Unknown";
      }
      default:
        return "";
    }
  };

  // Group games into labelled sections; recomputes when games() or sortBy() changes
  const sections = createMemo<Section[]>(() => {
    const result: Section[] = [];
    let current: Section | null = null;
    for (const g of games()) {
      const key = groupKey(g);
      if (current === null || key !== current.label) {
        current = { label: key, games: [], index: result.length };
        result.push(current);
      }
      current.games.push(g);
    }
    return result;
  });

  // Sticky top for separators: tab bar (40px) + toolbar (60px). The collection
  // shelf scrolls away with the content, so it never joins the sticky stack.
  const separatorTop = () => "100px";

  const refreshSectionKeys = async () => {
    try {
      const keys = await getSectionKeys(sortBy(), searchQuery(), genreFilter(), collectionFilter(), false, playlistFilter(), withMusic());
      setSectionLabels(keys);
    } catch (e) {
      console.warn("[sectionKeys] failed:", e);
    }
  };

  // Section keys come from a separate query and go stale with the search.
  // Debounced on the same 300 ms as SearchBar's grid query, so a typed word
  // costs one catalogue scan instead of one per character.
  let sectionKeyTimer: ReturnType<typeof setTimeout> | undefined;
  createEffect(() => {
    searchQuery();
    clearTimeout(sectionKeyTimer);
    sectionKeyTimer = setTimeout(refreshSectionKeys, 300);
  });
  onCleanup(() => clearTimeout(sectionKeyTimer));

  // Jump bar labels: prefer backend-supplied (all keys, deduplicated), fall back to loaded sections
  const jumpBarLabels = createMemo(() => {
    const backend = sectionLabels();
    if (backend.length > 0) { return backend; }
    return [...new Set(sections().map(s => s.label).filter(Boolean))];
  });

  const jumpToSection = async (label: string) => {
    const scroll = () => {
      const el = document.querySelector<HTMLElement>(`[data-section-label="${CSS.escape(label)}"]`);
      if (!el || !libraryRef) { return; }
      // The separator is sticky and reports its stuck position; measure the
      // grid sibling and back out the separator's height.
      const grid = el.nextElementSibling as HTMLElement | null;
      const anchor = grid ?? el;
      const rect = anchor.getBoundingClientRect();
      const containerRect = libraryRef.getBoundingClientRect();
      const sepHeight = grid ? el.offsetHeight : 0;
      const targetTop = parseInt(separatorTop()) || 100;
      libraryRef.scrollBy({
        top: rect.top - containerRect.top - targetTop - sepHeight,
        behavior: "smooth",
      });
    };
    const el = document.querySelector(`[data-section-label="${CSS.escape(label)}"]`);
    if (el) {
      scroll();
    } else {
      await fetchAllGames();
      requestAnimationFrame(scroll);
    }
  };

  // Parent/child genre tree from " / " entries; a parent is synthesized
  // when only children exist, and selecting it filters by prefix (LIKE).
  const genreOptions = createMemo(() => {
    const flat = genres();
    type Opt = { value: string; label: string; depth?: number; triggerLabel?: string };
    const result: Opt[] = [{ value: "", label: "All Genres" }];

    const groups = new Map<string, string[]>();
    for (const g of flat) {
      const idx = g.indexOf(" / ");
      if (idx < 0) {
        if (!groups.has(g)) { groups.set(g, []); }
      } else {
        const parent = g.slice(0, idx);
        const child = g.slice(idx + 3);
        const list = groups.get(parent) ?? [];
        list.push(child);
        groups.set(parent, list);
      }
    }

    const sortedParents = [...groups.keys()].sort((a, b) => a.localeCompare(b));
    for (const parent of sortedParents) {
      const children = (groups.get(parent) ?? []).slice().sort((a, b) => a.localeCompare(b));
      result.push({ value: parent, label: parent, depth: 0 });
      for (const child of children) {
        const full = `${parent} / ${child}`;
        result.push({
          value: full,
          label: child,
          depth: 1,
          // Trigger shows full path so the active filter is unambiguous;
          // dropdown row shows only the child name because the parent
          // header already supplies the context.
          triggerLabel: full,
        });
      }
    }

    return result;
  });

  // Dropdown: All Games, then user playlists, then eXo's curated lists.
  // Headers are display-only rows (skipped by keyboard nav / matching).
  const playlistOptions = createMemo(() => {
    type Opt = { value: string; label: string; triggerLabel?: string; header?: boolean };
    const result: Opt[] = [{ value: "", label: "All Games" }];
    const user = userPlaylists();
    const curated = curatedPlaylists();
    if (user.length > 0) {
      result.push({ value: "__user", label: "My Playlists", header: true });
      for (const p of user) {
        result.push({ value: String(p.id), label: `${p.name} (${p.game_count})`, triggerLabel: p.name });
      }
    }
    if (curated.length > 0) {
      result.push({ value: "__curated", label: "Curated", header: true });
      for (const p of curated) {
        result.push({ value: String(p.id), label: `${p.name} (${p.game_count})`, triggerLabel: p.name });
      }
    }
    return result;
  });

  const activePlaylist = createMemo(() =>
    playlists().find((p) => p.id === playlistFilter()) ?? null
  );

  const applyPlaylistFilter = (value: string) => {
    setPlaylistFilter(value ? Number(value) : null);
    fetchGames();
    refreshSectionKeys();
  };

  // The chip switches to the list transiently (the ▶ lives on rows) and
  // only switches back if it made the switch (§14).
  let prevViewMode: ViewMode = "grid";
  const toggleWithMusic = () => {
    if (withMusic()) {
      setWithMusic(false);
      if (viewMode() === "list" && prevViewMode === "grid") { setViewModeTransient("grid"); }
    } else {
      prevViewMode = viewMode();
      if (viewMode() === "grid") { setViewModeTransient("list"); }
      setWithMusic(true);
      void refreshMusicIndex();
    }
    fetchGames();
    refreshSectionKeys();
  };

  // My Library: one shelf per user playlist. Fetched per-playlist (small
  // lists) and kept fresh alongside the other shelves.
  const [playlistShelves, setPlaylistShelves] = createSignal<Map<number, Game[]>>(new Map());
  const [shelfMenu, setShelfMenu] = createSignal<{ playlist: Playlist; x: number; y: number } | null>(null);
  const [confirmDelete, setConfirmDelete] = createSignal<Playlist | null>(null);
  const [importPreview, setImportPreview] = createSignal<ImportPreview | null>(null);
  const [downloadAll, setDownloadAll] = createSignal<Playlist | null>(null);
  /** Games "Download playlist" would fetch, per playlist; 0 disables it. */
  const [missingByPlaylist, setMissingByPlaylist] = createSignal<Record<number, number>>({});
  // The old answer goes first: SQLite hands a deleted playlist's id to the
  // next one, which must not inherit "nothing to download" from it.
  const refreshMissing = (id: number) => {
    setMissingByPlaylist(({ [id]: _stale, ...rest }) => rest);
    playlistMissingCount(id)
      .then((n) => setMissingByPlaylist((m) => ({ ...m, [id]: n })))
      .catch(() => {});
  };
  const nothingToDownload = (id: number) => missingByPlaylist()[id] === 0;
  const NOTHING_TO_DOWNLOAD = "Every game in this playlist is installed or downloading";
  createEffect(on([() => activePlaylist()?.id, lastGameLibraryChange, downloadAll], ([id]) => {
    if (id != null) { refreshMissing(id); }
  }));

  const startImport = async () => {
    const path = await openFileDialog({
      multiple: false,
      filters: [{ name: "Game lists", extensions: ["txt", "csv"] }],
    });
    if (typeof path !== "string") { return; }
    try {
      setImportPreview(await importPlaylistPreview(path));
    } catch (e) {
      showToast("Couldn't read the list", "error", { detail: String(e) });
    }
  };

  const startExport = async (playlist: Playlist) => {
    const path = await saveFileDialog({
      defaultPath: `${playlist.name.replace(/[\\/:*?"<>|]/g, "-")}.csv`,
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (!path) { return; }
    try {
      await exportPlaylist(playlist.id, path);
      showToast(`Exported "${playlist.name}"`, "success");
    } catch (e) {
      showToast(`Couldn't export "${playlist.name}"`, "error", { detail: String(e) });
    }
  };

  // Epoch guard, same idea as stores/games.ts fetchEpoch: a slower
  // pre-mutation batch resolving after a post-mutation one must not
  // overwrite the fresher shelf state.
  let shelvesEpoch = 0;
  const refreshPlaylistShelves = async () => {
    const user = userPlaylists();
    const epoch = ++shelvesEpoch;
    try {
      const entries = await Promise.all(user.map(async (p) => {
        const result = await getGames(1, 500, "", "", "title", "", false, p.id);
        return [p.id, result.games] as const;
      }));
      if (epoch !== shelvesEpoch) { return; }
      setPlaylistShelves((prev) => {
        const next = new Map<number, Game[]>();
        for (const [id, fresh] of entries) {
          next.set(id, mergeShelfList(prev.get(id) ?? [], fresh));
        }
        return next;
      });
    } catch (e) {
      console.warn("[Library] refreshPlaylistShelves failed:", e);
    }
  };

  // Refetch shelves whenever the playlist list changes (reads userPlaylists()
  // synchronously, so the effect tracks the playlists signal). Membership
  // only changes through this app's own mutations - no polling needed.
  createEffect(() => {
    refreshPlaylistShelves();
  });

  // ── Search on My Library ────────────────────────────────────────────────
  // Shelves are in memory, so the shared search box filters them locally
  // (`matchesLibraryQuery`, variant titles included).
  const librarySearch = () => searchQuery().trim();
  const filterShelf = (list: Game[]) => {
    const q = librarySearch();
    return q ? list.filter((g) => matchesLibraryQuery(g, q)) : list;
  };

  const shownRecent = createMemo(() => filterShelf(recentGames()));
  const shownFavorites = createMemo(() => filterShelf(favoriteGames()));
  const shownInstalled = createMemo(() => filterShelf(installedGames()));
  const shownPlaylistGames = (playlistId: number) =>
    filterShelf(playlistShelves().get(playlistId) ?? []);
  /** Playlist shelves render even when empty (they carry the "add games" hint),
   *  but a shelf with no search hits is noise - hide it while searching. */
  const shownPlaylists = createMemo(() =>
    librarySearch()
      ? userPlaylists().filter((p) => shownPlaylistGames(p.id).length > 0)
      : userPlaylists()
  );
  const libraryHasMatches = () =>
    shownRecent().length > 0 || shownFavorites().length > 0
    || shownInstalled().length > 0 || shownPlaylists().length > 0;

  /** Every shelf key that exists, rendered or not: what Alt-click folds. */
  const allShelfKeys = createMemo(() =>
    ["recent", "favorites", "installed", ...userPlaylists().map((p) => `pl-${p.id}`)]
  );
  ensureShelvesLoaded(); // now, not at the first shelf: its games wait for it
  createEffect(on(librarySearch, (q) => { if (!q) { endShelfSearch(); } }, { defer: true }));

  // My Library jump bar: one entry per rendered (search-filtered) shelf.
  const libraryShelves = createMemo<{ key: string; label: string }[]>(() => {
    const shelves: { key: string; label: string }[] = [];
    if (shownRecent().length > 0) { shelves.push({ key: "recent", label: "Recent" }); }
    if (shownFavorites().length > 0) { shelves.push({ key: "favorites", label: "Favorites" }); }
    if (shownInstalled().length > 0) { shelves.push({ key: "installed", label: "Installed" }); }
    for (const p of shownPlaylists()) {
      shelves.push({ key: `pl-${p.id}`, label: p.name });
    }
    return shelves;
  });

  const jumpToShelf = (key: string) => {
    const el = document.querySelector<HTMLElement>(`[data-shelf-key="${CSS.escape(key)}"]`);
    if (!el || !libraryRef) { return; }
    const rect = el.getBoundingClientRect();
    const containerRect = libraryRef.getBoundingClientRect();
    // Land the shelf title at its sticky slot (tab bar is 40px).
    libraryRef.scrollBy({ top: rect.top - containerRect.top - 40, behavior: "smooth" });
  };

  const handleShelfDelete = async (playlist: Playlist) => {
    setShelfMenu(null);
    try {
      await deletePlaylist(playlist.id);
      showToast(`Deleted "${playlist.name}"`, "success");
      if (playlistFilter() === playlist.id) {
        applyPlaylistFilter("");
      }
    } catch (e) {
      showToast(`Couldn't delete "${playlist.name}"`, "error", { detail: String(e) });
    }
  };

  const refreshRecent = async () => {
    try {
      const fresh = await getRecentlyPlayed(12);
      setRecentGames((prev) => mergeShelfList(prev, fresh));
    } catch (e) {
      console.warn("[Library] refreshRecent failed:", e);
    }
  };

  const refreshInstalled = async () => {
    try {
      const fresh = await getInstalledGames();
      setInstalledGames((prev) => mergeShelfList(prev, fresh));
    } catch (e) {
      console.warn("[Library] refreshInstalled failed:", e);
    }
  };

  const refreshFavorites = async () => {
    try {
      const fresh = await getFavoriteGames();
      setFavoriteGames((prev) => mergeShelfList(prev, fresh));
    } catch (e) {
      console.warn("[Library] refreshFavorites failed:", e);
    }
  };

  // The shelves' lists are megabytes on a big library, so the 5 s tick asks for
  // a fingerprint and fetches them only when it moved.
  const libraryPoll = createLibraryPoll({
    fingerprint: getLibraryFingerprint,
    refresh: () => { refreshRecent(); refreshInstalled(); refreshFavorites(); },
    paused: () => document.documentElement.classList.contains("app-inactive"),
  });
  const refreshShelves = async () => {
    await libraryPoll.prime();
    refreshRecent();
    refreshInstalled();
    refreshFavorites();
  };

  const handleFavoriteChanged = (id: number, favorited: boolean) => {
    // Not updateGameFavorited: a new object remounts the card (flicker).
    // The card tracks the state itself; games() heals on the next fetch.
    if (!favorited) {
      setFavoriteGames(prev => prev.filter(g => g.id !== id));
    } else {
      const game = games().find(g => g.id === id);
      if (game) {
        setFavoriteGames(prev => [...prev, { ...game, favorited: true }]);
      } else {
        refreshFavorites();
      }
    }
  };

  const refreshGenres = async () => {
    try {
      setGenres(await getGenres(collectionFilter() || ""));
    } catch {}
  };

  onMount(() => {
    // Register synchronously: after the first await in onMount the owner is
    // gone and onCleanup never runs.
    const observer = new IntersectionObserver(
      (entries) => {
        // hasFetched guards the initial mount: hasMore defaults to true, and
        // the sentinel is visible in the empty grid before page 1 loads.
        if (entries[0].isIntersecting && hasFetched() && hasMore() && !loading() && activeTab() === "browse") {
          fetchMoreGames();
        }
      },
      { rootMargin: "400px" }
    );

    if (sentinelRef) { observer.observe(sentinelRef); }

    libraryPoll.start();
    onCleanup(() => { libraryPoll.stop(); observer.disconnect(); });

    loadViewMode();

    (async () => {
      await libraryPoll.prime();
      // Load recently played first - if any exist, auto-switch to My Library tab.
      const recent = await getRecentlyPlayed(12).catch(() => [] as Game[]);
      setRecentGames(recent);
      if (recent.length > 0) {
        setActiveTab("library");
      }

      refreshInstalled();
      refreshFavorites();
      loadPlaylists(); // shelf fetch follows via the playlists() effect

      try {
        const [colStr, available] = await Promise.all([
          getConfig("collections"),
          getAvailableCollections(),
        ]);
        if (colStr) {
          const infoMap: Record<string, CollectionInfo> = {};
          for (const c of available) {
            infoMap[c.id] = c;
          }
          const cols: {id: string, label: string, count: number, sub?: string}[] = colStr.split(",")
            .map((id) => ({
              id,
              label: infoMap[id]?.display_name || id,
              count: infoMap[id]?.game_count ?? 0,
            }))
            .sort((a, b) => a.id === "eXoDOS" ? -1 : b.id === "eXoDOS" ? 1 : 0);
          // "All" (empty id) leads the shelf, without a count: summing rows
          // would double-count merged variants.
          if (cols.length > 1) {
            cols.unshift({
              id: "",
              label: "All",
              count: 0,
              sub: `${cols.length} collections`,
            });
          }
          setCollections(cols);
          if (cols.length > 0 && !collectionFilter()) {
            setCollectionFilter(cols[0].id);
          }
        }
      } catch {}

      refreshGenres();
      fetchGames();
    })();
  });

  const applyFilter = (setter: (v: string) => void) => (value: string) => {
    setter(value);
    fetchGames();
    refreshSectionKeys();
  };

  // Column-header sorting: first click sorts ascending, a second click flips
  // to descending where an arm exists. Same signal as the grid's sort select.
  const sortByColumn = (col: typeof listColumns[number]) => {
    if (!col.asc) { return; }
    const next = sortBy() === col.asc && col.desc ? col.desc : col.asc;
    // Re-clicking a one-way column (Genre, Rating) is a no-op sort change -
    // without this guard it still refetched page 1 and threw away the
    // user's scroll position.
    if (next === sortBy()) { return; }
    applyFilter(setSortBy)(next);
  };

  // The grid has no entry for the list's column sorts; fall back.
  const switchView = (mode: "grid" | "list") => {
    applyViewMode(mode);
    if (mode === "grid" && !sortOptions.some((o) => o.value === sortBy())) {
      applyFilter(setSortBy)("title");
    }
  };

  const columnIndicator = (col: typeof listColumns[number]) => {
    // The rating sorts are descending by design - show them as such.
    if (sortBy() === col.asc) { return col.asc === "rating" || col.asc === "moby" ? " ▼" : " ▲"; }
    if (col.desc && sortBy() === col.desc) { return " ▼"; }
    return "";
  };

  // ── Multi-select (§25) ────────────────────────────────────────────────
  /** The rendered games of a selection list, in their on-screen order. */
  const scopeGames = (scope: string): Game[] => {
    if (scope === "browse") { return games(); }
    const key = scope.slice("shelf:".length);
    if (key === "recent") { return shownRecent(); }
    if (key === "favorites") { return shownFavorites(); }
    if (key === "installed") { return shownInstalled(); }
    return key.startsWith("pl-") ? shownPlaylistGames(Number(key.slice(3))) : [];
  };
  /** Modifier clicks select; in Select mode every click does. */
  const pick = (scope: string) => (game: Game, e: MouseEvent): boolean => {
    if (e.shiftKey && selectionScope() === scope && selectionCount() > 0) {
      selectRange(scope, scopeGames(scope), game);
      return true;
    }
    if (e.metaKey || e.ctrlKey || e.shiftKey || selectMode()) {
      toggleSelected(scope, game);
      return true;
    }
    return false;
  };
  const refsOf = (scope: string, ids: number[]) => {
    const wanted = new Set(ids);
    return scopeGames(scope).filter((g) => g.id != null && wanted.has(g.id)).map(refOf).filter((r) => r != null);
  };
  /** The user playlist the selection's list shows - what "Remove" acts on. */
  const selectionPlaylist = (): Playlist | null => {
    const scope = selectionScope();
    if (scope === "browse") {
      const p = activePlaylist();
      return p?.kind === "user" ? p : null;
    }
    const m = scope?.match(/^shelf:pl-(\d+)$/);
    return m ? userPlaylists().find((p) => p.id === Number(m[1])) ?? null : null;
  };
  /** Browse selects every match of the filter, loaded or not; a shelf, its games. */
  const selectAll = async () => {
    const scope = activeTab() === "browse" ? "browse" : selectionScope();
    if (!scope || (scope !== "browse" && isShelfCollapsed(scope.slice("shelf:".length), !!librarySearch()))) {
      showToast("Pick a game in a shelf first - Select all then takes the whole shelf", "info");
      return;
    }
    if (scope !== "browse") {
      selectRefs(scope, scopeGames(scope).map(refOf).filter((r) => r != null));
      return;
    }
    try {
      selectRefs("browse", await getGameRefs(
        searchQuery(), genreFilter(), sortBy(), collectionFilter(), false, playlistFilter(), withMusic(),
      ));
    } catch (e) {
      showToast("Couldn't select all games", "error", { detail: String(e) });
    }
  };
  const afterSelectionChange = () => {
    refreshFavorites();
    if (selectionScope() === "browse" && playlistFilter() != null) { fetchGames(); }
  };
  const SelectToggle = () => (
    <button
      class={`filter-chip ${selectMode() ? "active" : ""}`}
      data-testid="select-mode"
      title="Select several games (or Cmd/Ctrl-click, Shift-click, drag a frame)"
      onClick={() => (selectMode() ? exitSelection() : setSelectMode(true))}
    >Select</button>
  );
  // A selection belongs to the list it was made in.
  createEffect(on(activeTab, exitSelection, { defer: true }));
  createEffect(on(
    [searchQuery, genreFilter, collectionFilter, playlistFilter, withMusic],
    () => { if (selectionScope() === "browse") { clearSelection(); } },
    { defer: true },
  ));
  onMount(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) { return; }
      // Ark marks the Escape it dismisses on; a dialog that keeps it (closing, closeOnEscape off) still owns it.
      if (e.target instanceof Element && e.target.closest('[role="dialog"]')) { return; }
      if (selectMode() || selectionCount() > 0) { exitSelection(); }
    };
    window.addEventListener("keydown", onKey);
    let marqueeBase: ReturnType<typeof selectedRefs> = [];
    const detach = libraryRef
      ? attachMarquee(libraryRef, {
        onStart: (zone, additive) => {
          marqueeBase = additive && selectionScope() === zone ? selectedRefs() : [];
        },
        onSelect: (zone, ids) => selectRefs(zone, [...marqueeBase, ...refsOf(zone, ids)]),
        onEmptyClick: (zone) => { if (selectionScope() === zone) { clearSelection(); } },
      })
      : () => {};
    onCleanup(() => {
      window.removeEventListener("keydown", onKey);
      detach();
    });
  });

  // Shelf body in the current view mode. No sortable header here: a shelf's
  // order is its own semantic (recency, install state, playlist order).
  const ShelfGames = (p: { games: Game[]; shelf: string }) => (
    <Show
      when={viewMode() === "list"}
      fallback={
        <div class="game-grid" data-testid="shelf-grid">
          <For each={p.games}>
            {(game) => (
              <GameCard
                game={game}
                onFavoriteChanged={handleFavoriteChanged}
                onDetail={setDetailGame}
                selectScope={`shelf:${p.shelf}`}
                onPick={pick(`shelf:${p.shelf}`)}
              />
            )}
          </For>
        </div>
      }
    >
      <div class="game-list">
        <For each={p.games}>
          {(game) => (
            <GameRow
              game={game}
              onFavoriteChanged={handleFavoriteChanged}
              onDetail={setDetailGame}
              selectScope={`shelf:${p.shelf}`}
              onPick={pick(`shelf:${p.shelf}`)}
            />
          )}
        </For>
      </div>
    </Show>
  );

  const switchCollection = (id: string) => {
    setCollectionFilter(id);
    refreshGenres();
    fetchGames();
    refreshSectionKeys();
  };


  return (
    <div class="library-shell">
    <div class="library" ref={libraryRef} onScroll={onLibraryScroll}>
      {/* ── Tab bar ── */}
      <div class="lib-tabs">
        <button
          class={`lib-tab ${activeTab() === "browse" ? "active" : ""}`}
          data-testid="tab-browse"
          onClick={() => switchTab("browse")}
        >
          Browse
          <Show when={totalGames() > 0}>
            <span class="lib-tab-count">{totalGames().toLocaleString()}</span>
          </Show>
        </button>
        <button
          class={`lib-tab ${activeTab() === "library" ? "active" : ""}`}
          data-testid="tab-library"
          onClick={() => switchTab("library")}
        >
          My Library
          <Show when={installedGames().length > 0}>
            <span class={`lib-tab-count ${activeTab() === "library" ? "active" : ""}`}>{installedGames().length} installed</span>
          </Show>
        </button>
        <button
          class={`lib-tab ${activeTab() === "reading" ? "active" : ""}`}
          data-testid="tab-reading"
          onClick={() => switchTab("reading")}
        >
          Reading Room
        </button>
      </div>

      {/* ── Browse tab ── */}
      <Show when={activeTab() === "browse"}>
        <div class={tabPaneClass()} onAnimationEnd={onTabSlideEnd}>
        <Show when={collections().length > 1}>
          <div class="collection-bar">
            <CollectionShelf
              collections={collections()}
              active={collectionFilter()}
              onSelect={switchCollection}
            />
          </div>
        </Show>
        <div class="library-toolbar">
          <Show when={genres().length > 1}>
            <Select
              class="select-wide"
              options={genreOptions()}
              value={genreFilter()}
              onChange={applyFilter(setGenreFilter)}
              placeholder="All Genres"
            />
          </Show>
          <Show when={playlists().length > 0}>
            <Select
              class="select-wide"
              options={playlistOptions()}
              value={playlistFilter() != null ? String(playlistFilter()) : ""}
              onChange={applyPlaylistFilter}
              placeholder="Playlists"
            />
          </Show>
          <Show when={!musicUnsupported()}>
            <button
              class={`filter-chip ${withMusic() ? "active" : ""}`}
              onClick={toggleWithMusic}
              title="Only games with a theme track"
            >♪ With theme</button>
          </Show>
          <Show when={viewMode() === "grid"}>
            <Select
              options={sortOptions}
              value={sortBy()}
              onChange={applyFilter(setSortBy)}
              placeholder="Sort by"
            />
          </Show>
          <Show when={totalGames() > 0}>
            <span class="results-count">{totalGames().toLocaleString()} games</span>
          </Show>
          <SelectToggle />
          <ViewToggle mode={viewMode()} onChange={switchView} />
        </div>

        <Show when={activePlaylist()}>
          <div class="playlist-hero">
            <div class="playlist-hero-text">
              <div class="playlist-hero-title">
                {activePlaylist()!.name}
                {/* totalGames(), not game_count: the grid also applies
                    search/genre/collection, and the header must never
                    contradict what's actually rendered below. */}
                <span class="playlist-hero-count">
                  {totalGames().toLocaleString()} games
                </span>
              </div>
              <Show when={activePlaylist()!.description}>
                <div class="playlist-hero-desc">{activePlaylist()!.description}</div>
              </Show>
            </div>
            <div class="playlist-hero-actions">
              <Show when={queuedCount(activePlaylist()!.id) > 0}>
                <Button variant="small" onClick={() => cancelQueued(activePlaylist()!.id)}>
                  Cancel queued
                </Button>
              </Show>
              <span title={nothingToDownload(activePlaylist()!.id) ? NOTHING_TO_DOWNLOAD : undefined}>
                <Button
                  variant="small"
                  data-testid="playlist-hero-download-all"
                  disabled={nothingToDownload(activePlaylist()!.id)}
                  onClick={() => setDownloadAll(activePlaylist())}
                >
                  Download playlist…
                </Button>
              </span>
              <button
                class="playlist-hero-clear"
                title="Show all games"
                onClick={() => applyPlaylistFilter("")}
              >✕</button>
            </div>
          </div>
        </Show>

        {/* In the All view the grid is dominated by eXoDOS covers, so the
            poster-pack nudge keys on eXoDOS there - without the mapping the
            banner never fired again once All became the default (its empty-id
            guard reads "" as "not loaded"). */}
        <PackHintBanner collection={collectionFilter() || "eXoDOS"} />

        <Show when={error()}>
          <div class="error">{error()}</div>
        </Show>

        <Show when={hasFetched() && !loading() && !error() && games().length === 0}>
          <div class="lib-empty">
            <div class="lib-empty-icon"><IconEmptySearch /></div>
            <div class="lib-empty-text">
              {searchQuery() ? `No results for "${searchQuery()}"` : "No games match these filters"}
            </div>
            <div class="lib-empty-sub">Try a different search or clear the genre filter</div>
          </div>
        </Show>

        <Show when={viewMode() === "grid"}>
          <div class="sections-list" data-testid="browse-grid" data-select-zone="browse">
            <For each={sections()}>
              {(section) => (
                <>
                  <Show when={section.label}>
                    <div
                      id={`sep-${section.index}`}
                      data-section-label={section.label}
                      class="grid-separator"
                      style={{ top: separatorTop() }}
                    >
                      {section.label}
                    </div>
                  </Show>
                  <div class="game-grid game-section">
                    <For each={section.games}>
                      {(game) => (
                        <GameCard
                          game={game}
                          onFavoriteChanged={handleFavoriteChanged}
                          onDetail={setDetailGame}
                          selectScope="browse"
                          onPick={pick("browse")}
                        />
                      )}
                    </For>
                  </div>
                </>
              )}
            </For>
          </div>
        </Show>
        <Show when={viewMode() === "list"}>
          <div class="game-list" data-select-zone="browse">
            <div class="game-list-header" style={{ top: separatorTop() }}>
              <span class="row-fav" />
              <span class="row-play" />
              <span class="row-cover" />
              <For each={listColumns}>
                {(col) => (
                  <button
                    class={`list-col ${col.cls}${col.asc ? " sortable" : ""}`}
                    disabled={!col.asc}
                    title={col.title}
                    onClick={() => sortByColumn(col)}
                  >
                    {col.label}{columnIndicator(col)}
                  </button>
                )}
              </For>
            </div>
            <For each={games()}>
              {(game) => (
                <GameRow
                  game={game}
                  onFavoriteChanged={handleFavoriteChanged}
                  onDetail={setDetailGame}
                  selectScope="browse"
                  onPick={pick("browse")}
                />
              )}
            </For>
          </div>
        </Show>
        </div>
      </Show>

      {/* ── My Library tab ── */}
      <Show when={activeTab() === "library"}>
        <div class={tabPaneClass()} onAnimationEnd={onTabSlideEnd}>
        {/* Not sticky: the shelf titles stick at the tab bar's edge (top:
            40px) and a sticky toolbar would sit on top of them. */}
        <div class="library-toolbar library-toolbar-plain">
          <SelectToggle />
          <ViewToggle mode={viewMode()} onChange={switchView} />
        </div>
        <Show
          when={libraryHasMatches()}
          fallback={
            <Show
              when={librarySearch()}
              fallback={
                <div class="lib-empty">
                  <div class="lib-empty-icon"><IconEmptyLibrary /></div>
                  <div class="lib-empty-text">No games yet</div>
                  <div class="lib-empty-sub">Switch to Browse to find and download games, or start from a list you already have</div>
                  <div class="lib-empty-actions">
                    <button class="lib-empty-btn" onClick={() => switchTab("browse")}>Browse games</button>
                    <button class="lib-empty-btn secondary" data-testid="playlist-import-empty" onClick={() => void startImport()}>
                      Import a list…
                    </button>
                  </div>
                </div>
              }
            >
              {/* Searching with no hits is a different situation from an empty
                  library - offer the whole catalogue instead of "download
                  something first". The query carries over to Browse. */}
              <div class="lib-empty">
                <div class="lib-empty-icon"><IconEmptySearch /></div>
                <div class="lib-empty-text">Nothing in your library matches "{searchQuery()}"</div>
                <div class="lib-empty-sub">It may still be in the full collection</div>
                <button class="lib-empty-btn" onClick={() => switchTab("browse")}>Search all games</button>
              </div>
            </Show>
          }
        >
          <Show when={shownRecent().length > 0}>
            <LibraryShelf shelf="recent" title="Recently Played" count={shownRecent().length} allShelves={allShelfKeys()} searching={!!librarySearch()}>
              <ShelfGames games={shownRecent()} shelf="recent" />
            </LibraryShelf>
          </Show>

          <Show when={shownFavorites().length > 0}>
            <LibraryShelf shelf="favorites" title="Favorites" count={shownFavorites().length} allShelves={allShelfKeys()} searching={!!librarySearch()}>
              <ShelfGames games={shownFavorites()} shelf="favorites" />
            </LibraryShelf>
          </Show>

          <Show when={shownInstalled().length > 0}>
            <LibraryShelf shelf="installed" title="Installed" count={shownInstalled().length} allShelves={allShelfKeys()} searching={!!librarySearch()}>
              <ShelfGames games={shownInstalled()} shelf="installed" />
            </LibraryShelf>
          </Show>

          <For each={shownPlaylists()}>
            {(playlist) => (
              <LibraryShelf
                shelf={`pl-${playlist.id}`}
                title={playlist.name}
                count={librarySearch() ? shownPlaylistGames(playlist.id).length : playlist.game_count}
                allShelves={allShelfKeys()}
                searching={!!librarySearch()}
                actions={
                  <button
                    class="shelf-menu-btn"
                    data-testid="shelf-menu"
                    title="Playlist options"
                    onClick={(e) => {
                      e.stopPropagation();
                      refreshMissing(playlist.id);
                      setShelfMenu({ playlist, x: e.clientX, y: e.clientY });
                    }}
                  >⋯</button>
                }
              >
                <Show
                  when={shownPlaylistGames(playlist.id).length > 0}
                  fallback={
                    <div class="playlist-shelf-empty">
                      Right-click any game and choose "Add to playlist"
                    </div>
                  }
                >
                  <ShelfGames games={shownPlaylistGames(playlist.id)} shelf={`pl-${playlist.id}`} />
                </Show>
              </LibraryShelf>
            )}
          </For>

          <div class="playlist-new-row">
            <button
              class="playlist-new-btn"
              onClick={() => setPlaylistDialog({ mode: "create" })}
            >＋ New playlist</button>
            <button class="playlist-new-btn" data-testid="playlist-import" onClick={() => void startImport()}>
              Import list…
            </button>
          </div>
        </Show>
        </div>
      </Show>

      {/* ── Reading Room tab ── */}
      <Show when={activeTab() === "reading"}>
        <div class={tabPaneClass()} onAnimationEnd={onTabSlideEnd}>
          <ReadingRoom query={searchQuery()} jumpBarMount={jumpBarSlot()} />
        </div>
      </Show>

      <Show when={shelfMenu()}>
        <Portal>
          <div class="context-backdrop" onMouseDown={() => setShelfMenu(null)} onContextMenu={(e) => { e.preventDefault(); setShelfMenu(null); }} />
          <div class="context-menu" style={{ left: `${shelfMenu()!.x}px`, top: `${shelfMenu()!.y}px` }}>
            <button
              class="context-menu-item"
              data-testid="playlist-download-all"
              disabled={nothingToDownload(shelfMenu()!.playlist.id)}
              onMouseDown={(e) => e.stopPropagation()}
              onClick={() => {
                const playlist = shelfMenu()!.playlist;
                setShelfMenu(null);
                setDownloadAll(playlist);
              }}
            >
              Download playlist…
              <Show when={nothingToDownload(shelfMenu()!.playlist.id)}>
                <span class="context-menu-hint">{NOTHING_TO_DOWNLOAD}</span>
              </Show>
            </button>
            <Show when={queuedCount(shelfMenu()!.playlist.id) > 0}>
              <button class="context-menu-item" onMouseDown={(e) => e.stopPropagation()} onClick={() => {
                const playlist = shelfMenu()!.playlist;
                setShelfMenu(null);
                cancelQueued(playlist.id);
              }}>
                Cancel queued downloads
              </button>
            </Show>
            <button class="context-menu-item" onMouseDown={(e) => e.stopPropagation()} onClick={() => {
              const playlist = shelfMenu()!.playlist;
              setShelfMenu(null);
              void startExport(playlist);
            }}>
              Export…
            </button>
            <button class="context-menu-item" onMouseDown={(e) => e.stopPropagation()} onClick={() => {
              const playlist = shelfMenu()!.playlist;
              setShelfMenu(null);
              setPlaylistDialog({ mode: "rename", playlist });
            }}>
              Rename
            </button>
            <Show
              when={activeKidsPlaylist() === shelfMenu()!.playlist.id}
              fallback={
                <button class="context-menu-item" data-testid="playlist-use-for-kids" onMouseDown={(e) => e.stopPropagation()} onClick={() => {
                  const playlist = shelfMenu()!.playlist;
                  setShelfMenu(null);
                  props.onUseForKids(playlist.id);
                }}>
                  Use for kids mode…
                </button>
              }
            >
              <div class="context-menu-item is-note" data-testid="playlist-kids-active">Used for kids mode</div>
            </Show>
            <button class="context-menu-item danger" data-testid="playlist-delete" onMouseDown={(e) => e.stopPropagation()} onClick={() => {
              const playlist = shelfMenu()!.playlist;
              setShelfMenu(null);
              setConfirmDelete(playlist);
            }}>
              Delete playlist
            </button>
          </div>
        </Portal>
      </Show>

      <ConfirmDialog
        open={confirmDelete() != null}
        title="Delete playlist"
        message={`Delete "${confirmDelete()?.name}"? The games stay in your library.`}
        confirmLabel="Delete"
        danger
        onConfirm={() => { const p = confirmDelete(); if (p) { handleShelfDelete(p); } }}
        onClose={() => setConfirmDelete(null)}
      />

      <PlaylistNameDialog />
      <Show when={activeTab() !== "reading"}>
        <SelectionBar playlist={selectionPlaylist()} onSelectAll={() => void selectAll()} onChanged={afterSelectionChange} />
      </Show>
      <PlaylistImportDialog preview={importPreview()} onClose={() => setImportPreview(null)} />
      <DownloadAllDialog playlist={downloadAll()} onClose={() => setDownloadAll(null)} />

      {/* Infinite scroll sentinel - always mounted */}
      <div ref={sentinelRef} class="scroll-sentinel">
        <Show when={loading()}>
          <div class="loading">Loading...</div>
        </Show>
        <Show when={activeTab() === "browse" && !hasMore() && games().length > 0}>
          <div class="loading">{games().length} / {totalGames()} games</div>
        </Show>
      </div>

      {/* The jump bar targets grid section separators; the list view has a
          sticky column header instead and no sections to jump to. */}
      <Show when={activeTab() === "browse" && viewMode() === "grid" && jumpBarLabels().length > 1}>
        <Portal mount={jumpBarSlot()}>
          <div class="jump-bar" classList={{ wide: jumpBarIsWide(jumpBarLabels()) }}>
            <For each={jumpBarLabels()}>
              {(label) => (
                <button class="jump-bar-item" title={label} onClick={() => jumpToSection(label)}>
                  {jumpBarDisplayLabel(label)}
                </button>
              )}
            </For>
          </div>
        </Portal>
      </Show>

      <Show when={activeTab() === "library" && libraryShelves().length > 1}>
        <Portal mount={jumpBarSlot()}>
          <div class="jump-bar wide">
            <For each={libraryShelves()}>
              {(shelf) => (
                <button class="jump-bar-item" title={shelf.label} onClick={() => jumpToShelf(shelf.key)}>
                  {jumpBarDisplayLabel(shelf.label)}
                </button>
              )}
            </For>
          </div>
        </Portal>
      </Show>

      {/* Hidden while the detail panel is open: its backdrop sits above the
          button, so a visible-but-dimmed pill would only eat the click that
          closes the panel. */}
      <button
        class={`back-to-top ${showBackToTop() && !detailGame() ? "visible" : ""}`}
        onClick={() => libraryRef?.scrollTo({ top: 0, behavior: "smooth" })}
        aria-hidden={!showBackToTop()}
        tabIndex={showBackToTop() && !detailGame() ? 0 : -1}
      >
        ↑ Top
      </button>

      <GameDetailPanel game={detailGame()} onClose={() => setDetailGame(null)} onDownloadStart={scrollToGame} />
    </div>
    <div class="jump-bar-slot" ref={setJumpBarSlot} />
    </div>
  );
}
