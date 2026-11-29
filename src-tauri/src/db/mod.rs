pub mod queries;
pub mod reading;
pub mod schema;

use rusqlite::Connection;
use std::path::Path;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Database not found at {0}")]
    NotFound(String),
    #[error("Curated playlists cannot be modified")]
    ReadOnlyPlaylist,
}

pub type DbResult<T> = Result<T, DbError>;

/// Version of the bundled catalog. Raise BEFORE `pnpm run gen-db` (the
/// artefact stamps itself); an installed DB behind it is refreshed at
/// startup by `refresh_catalog`, user state preserved. History in git.
pub const CATALOG_VERSION: i64 = 18;

/// Open (or create) the Exodium database at the given path.
pub fn open(path: &Path) -> DbResult<Connection> {
    let conn = Connection::open(path)?;
    // busy_timeout: side connections (import, extraction watcher, uninstall)
    // write concurrently with the main DbState connection; without a timeout
    // rusqlite surfaces SQLITE_BUSY instantly instead of waiting.
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
    Ok(conn)
}

/// Initialize the database schema (idempotent).
pub fn init(conn: &Connection) -> DbResult<()> {
    schema::create_tables(conn)?;
    migrate(conn)?;
    Ok(())
}

/// Column names of a table, in declaration order. Accepts a
/// schema-qualified name ("cat.games") - PRAGMA requires the schema on the
/// pragma itself, not in the argument.
fn table_columns(conn: &Connection, table: &str) -> DbResult<Vec<String>> {
    let pragma = match table.split_once('.') {
        Some((schema, name)) => format!("PRAGMA {}.table_info({})", schema, name),
        None => format!("PRAGMA table_info({})", table),
    };
    let mut stmt = conn.prepare(&pragma)?;
    let cols = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(cols)
}

/// Replace pure-catalog tables from the attached `cat` DB, ids included.
/// Tables are given parent first; deletion walks them backwards so foreign
/// keys hold in both directions. A table the artefact predates is skipped.
fn copy_catalog_tables(tx: &rusqlite::Transaction, tables: &[&str]) -> DbResult<()> {
    let mut plan = Vec::new();
    for table in tables {
        let cat_cols = table_columns(tx, &format!("cat.{table}")).unwrap_or_default();
        if cat_cols.is_empty() {
            log::info!("refresh_catalog: bundled catalog has no {table}, skipped");
            continue;
        }
        let cols: Vec<String> = table_columns(tx, table)?
            .into_iter()
            .filter(|c| cat_cols.contains(c))
            .collect();
        plan.push((*table, cols.join(", ")));
    }
    for (table, _) in plan.iter().rev() {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
    }
    for (table, cols) in &plan {
        tx.execute(
            &format!("INSERT INTO {table} ({cols}) SELECT {cols} FROM cat.{table}"),
            [],
        )?;
    }
    Ok(())
}

