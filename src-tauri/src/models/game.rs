use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Game {
    pub id: Option<i64>,
    pub title: String,
    pub sort_title: Option<String>,
    pub platform: String,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_date: Option<String>,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub series: Option<String>,
    pub play_mode: Option<String>,
    pub rating: Option<f64>,
    pub rating_votes: Option<i64>,
    /// MobyGames' Moby Score (0-10) and game id, from `metadata/mobygames.csv` (§27).
    pub moby_score: Option<f64>,
    pub moby_id: Option<i64>,
    pub description: Option<String>,
    pub notes: Option<String>,
    pub source: Option<String>,
    pub application_path: Option<String>,
    pub dosbox_conf: Option<String>,
    pub status: Option<String>,
    pub region: Option<String>,
    pub max_players: Option<i32>,
    pub language: String,
    pub shortcode: Option<String>,
    pub available_languages: Option<String>,
    /// Unit-separated titles of the other variants, for client-side search.
    pub variant_titles: Option<String>,
    pub torrent_source: Option<String>,
    pub in_library: bool,
    pub installed: bool,
    pub favorited: bool,
    pub game_torrent_index: Option<i64>,
    pub gamedata_torrent_index: Option<i64>,
    pub download_size: Option<i64>,
    pub has_thumbnail: bool,
    pub dosbox_variant: Option<String>,
    /// SHA-256(normalized title)[:16] hex. Filename for the bundled or
    /// content-pack thumbnail. Null when no title is available or the game
    /// predates the content-addressed thumbnail scheme.
    pub thumbnail_key: Option<String>,
    /// LaunchBox ManualPath (e.g. "Manuals\MS-DOS\Capitalism (1995).pdf").
    /// Relative to the torrent root. Null when no manual exists.
    pub manual_path: Option<String>,
    /// ISO 8601 timestamp (UTC) of the last time the game was launched.
    /// Used for ordering only - convert to local time if displaying to user.
    pub last_played: Option<String>,
    /// Theme-track file name hint from LaunchBox; only its extension is used
    /// (is it worth probing?), the archive decides (§14).
    pub music_file: Option<String>,
    /// This localized variant is a patch over the English game, which is
    /// installed with it. Set by `get_game_variants`, never stored.
    #[serde(default)]
    pub requires_base: bool,
    /// This English row was installed alongside these translations, which
    /// need it. Set by `get_game_variants`, never stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_with: Option<String>,
}
