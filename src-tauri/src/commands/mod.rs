pub mod media;
pub mod reading;
pub(crate) mod collections;
pub(crate) mod paths;
pub(crate) mod assets;
pub(crate) mod layout;
pub(crate) mod library;
pub(crate) mod install;
pub(crate) mod user_data;
pub(crate) mod archives;
pub(crate) mod storage;
pub(crate) mod lp_overlay;
pub(crate) mod content_packs;
mod games;
#[cfg(test)]
mod path_sweep;
mod playlists;
pub(crate) mod kids;
pub(crate) mod playlist_io;
pub(crate) mod setup;
pub(crate) mod shell_open;
pub(crate) mod updates;
pub(crate) mod scummvm;
pub(crate) mod appleiigs;
pub(crate) mod win9x;
pub(crate) mod midi;

pub use midi::list_midi_outputs;

pub use content_packs::{
    cancel_content_pack_install, get_content_pack_progress, install_content_pack,
    list_content_packs, uninstall_content_pack, ContentPackState,
};
pub use games::{
    game_printing_unavailable, game_engine_info, get_config, get_game,
    get_game_settings, get_game_variants, get_games, get_genres, get_recently_played,
    get_section_keys, get_installed_games, get_library_fingerprint, get_game_refs, set_favorites, launch_game, stop_game, open_document, set_config,
    set_game_settings,
    get_transfer_stats, set_rate_limits, set_seeding_enabled, toggle_favorite,
    update_check_supported, DbState,
};
pub use playlists::{
    create_playlist, create_playlist_from, delete_playlist, export_playlist, get_game_playlists,
    get_playlists, import_playlist_preview, playlist_download_plan, playlist_missing_count, rename_playlist,
    set_playlist_membership, set_playlist_membership_many,
};
pub use setup::{
    factory_reset,
    get_available_collections, get_default_data_dir, get_log_dir,
    data_dir_is_empty, get_setup_status, get_torrent_info,
    init_download_manager, open_log_folder,
    setup_from_local, setup_import, setup_start,
    validate_exodos_dir, TorrentState,
};
pub use kids::{
    kids_change_pin, kids_disable, kids_enable, kids_games, kids_lock, kids_status, kids_unlock, kids_update,
};
pub use install::{cancel_download, download_game, get_download_progress, pause_download};
pub use library::{game_name_from_app_path, reset_game_data, scan_installed_games, torrent_search_names, uninstall_game};
pub use assets::{get_game_metadata, get_poster_dir, get_preview_dir};
pub use paths::{bundled_metadata_dir, init_log_dir, init_resource_dir};
pub use collections::{collection_base_id, CollectionDef, COLLECTION_MAP};
// Hot paths the nfs_probe example times against a slow filesystem.
#[doc(hidden)]
pub use library::scan_installed_games_with_db;
#[doc(hidden)]
pub use paths::{load_root_folder, set_root_folder};
#[doc(hidden)]
pub use setup::extract_bundled_configs;