/// Refresh catalog columns from a newer bundled DB, user state preserved.
/// Rows match on `application_path` (title+language when empty) and are
/// updated in place, so `games.id` and `game_config` stay valid; new rows
/// are inserted, vanished ones deleted when untouched and otherwise kept without
/// torrent indices. Returns (updated, inserted).
pub fn refresh_catalog(conn: &mut Connection, bundled_db: &Path) -> DbResult<(usize, usize)> {
    conn.execute(
        "ATTACH DATABASE ?1 AS cat",
        [bundled_db.to_string_lossy().as_ref()],
    )?;

    let result = (|| {
        // Catalog columns = intersection of both schemas, minus the id and
        // the per-user columns. Computed dynamically so future ALTER TABLE
        // additions are picked up without touching this function.
        const USER_COLS: [&str; 5] = ["id", "in_library", "installed", "favorited", "last_played"];
        let installed_cols = table_columns(conn, "games")?;
        let cat_cols = table_columns(conn, "cat.games")?;
        let catalog_cols: Vec<&str> = installed_cols
            .iter()
            .filter(|c| cat_cols.contains(c) && !USER_COLS.contains(&c.as_str()))
            .map(|c| c.as_str())
            .collect();

        // Two equality-joined statements, never one OR'd predicate: that
        // defeats the planner (9k x 9k scan, ~70 s at startup).
        let tx = conn.unchecked_transaction()?;

        // Equality joins need an index to be cheap; the games table has none
        // on application_path.
        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_games_application_path ON games(application_path)",
        )?;

        let set_list = catalog_cols
            .iter()
            .map(|c| format!("{c} = c.{c}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut updated = tx.execute(
            &format!(
                "UPDATE games AS g SET {set_list} FROM cat.games AS c \
                 WHERE c.application_path IS NOT NULL AND c.application_path != '' \
                   AND g.application_path = c.application_path"
            ),
            [],
        )?;
        updated += tx.execute(
            &format!(
                "UPDATE games AS g SET {set_list} FROM cat.games AS c \
                 WHERE (c.application_path IS NULL OR c.application_path = '') \
                   AND g.title = c.title AND g.language = c.language"
            ),
            [],
        )?;

        let col_list = catalog_cols.join(", ");
        let sel_list = catalog_cols
            .iter()
            .map(|c| format!("c.{c}"))
            .collect::<Vec<_>>()
            .join(", ");
        // NOT IN (SELECT ...) materializes into an ephemeral index - one
        // build over ~9k rows, then O(1) probes per catalog row.
        let inserted = tx.execute(
            &format!(
                "INSERT INTO games ({col_list}) \
                 SELECT {sel_list} FROM cat.games AS c \
                 WHERE (c.application_path IS NOT NULL AND c.application_path != '' \
                        AND c.application_path NOT IN \
                            (SELECT application_path FROM games \
                             WHERE application_path IS NOT NULL AND application_path != '')) \
                    OR ((c.application_path IS NULL OR c.application_path = '') \
                        AND NOT EXISTS (SELECT 1 FROM games g \
                                        WHERE g.title = c.title AND g.language = c.language))"
            ),
            [],
        )?;

        // Rows the catalog no longer contains point into a torrent layout that
        // has since changed (file indices shift), so they must not be
        // downloaded from. Those the user never touched go; the rest keep
        // playing and drop their indices.
        const STALE: &str = "((g.application_path IS NOT NULL AND g.application_path != '' \
                AND g.application_path NOT IN (SELECT application_path FROM cat.games \
                    WHERE application_path IS NOT NULL AND application_path != '')) \
             OR ((g.application_path IS NULL OR g.application_path = '') \
                AND NOT EXISTS (SELECT 1 FROM cat.games c WHERE c.title = g.title AND c.language = g.language)))";
        let dropped = tx.execute(
            &format!(
                "DELETE FROM games AS g WHERE {STALE} \
                   AND g.in_library = 0 AND g.installed = 0 AND g.favorited = 0 \
                   AND g.last_played IS NULL \
                   AND NOT EXISTS (SELECT 1 FROM playlist_games p \
                       JOIN playlists pl ON pl.id = p.playlist_id AND pl.kind = 'user' \
                       WHERE p.game_id = g.id) \
                   AND NOT EXISTS (SELECT 1 FROM game_config c WHERE c.game_id = g.id)"
            ),
            [],
        )?;
        let detached = tx.execute(
            &format!(
                "UPDATE games AS g SET game_torrent_index = NULL, gamedata_torrent_index = NULL \
                 WHERE {STALE} AND (g.game_torrent_index IS NOT NULL OR g.gamedata_torrent_index IS NOT NULL)"
            ),
            [],
        )?;
        if dropped + detached > 0 {
            log::warn!(
                "refresh_catalog: {dropped} games gone from the catalog removed, {detached} kept with user state (installed copies keep working)"
            );
        }

        // Curated playlists are catalog content: drop and re-insert (UNIQUE
        // is per kind, so user lists never collide). Memberships remap by
        // the same keys as the games sync.
        tx.execute_batch("DELETE FROM playlists WHERE kind = 'curated';")?;
        tx.execute(
            "INSERT INTO playlists (name, kind, slug, description)
             SELECT c.name, 'curated', c.slug, c.description
             FROM cat.playlists AS c
             WHERE c.kind = 'curated'",
            [],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO playlist_games (playlist_id, game_id)
             SELECT p.id, g.id
             FROM cat.playlist_games AS cpg
             JOIN cat.playlists AS cp ON cp.id = cpg.playlist_id AND cp.kind = 'curated'
             JOIN playlists AS p ON p.slug = cp.slug AND p.kind = 'curated'
             JOIN cat.games AS cg ON cg.id = cpg.game_id
             JOIN games AS g ON g.application_path = cg.application_path
             WHERE cg.application_path IS NOT NULL AND cg.application_path != ''",
            [],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO playlist_games (playlist_id, game_id)
             SELECT p.id, g.id
             FROM cat.playlist_games AS cpg
             JOIN cat.playlists AS cp ON cp.id = cpg.playlist_id AND cp.kind = 'curated'
             JOIN playlists AS p ON p.slug = cp.slug AND p.kind = 'curated'
             JOIN cat.games AS cg ON cg.id = cpg.game_id
             JOIN games AS g ON g.title = cg.title AND g.language = cg.language
             WHERE cg.application_path IS NULL OR cg.application_path = ''",
            [],
        )?;

        // The Lesesaal tables hold no user state - that lives in issue_state,
        // keyed by issues.key - so they are replaced whole instead of being
        // matched row by row.
        copy_catalog_tables(&tx, &["publications", "issues", "game_articles"])?;

        // Stamp the BUNDLED DB's version, not the constant: a stale artefact
        // must not mark itself current (see CATALOG_VERSION).
        let bundled_version: String = tx
            .query_row(
                "SELECT value FROM cat.config WHERE key = 'catalog_version'",
                [],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| CATALOG_VERSION.to_string());
        tx.execute(
            "INSERT INTO config (key, value) VALUES ('catalog_version', ?1) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [bundled_version],
        )?;
        tx.commit()?;
        Ok((updated, inserted))
    })();

    let _ = conn.execute("DETACH DATABASE cat", []);
    // Re-link LP keys after the row copy; log-only, since the stamp is
    // committed and migrate() re-runs both anyway.
    if result.is_ok() {
        if let Err(e) = populate_thumbnail_keys(conn) {
            log::warn!("post-refresh thumbnail key populate failed: {e}");
        }
        if let Err(e) = propagate_lp_thumbnail_keys(conn) {
            log::warn!("post-refresh LP thumbnail relink failed: {e}");
        }
    }
    result
}

/// Installed DB's catalog version (0 when the key predates versioning).
pub fn catalog_version(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT value FROM config WHERE key = 'catalog_version'",
        [],
        |r| r.get::<_, String>(0),
    )
    .ok()
    .and_then(|v| v.parse().ok())
    .unwrap_or(0)
}

/// Additive migrations for existing databases.
fn migrate(conn: &Connection) -> DbResult<()> {
    // Never populated since 0.1; dropped 0.14.
    conn.execute_batch("DROP TABLE IF EXISTS downloads; DROP TABLE IF EXISTS images;")?;

    // Add dosbox_variant column if missing (added after initial release).
    let has_dosbox_variant: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('games') WHERE name = 'dosbox_variant'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    if !has_dosbox_variant {
        conn.execute_batch("ALTER TABLE games ADD COLUMN dosbox_variant TEXT")?;
    }

    // Add favorited column if missing (added after initial release).
    let has_favorited: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('games') WHERE name = 'favorited'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    if !has_favorited {
        conn.execute_batch("ALTER TABLE games ADD COLUMN favorited INTEGER NOT NULL DEFAULT 0")?;
    }
    // Ensure index exists (safe for both new and migrated DBs)
    conn.execute_batch("CREATE INDEX IF NOT EXISTS idx_games_favorited ON games(favorited)")?;

    // Content-addressed thumbnail identifier (SHA-256(normalized title)[:16]).
    // Supersedes shortcode-derived filenames; populated by generate_db.rs at
    // build time and copied from EN → LP variants by the backfill in setup.rs.
    let has_thumbnail_key: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('games') WHERE name = 'thumbnail_key'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    if !has_thumbnail_key {
        conn.execute_batch("ALTER TABLE games ADD COLUMN thumbnail_key TEXT")?;
    }

    // LaunchBox ManualPath (e.g. "Manuals\MS-DOS\Capitalism (1995).pdf").
    let has_manual_path: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('games') WHERE name = 'manual_path'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    if !has_manual_path {
        conn.execute_batch("ALTER TABLE games ADD COLUMN manual_path TEXT")?;
    }

    // ISO 8601 timestamp of last launch. Updated by launch_game on each play.
    let has_last_played: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('games') WHERE name = 'last_played'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    if !has_last_played {
        conn.execute_batch("ALTER TABLE games ADD COLUMN last_played TEXT")?;
    }

    // Community vote count behind `rating` - "Top rated" sorts by it inside
    // each star bucket so one-vote 5.0s stop outranking widely-rated games.
    let game_cols = table_columns(conn, "games")?;
    if !game_cols.iter().any(|c| c == "rating_votes") {
        conn.execute_batch("ALTER TABLE games ADD COLUMN rating_votes INTEGER")?;
    }
    // Theme-track hint from LaunchBox (MusicPath / MissingMusic); filled by
    // the bundled catalog, which refresh_catalog copies column-wise.
    if !game_cols.iter().any(|c| c == "music_file") {
        conn.execute_batch("ALTER TABLE games ADD COLUMN music_file TEXT")?;
    }

    // Playlist support (curated eXo playlists + user playlists). The tables
    // existed since 0.1 but were never populated, so plain ALTERs are safe.
    let playlist_cols = table_columns(conn, "playlists")?;
    if !playlist_cols.iter().any(|c| c == "kind") {
        conn.execute_batch(
            "ALTER TABLE playlists ADD COLUMN kind TEXT NOT NULL DEFAULT 'user'",
        )?;
    }
    if !playlist_cols.iter().any(|c| c == "slug") {
        conn.execute_batch("ALTER TABLE playlists ADD COLUMN slug TEXT")?;
    }
    if !playlist_cols.iter().any(|c| c == "description") {
        conn.execute_batch("ALTER TABLE playlists ADD COLUMN description TEXT")?;
    }
    let playlist_game_cols = table_columns(conn, "playlist_games")?;
    if !playlist_game_cols.iter().any(|c| c == "position") {
        conn.execute_batch("ALTER TABLE playlist_games ADD COLUMN position INTEGER")?;
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_playlist_games_game ON playlist_games(game_id)",
    )?;

    // UNIQUE(kind, name), not UNIQUE(name): rebuild a table still carrying
    // the old constraint. Copying keeps ids; foreign_keys off for the DROP.
    let playlists_sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'playlists'",
            [],
            |r| r.get(0),
        )
        .unwrap_or_default();
    if !playlists_sql.contains("UNIQUE (kind") {
        conn.execute_batch(
            "PRAGMA foreign_keys=OFF;
             CREATE TABLE playlists_new (
                 id          INTEGER PRIMARY KEY,
                 name        TEXT NOT NULL,
                 kind        TEXT NOT NULL DEFAULT 'user',
                 slug        TEXT,
                 description TEXT,
                 UNIQUE (kind, name)
             );
             INSERT INTO playlists_new (id, name, kind, slug, description)
                 SELECT id, name, kind, slug, description FROM playlists;
             DROP TABLE playlists;
             ALTER TABLE playlists_new RENAME TO playlists;
             PRAGMA foreign_keys=ON;",
        )?;
    }

    // Lesesaal columns. refresh_catalog copies column-wise, so a catalogue
    // without the column here never gains it.
    let issue_cols = table_columns(conn, "issues")?;
    if !issue_cols.is_empty() {
        for (name, ddl) in [
            ("substitutions", "substitutions TEXT"),
            ("source", "source TEXT NOT NULL DEFAULT 'eXoMedia'"),
            ("inner_zip", "inner_zip TEXT"),
            ("language", "language TEXT NOT NULL DEFAULT 'EN'"),
            ("extras_count", "extras_count INTEGER NOT NULL DEFAULT 0"),
        ] {
            if !issue_cols.iter().any(|c| c == name) {
                conn.execute_batch(&format!("ALTER TABLE issues ADD COLUMN {ddl}"))?;
            }
        }
    }
    let publication_cols = table_columns(conn, "publications")?;
    if !publication_cols.is_empty() {
        for (name, ddl) in [
            ("language", "language TEXT NOT NULL DEFAULT 'EN'"),
            ("platform", "platform TEXT NOT NULL DEFAULT 'MS-DOS'"),
        ] {
            if !publication_cols.iter().any(|c| c == name) {
                conn.execute_batch(&format!("ALTER TABLE publications ADD COLUMN {ddl}"))?;
            }
        }
    }

    // `game_articles` gained `kind` in its primary key. Pure catalog, refilled
    // wholesale by `copy_catalog_tables`, so the old shape is dropped rather
    // than copied - the refresh behind the version bump brings the rows back.
    let articles_sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'game_articles'",
            [],
            |r| r.get(0),
        )
        .unwrap_or_default();
    if !articles_sql.is_empty() && !articles_sql.contains("page, kind") {
        conn.execute_batch("DROP TABLE game_articles")?;
        schema::create_tables(conn)?;
    }

    // Bump whenever title_thumbnail_key() or title_canonical() changes, or
    // existing rows keep old keys and every card 404s.
    const CURRENT_HASH_VERSION: &str = "5";
    let stored_version: Option<String> =
        queries::get_config(conn, "thumbnail_hash_version").ok().flatten();
    if stored_version.as_deref() != Some(CURRENT_HASH_VERSION) {
        log::info!(
            "thumbnail_hash_version changed ({:?} → {}), recomputing all keys",
            stored_version, CURRENT_HASH_VERSION
        );
        conn.execute_batch("UPDATE games SET thumbnail_key = NULL")?;
    }

    populate_thumbnail_keys(conn)?;

    propagate_lp_thumbnail_keys(conn)?;

    if stored_version.as_deref() != Some(CURRENT_HASH_VERSION) {
        queries::set_config(conn, "thumbnail_hash_version", CURRENT_HASH_VERSION)?;
    }

    populate_manual_paths(conn)?;

    // Pack sentinel rows from older imports; refresh_catalog deletes untouched vanished rows itself.
    let purged = conn.execute(
        "DELETE FROM games
         WHERE sort_title LIKE '!%'
           AND (application_path IS NULL
                OR (application_path NOT LIKE '%\\%' AND application_path NOT LIKE '%/%'))",
        [],
    )?;
    if purged > 0 {
        log::info!("Removed {} pack sentinel rows", purged);
    }

    // Spelled-out language names from older imports (import::xml has the
    // same table).
    conn.execute_batch(
        "UPDATE games SET language = CASE language
            WHEN 'ENGLISH' THEN 'EN' WHEN 'GERMAN' THEN 'DE'
            WHEN 'SPANISH' THEN 'ES' WHEN 'POLISH' THEN 'PL'
            WHEN 'FRENCH' THEN 'FR' WHEN 'ITALIAN' THEN 'IT'
            WHEN 'DUTCH' THEN 'NL' WHEN 'FINNISH' THEN 'FI'
            WHEN 'JAPANESE' THEN 'JA' WHEN 'CHINESE' THEN 'ZH'
            ELSE language END
         WHERE language IN ('ENGLISH','GERMAN','SPANISH','POLISH','FRENCH',
                            'ITALIAN','DUTCH','FINNISH','JAPANESE','CHINESE')",
    )?;

    Ok(())
}

/// One-time backfill: read <ManualPath> from bundled XML files and update games
/// rows that still have NULL manual_path.
fn populate_manual_paths(conn: &Connection) -> DbResult<()> {
    // Version guard: bump to force re-population when the backfill logic changes.
    const MANUAL_PATH_VERSION: &str = "3";
    let stored = queries::get_config(conn, "manual_path_version").ok().flatten();
    if stored.as_deref() == Some(MANUAL_PATH_VERSION) {
        return Ok(());
    }
    // Wipe stale values from a previous (buggy) backfill before re-populating.
    conn.execute_batch("UPDATE games SET manual_path = NULL")?;

    // Find the metadata directory (dev or production).
    let metadata_dir = {
        let dev = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .map(|p| p.join("metadata"));
        if let Some(ref d) = dev {
            if d.exists() {
                Some(d.clone())
            } else {
                crate::commands::paths::RESOURCE_DIR
                    .get()
                    .map(|r| r.join("metadata"))
            }
        } else {
            None
        }
    };

    let Some(metadata_dir) = metadata_dir else {
        log::debug!("populate_manual_paths: metadata dir not found, skipping");
        return Ok(());
    };

    // Parse ManualPath from each bundled XML and build a title → path map.
    // Derived from COLLECTION_MAP rather than listed here: a hardcoded copy
    // silently skips any collection added later, and the games just go missing.
    let xml_files: Vec<&str> = crate::COLLECTION_MAP
        .iter()
        .map(|c| c.metadata_file)
        .collect();
    let mut manual_map: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();

    for filename in &xml_files {
        let path = metadata_dir.join(filename);
        if !path.exists() {
            continue;
        }
        if let Ok(file) = std::fs::File::open(&path) {
            let decoder = flate2::read::GzDecoder::new(file);
            let reader = std::io::BufReader::new(decoder);
            // Scan per <Game> block: collect Title + ManualPath, emit pair at </Game>.
            // ManualPath appears BEFORE Title in LaunchBox XML, so we can't pair sequentially.
            let mut block_title: Option<String> = None;
            let mut block_manual: Option<String> = None;
            use std::io::BufRead;
            for line in reader.lines() {
                let Ok(line) = line else { continue };
                let trimmed = line.trim();
                if trimmed == "<Game>" {
                    block_title = None;
                    block_manual = None;
                } else if trimmed == "</Game>" {
                    if let (Some(title), Some(mp)) = (block_title.take(), block_manual.take()) {
                        manual_map.entry(title).or_insert(mp);
                    }
                } else if let Some(t) = extract_xml_value(trimmed, "Title") {
                    block_title = Some(t);
                } else if let Some(mp) = extract_xml_value(trimmed, "ManualPath") {
                    if !mp.is_empty() {
                        block_manual = Some(mp);
                    }
                }
            }
        }
    }

    if manual_map.is_empty() {
        return Ok(());
    }

    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare_cached(
            "UPDATE games SET manual_path = ?1 WHERE title = ?2 AND manual_path IS NULL",
        )?;
        let mut updated = 0usize;
        for (title, mp) in &manual_map {
            updated += stmt.execute(rusqlite::params![mp, title])?;
        }
        log::info!("populate_manual_paths: updated {} rows from {} XML entries", updated, manual_map.len());
    }
    tx.commit()?;
    queries::set_config(conn, "manual_path_version", MANUAL_PATH_VERSION)?;
    Ok(())
}

/// Extract the text content of a simple XML element like `<Title>foo</Title>`.
/// Decodes the standard XML entities (`&amp;`, `&lt;`, `&gt;`, `&apos;`, `&quot;`)
/// so the returned string matches what quick_xml's serde deserializer produces.
fn extract_xml_value(line: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = line.find(&open)? + open.len();
    let end = line.find(&close)?;
    if start <= end {
        let raw = &line[start..end];
        Some(
            raw.replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&apos;", "'")
                .replace("&quot;", "\""),
        )
    } else {
        None
    }
}

/// Lowercase, ASCII alphanumerics only: the thumbnail-key input and the
/// gallery file matcher. Must match gen_thumbnails.py exactly.
pub fn normalize_alnum(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn title_thumbnail_key(title: &str) -> String {
    use sha2::{Digest, Sha256};
    let norm = normalize_alnum(title);
    let hash = format!("{:x}", Sha256::digest(norm.as_bytes()));
    hash[..16].to_string()
}

/// Title fingerprint for LP<->EN matching only: articles and stop words
/// dropped, word- and Roman numerals folded to digits, alphanumerics kept.
/// "The Legend of Kyrandia: Book Two" and "Legend of Kyrandia Book 2" agree.
pub fn title_canonical(title: &str) -> String {
    let t = title.trim().to_lowercase();

    // Word-number and Roman-numeral substitutions. Applied token-by-token so
    // we never replace substrings inside words (e.g. "two" inside "twofold").
    const SUBSTITUTIONS: &[(&str, &str)] = &[
        ("one", "1"), ("two", "2"), ("three", "3"), ("four", "4"), ("five", "5"),
        ("six", "6"), ("seven", "7"), ("eight", "8"), ("nine", "9"), ("ten", "10"),
        ("ii", "2"), ("iii", "3"), ("iv", "4"), ("vi", "6"), ("vii", "7"),
        ("viii", "8"), ("ix", "9"),
    ];

    // Deliberately aggressive: a rare collision is the price for catching
    // LP title drift. Standalone "1"/"i" go (LP packs number the first
    // game), higher numbers stay ("Larry 2" vs "Larry 3").
    const DROP_TOKENS: &[&str] = &[
        "the", "a", "an",
        "in", "of", "and", "to", "for", "on",
        "1", "i",
        "part", "book", "chapter", "volume", "episode",
        "enhanced", "version", "edition", "gold", "deluxe", "special",
        "cd", "cdrom", "vga", "ega", "collectors", "collector",
        "limited", "talkie", "sci", "remake", "classic", "classics",
    ];

    // Cross-spelling token substitutions (bidirectional - whichever variant
    // appears gets folded into the other so both hash the same).
    const SPELLING_FOLDS: &[(&str, &str)] = &[
        ("judgement", "judgment"),
        ("colour", "color"),
        ("armour", "armor"),
        ("honour", "honor"),
        ("centre", "center"),
        ("grey", "gray"),
    ];

    let tokens: Vec<String> = t
        .split_whitespace()
        .filter_map(|tok| {
            let trimmed: String = tok.chars().filter(|c| c.is_alphanumeric()).collect();
            if DROP_TOKENS.contains(&trimmed.as_str()) {
                return None;
            }
            for (from, to) in SPELLING_FOLDS {
                if trimmed == *from {
                    return Some(to.to_string());
                }
            }
            for (from, to) in SUBSTITUTIONS {
                if trimmed == *from {
                    return Some(to.to_string());
                }
            }
            Some(tok.to_string())
        })
        .collect();
    let rejoined = tokens.join(" ");

    rejoined.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Give every LP row its EN game's thumbnail_key: by shortcode first, then
/// by canonical title. Family-scoped (§1), idempotent.
pub fn propagate_lp_thumbnail_keys(conn: &Connection) -> DbResult<()> {
    let same = queries::same_group("en", "games");

    // Pass 1: shared shortcode (SQ5 links titles canonical matching cannot).
    let shortcode_updated: usize = conn.execute(
        &format!(
            "UPDATE games SET thumbnail_key = (
                SELECT en.thumbnail_key FROM games en
                WHERE en.language = 'EN'
                  AND {same}
                  AND en.thumbnail_key IS NOT NULL
                LIMIT 1
            )
            WHERE shortcode IS NOT NULL
              AND language != 'EN'
              AND EXISTS (
                  SELECT 1 FROM games en
                  WHERE en.language = 'EN'
                    AND {same}
                    AND en.thumbnail_key IS NOT NULL
              )"
        ),
        [],
    )?;

    // Pass 2: canonical title, per family, rows pass 1 matched excluded -
    // the shortcode link is the stronger signal.
    let mut en_map: std::collections::HashMap<(String, String), String> =
        std::collections::HashMap::new();
    let fam = queries::family_expr("games");
    {
        let mut stmt = conn.prepare(&format!(
            "SELECT title, thumbnail_key, {fam} FROM games
             WHERE language = 'EN' AND thumbnail_key IS NOT NULL",
        ))?;
        let iter = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        for (title, key, family) in iter.flatten() {
            en_map.entry((family, title_canonical(&title))).or_insert(key);
        }
    }

    // For each LP game without a shortcode match, look up canonical title and
    // overwrite thumbnail_key when an EN match exists and differs.
    let lp_rows: Vec<(i64, String, Option<String>, String)> = {
        let mut stmt = conn.prepare(&format!(
            "SELECT id, title, thumbnail_key, {fam} FROM games
             WHERE language != 'EN'
               AND NOT EXISTS (
                   SELECT 1 FROM games en
                   WHERE en.language = 'EN'
                     AND {same}
                     AND en.thumbnail_key IS NOT NULL
               )",
        ))?;
        let iter = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        iter.flatten().collect()
    };

    let tx = conn.unchecked_transaction()?;
    let mut updated = 0usize;
    {
        let mut upd = tx.prepare_cached("UPDATE games SET thumbnail_key = ?1 WHERE id = ?2")?;
        for (id, title, current, family) in &lp_rows {
            if let Some(en_hash) = en_map.get(&(family.clone(), title_canonical(title))) {
                if current.as_deref() != Some(en_hash) {
                    upd.execute(rusqlite::params![en_hash, id])?;
                    updated += 1;
                }
            }
        }
    }
    tx.commit()?;
    log::info!(
        "propagate_lp_thumbnail_keys: {} via shortcode, {} via canonical title",
        shortcode_updated, updated
    );
    Ok(())
}

pub fn populate_thumbnail_keys(conn: &Connection) -> DbResult<()> {
    let null_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM games WHERE thumbnail_key IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    if null_count == 0 {
        return Ok(());
    }

    let rows: Vec<(i64, String)> = {
        let mut stmt =
            conn.prepare("SELECT id, title FROM games WHERE thumbnail_key IS NULL")?;
        let iter = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        iter.filter_map(|r| r.ok()).collect()
    };

    let tx = conn.unchecked_transaction()?;
    {
        let mut upd =
            tx.prepare_cached("UPDATE games SET thumbnail_key = ?1 WHERE id = ?2")?;
        for (id, title) in &rows {
            upd.execute(rusqlite::params![title_thumbnail_key(title), id])?;
        }
    }
    tx.commit()?;
    log::info!("Populated thumbnail_key for {} games (migration)", rows.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_db(dir: &Path, name: &str) -> (std::path::PathBuf, Connection) {
        let path = dir.join(name);
        let conn = open(&path).unwrap();
        init(&conn).unwrap();
        (path, conn)
    }

    fn insert_game(
        conn: &Connection,
        title: &str,
        app_path: &str,
        torrent_index: i64,
        description: &str,
    ) -> i64 {
        conn.execute(
            "INSERT INTO games (title, language, application_path, game_torrent_index, description) \
             VALUES (?1, 'EN', ?2, ?3, ?4)",
            rusqlite::params![title, app_path, torrent_index, description],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn refresh_catalog_updates_in_place_and_preserves_user_state() {
        let dir = tempfile::tempdir().unwrap();

        // "Installed" DB: two games, user state on A, per-game config on A.
        let (_, mut installed) = mk_db(dir.path(), "installed.db");
        let id_a = insert_game(&installed, "Alpha", "eXo\\eXoDOS\\!dos\\AL\\dosbox.conf", 10, "old");
        let id_b = insert_game(&installed, "Beta", "eXo\\eXoDOS\\!dos\\BE\\dosbox.conf", 20, "old");
        let id_e = insert_game(&installed, "Echo", "eXo\\eXoDOS\\!dos\\EC\\dosbox.conf", 40, "old");
        installed.execute("UPDATE games SET installed = 1, in_library = 1 WHERE id = ?1", [id_b]).unwrap();
        // A curated playlist is rebuilt from the catalogue and is no user state; a user playlist is.
        let id_f = insert_game(&installed, "Foxtrot", "eXo\\eXoDOS\\!dos\\FO\\dosbox.conf", 50, "old");
        installed.execute("INSERT INTO playlists (name, kind, slug) VALUES ('Mine', 'user', NULL), ('Curated', 'curated', 'curated')", []).unwrap();
        installed.execute("INSERT INTO playlist_games (playlist_id, game_id) SELECT p.id, ?1 FROM playlists p WHERE p.name = 'Mine'", [id_f]).unwrap();
        installed.execute("INSERT INTO playlist_games (playlist_id, game_id) SELECT p.id, ?1 FROM playlists p WHERE p.name = 'Curated'", [id_e]).unwrap();
        installed
            .execute(
                "UPDATE games SET installed = 1, in_library = 1, favorited = 1, \
                 last_played = '2026-01-01' WHERE id = ?1",
                [id_a],
            )
            .unwrap();
        installed
            .execute(
                "INSERT INTO game_config (game_id, key, value) VALUES (?1, 'k', 'v')",
                [id_a],
            )
            .unwrap();

        // "Bundled" DB: A with corrected index + new description, D brand new.
        // B is gone from the catalog (must be kept in the installed DB).
        let (bundled_path, bundled) = mk_db(dir.path(), "bundled.db");
        insert_game(&bundled, "Alpha", "eXo\\eXoDOS\\!dos\\AL\\dosbox.conf", 99, "new");
        insert_game(&bundled, "Delta", "eXo\\eXoDOS\\!dos\\DE\\dosbox.conf", 30, "new");
        drop(bundled);

        assert_eq!(catalog_version(&installed), 0);
        let (updated, inserted) = refresh_catalog(&mut installed, &bundled_path).unwrap();
        assert_eq!((updated, inserted), (1, 1));
        assert_eq!(catalog_version(&installed), CATALOG_VERSION);

        // A: catalog columns refreshed, id + user state intact.
        let (id, idx, desc, inst, fav, last): (i64, i64, String, i64, i64, String) = installed
            .query_row(
                "SELECT id, game_torrent_index, description, installed, favorited, last_played \
                 FROM games WHERE title = 'Alpha'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .unwrap();
        assert_eq!(id, id_a);
        assert_eq!(idx, 99);
        assert_eq!(desc, "new");
        assert_eq!((inst, fav), (1, 1));
        assert_eq!(last, "2026-01-01");

        // game_config survived (id stable, no cascade).
        let cfg: String = installed
            .query_row(
                "SELECT value FROM game_config WHERE game_id = ?1 AND key = 'k'",
                [id_a],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(cfg, "v");

        // B (installed) kept though gone from the catalog, without the torrent
        // index that no longer means anything; E (untouched) removed; D
        // inserted with clean state.
        let b_index: Option<i64> = installed
            .query_row("SELECT game_torrent_index FROM games WHERE id = ?1", [id_b], |r| r.get(0))
            .unwrap();
        assert_eq!(b_index, None);
        let e_count: i64 = installed
            .query_row("SELECT COUNT(*) FROM games WHERE id = ?1", [id_e], |r| r.get(0))
            .unwrap();
        assert_eq!(e_count, 0, "a vanished row only a curated playlist held is removed");
        let f_index: Option<i64> = installed
            .query_row("SELECT game_torrent_index FROM games WHERE id = ?1", [id_f], |r| r.get(0))
            .unwrap();
        assert_eq!(f_index, None, "a vanished row in a user playlist is kept, detached");
        let (d_inst, d_lib): (i64, i64) = installed
            .query_row(
                "SELECT installed, in_library FROM games WHERE title = 'Delta'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((d_inst, d_lib), (0, 0));

        // Idempotency: a second refresh updates the same rows again but must
        // not duplicate anything or clobber user state.
        let (updated2, inserted2) = refresh_catalog(&mut installed, &bundled_path).unwrap();
        assert_eq!(inserted2, 0);
        assert_eq!(updated2, 2); // Alpha + Delta both match now
        let total: i64 = installed
            .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 4); // Alpha, Beta and Foxtrot (stale, kept), Delta
        let still_fav: i64 = installed
            .query_row("SELECT favorited FROM games WHERE id = ?1", [id_a], |r| r.get(0))
            .unwrap();
        assert_eq!(still_fav, 1);
    }

    fn insert_issue(conn: &Connection, key: &str, title: &str, publication: &str) {
        conn.execute(
            "INSERT OR IGNORE INTO publications (kind, name) VALUES ('magazine', ?1)",
            [publication],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO issues (key, publication_id, kind, title, zip_file, entry_path) \
             SELECT ?1, id, 'magazine', ?2, 'Content/DOSMagazines.zip', ?3 \
             FROM publications WHERE name = ?4",
            rusqlite::params![key, title, format!("eXo/Magazines/{title}.pdf"), publication],
        )
        .unwrap();
    }

    /// The old key dropped one of two articles that share a page, so the
    /// table is rebuilt on the way in and refilled by the refresh behind the
    /// version bump.
    #[test]
    fn the_article_index_is_rebuilt_when_its_key_predates_kind() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("installed.db");
        let installed = open(&path).unwrap();
        installed
            .execute_batch(
                "CREATE TABLE game_articles (
                     shortcode  TEXT NOT NULL,
                     entry_path TEXT NOT NULL,
                     kind       TEXT NOT NULL,
                     page       INTEGER NOT NULL,
                     PRIMARY KEY (shortcode, entry_path, page)
                 );",
            )
            .unwrap();
        init(&installed).unwrap();
        let sql: String = installed
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'game_articles'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(sql.contains("page, kind"), "{sql}");
        drop(installed);
        let mut installed = open(&path).unwrap();

        let (cat_path, cat) = mk_db(dir.path(), "cat.db");
        insert_issue(&cat, "mag:new", "PC Spiel 1996-11", "PC Spiel");
        for kind in ["Cheats", "Hints"] {
            cat.execute(
                "INSERT INTO game_articles (shortcode, entry_path, kind, page) \
                 VALUES ('Z1996', 'eXo/Magazines/PC Spiel 1996-11.pdf', ?1, 88)",
                [kind],
            )
            .unwrap();
        }
        drop(cat);

        refresh_catalog(&mut installed, &cat_path).unwrap();
        let articles: i64 = installed
            .query_row("SELECT COUNT(*) FROM game_articles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(articles, 2);
    }

    #[test]
    fn refresh_catalog_replaces_reading_room_tables_and_keeps_issue_state() {
        let dir = tempfile::tempdir().unwrap();

        let (_, mut installed) = mk_db(dir.path(), "installed.db");
        insert_issue(&installed, "mag:old", "ACE 01", "ACE");
        installed
            .execute(
                "INSERT INTO issue_state (issue_key, last_page) VALUES ('mag:new', 42)",
                [],
            )
            .unwrap();

        // The catalog drops the old issue and brings a new one under a
        // publication the installed DB has never seen.
        let (cat_path, cat) = mk_db(dir.path(), "cat.db");
        insert_issue(&cat, "mag:new", "CGW 07", "Computer Gaming World");
        cat.execute(
            "INSERT INTO game_articles (shortcode, entry_path, kind, page) \
             VALUES ('zork1', 'eXo/Magazines/CGW 07.pdf', 'Review', 54)",
            [],
        )
        .unwrap();
        cat.execute(
            "INSERT INTO config (key, value) VALUES ('catalog_version', '99')",
            [],
        )
        .unwrap();
        drop(cat);

        refresh_catalog(&mut installed, &cat_path).unwrap();

        let keys: Vec<String> = installed
            .prepare("SELECT key FROM issues")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(keys, vec!["mag:new".to_string()]);
        let publications: i64 = installed
            .query_row("SELECT COUNT(*) FROM publications", [], |r| r.get(0))
            .unwrap();
        assert_eq!(publications, 1);
        let articles: i64 = installed
            .query_row("SELECT COUNT(*) FROM game_articles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(articles, 1);
        // Reading state is keyed by issues.key, so it outlives the replace.
        let page: i64 = installed
            .query_row(
                "SELECT last_page FROM issue_state WHERE issue_key = 'mag:new'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(page, 42);
    }

    /// `copy_catalog_tables` copies the INTERSECTION of both schemas, so a
    /// column the installed DB never gained is silently dropped on refresh -
    /// the ALTERs in `migrate` are the only road a new Lesesaal column takes
    /// into an existing install.
    #[test]
    fn migrate_adds_the_source_columns_so_a_refresh_can_fill_them() {
        let dir = tempfile::tempdir().unwrap();

        // An installed DB as it looked before the columns existed.
        let installed_path = dir.path().join("installed.db");
        let installed = open(&installed_path).unwrap();
        installed
            .execute_batch(
                "CREATE TABLE publications (
                     id INTEGER PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL,
                     issue_count INTEGER NOT NULL DEFAULT 0, first_year INTEGER,
                     last_year INTEGER, cover_key TEXT, UNIQUE (kind, name));
                 CREATE TABLE issues (
                     id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE,
                     publication_id INTEGER NOT NULL REFERENCES publications(id) ON DELETE CASCADE,
                     kind TEXT NOT NULL, title TEXT NOT NULL, sort_title TEXT, year INTEGER,
                     release_date TEXT, publisher TEXT, developer TEXT, notes TEXT,
                     zip_file TEXT NOT NULL, entry_path TEXT, entry_kind TEXT,
                     size_bytes INTEGER NOT NULL DEFAULT 0, cover_key TEXT,
                     runnable INTEGER NOT NULL DEFAULT 0, launch_dir TEXT, issue_dir TEXT,
                     launch_bat TEXT, command_line TEXT);",
            )
            .unwrap();
        drop(installed);

        let mut installed = open(&installed_path).unwrap();
        init(&installed).unwrap();
        let cols = table_columns(&installed, "issues").unwrap();
        for col in ["substitutions", "source", "inner_zip", "language", "extras_count"] {
            assert!(cols.contains(&col.to_string()), "issues.{col} missing after migrate");
        }

        let (cat_path, cat) = mk_db(dir.path(), "cat.db");
        cat.execute_batch(
            "INSERT INTO publications (id, kind, name, language)
                 VALUES (1, 'magazine', 'ASM (DE)', 'DE');
             INSERT INTO issues (key, publication_id, kind, title, zip_file, entry_path,
                     source, inner_zip, language, extras_count)
                 VALUES ('mag:asm', 1, 'magazine', 'ASM 1986-03',
                     'Content/eXoDOS_GLP_Addonpack_MagazinesGLP.zip',
                     'eXo/Magazines/!german/ASM/ASM 1986-03.pdf',
                     'eXoDOS_GLP', 'Content/eXoDOS_GLP_Addonpack_MagazinesGLP_1.0.zip', 'DE', 2);",
        )
        .unwrap();
        drop(cat);

        refresh_catalog(&mut installed, &cat_path).unwrap();

        let (source, inner, language, extras): (String, String, String, i64) = installed
            .query_row(
                "SELECT source, inner_zip, language, extras_count FROM issues WHERE key = 'mag:asm'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(source, "eXoDOS_GLP");
        assert_eq!(inner, "Content/eXoDOS_GLP_Addonpack_MagazinesGLP_1.0.zip");
        assert_eq!(language, "DE");
        assert_eq!(extras, 2);
        let (publication_language, platform): (String, String) = installed
            .query_row("SELECT language, platform FROM publications WHERE name = 'ASM (DE)'", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(publication_language, "DE");
        assert_eq!(platform, "MS-DOS", "the column the IIGS magazines need arrives with its default");
    }

    #[test]
    fn refresh_catalog_syncs_curated_playlists_preserves_user_playlists() {
        let dir = tempfile::tempdir().unwrap();

        // Installed DB: game Alpha, a user playlist holding it, plus two
        // curated playlists from a previous catalog - one that still exists
        // (stale membership) and one that vanished.
        let (_, mut installed) = mk_db(dir.path(), "installed.db");
        let id_a = insert_game(&installed, "Alpha", "eXo\\eXoDOS\\!dos\\AL\\dosbox.conf", 10, "old");
        // 'Games with MT-32' as a USER playlist: with per-kind uniqueness the
        // incoming curated list of the same name must coexist, not collide.
        installed
            .execute_batch(
                "INSERT INTO playlists (name, kind) VALUES ('Mine', 'user');
                 INSERT INTO playlists (name, kind) VALUES ('Games with MT-32', 'user');
                 INSERT INTO playlists (name, kind, slug, description)
                     VALUES ('MT-32 (old name)', 'curated', 'mt-32', 'old desc');
                 INSERT INTO playlists (name, kind, slug)
                     VALUES ('Vanished', 'curated', 'vanished');",
            )
            .unwrap();
        let user_pid: i64 = installed
            .query_row("SELECT id FROM playlists WHERE name = 'Mine'", [], |r| r.get(0))
            .unwrap();
        installed
            .execute(
                "INSERT INTO playlist_games (playlist_id, game_id)
                 SELECT id, ?1 FROM playlists",
                [id_a],
            )
            .unwrap();

        // Bundled DB: Alpha + Delta; curated mt-32 now contains only Delta
        // and carries a fresh name + description.
        let (bundled_path, bundled) = mk_db(dir.path(), "bundled.db");
        insert_game(&bundled, "Alpha", "eXo\\eXoDOS\\!dos\\AL\\dosbox.conf", 99, "new");
        let cat_delta = insert_game(&bundled, "Delta", "eXo\\eXoDOS\\!dos\\DE\\dosbox.conf", 30, "new");
        bundled
            .execute_batch(
                "INSERT INTO playlists (name, kind, slug, description)
                     VALUES ('Games with MT-32', 'curated', 'mt-32', 'new desc');",
            )
            .unwrap();
        bundled
            .execute(
                "INSERT INTO playlist_games (playlist_id, game_id)
                 SELECT id, ?1 FROM playlists",
                [cat_delta],
            )
            .unwrap();
        drop(bundled);

        refresh_catalog(&mut installed, &bundled_path).unwrap();

        // User playlist untouched.
        let user_games: Vec<i64> = installed
            .prepare("SELECT game_id FROM playlist_games WHERE playlist_id = ?1")
            .unwrap()
            .query_map([user_pid], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(user_games, vec![id_a]);

        // Vanished curated playlist removed entirely.
        let vanished: i64 = installed
            .query_row("SELECT COUNT(*) FROM playlists WHERE slug = 'vanished'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(vanished, 0);

        // mt-32: renamed, description updated, membership rebuilt and
        // remapped to the INSTALLED DB's Delta id via application_path -
        // even though a USER playlist owns the same display name.
        let (name, desc, pid): (String, String, i64) = installed
            .query_row(
                "SELECT name, description, id FROM playlists WHERE slug = 'mt-32'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(name, "Games with MT-32");
        assert_eq!(desc, "new desc");
        let same_name: i64 = installed
            .query_row(
                "SELECT COUNT(*) FROM playlists WHERE name = 'Games with MT-32'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(same_name, 2); // user + curated coexist
        let installed_delta: i64 = installed
            .query_row("SELECT id FROM games WHERE title = 'Delta'", [], |r| r.get(0))
            .unwrap();
        let members: Vec<i64> = installed
            .prepare("SELECT game_id FROM playlist_games WHERE playlist_id = ?1")
            .unwrap()
            .query_map([pid], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(members, vec![installed_delta]);
    }

    #[test]
    fn refresh_catalog_relinks_lp_thumbnail_keys() {
        let dir = tempfile::tempdir().unwrap();
        let (_, mut installed) = mk_db(dir.path(), "installed.db");
        installed
            .execute_batch(
                "INSERT INTO games (title, language, shortcode, torrent_source, thumbnail_key) VALUES
                   ('The Beast Within: A Gabriel Knight Mystery', 'EN', 'GK2', 'eXoDOS', 'en_dos_key'),
                   ('Gabriel Knight 2 - The Beast Within', 'DE', 'GK2', 'eXoDOS_GLP', 'en_dos_key');",
            )
            .unwrap();

        // The bundled DB carries a cross-family key for the DE row - the row
        // copy writes it into the installed DB, and the refresh has to repair
        // that itself or every catalog update breaks the LP covers again.
        let (bundled_path, bundled) = mk_db(dir.path(), "bundled.db");
        bundled
            .execute_batch(
                "INSERT INTO games (title, language, shortcode, torrent_source, thumbnail_key) VALUES
                   ('The Beast Within: A Gabriel Knight Mystery', 'EN', 'GK2', 'eXoDOS', 'en_dos_key'),
                   ('Gabriel Knight 2 - The Beast Within', 'DE', 'GK2', 'eXoDOS_GLP', 'win9x_key');",
            )
            .unwrap();
        drop(bundled);

        refresh_catalog(&mut installed, &bundled_path).unwrap();
        let de_key: String = installed
            .query_row(
                "SELECT thumbnail_key FROM games WHERE language = 'DE'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(de_key, "en_dos_key");
    }

    #[test]
    fn lp_thumbnail_key_propagation_is_family_scoped() {
        let dir = tempfile::tempdir().unwrap();
        let (_, conn) = mk_db(dir.path(), "fam.db");
        // Gabriel Knight 2: the DE title canonicalizes to the Win9x EN row,
        // the shortcode links it to the DOS one. The shortcode must win.
        conn.execute_batch(
            "INSERT INTO games (title, language, shortcode, torrent_source, thumbnail_key) VALUES
               ('The Beast Within: A Gabriel Knight Mystery', 'EN', 'GK2', 'eXoDOS', 'en_dos_key'),
               ('Gabriel Knight 2: The Beast Within', 'EN', 'Gabriel Knight 2 - The Beast Within (1995)', 'eXoWin9x', 'win9x_key'),
               ('Gabriel Knight 2 - The Beast Within', 'DE', 'GK2', 'eXoDOS_GLP', 'own_de_key');",
        )
        .unwrap();

        let de_key = || -> String {
            conn.query_row(
                "SELECT thumbnail_key FROM games WHERE language = 'DE'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };

        propagate_lp_thumbnail_keys(&conn).unwrap();
        assert_eq!(de_key(), "en_dos_key");
        // Idempotent: the second run (every startup runs one) must not drift.
        propagate_lp_thumbnail_keys(&conn).unwrap();
        assert_eq!(de_key(), "en_dos_key");
    }
}
