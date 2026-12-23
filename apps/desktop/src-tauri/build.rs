/// Every command the UI may call. A window can only use the ones its
/// capability file lists.
const COMMANDS: &[&str] = &[
    "analyze_text",
    "overlay_state",
    "hide_overlay",
    "open_trade",
    "recent_items",
    "saved_items",
    "save_item",
    "delete_saved_item",
    "character_view",
    "build_types",
    "save_profile",
    "set_active_profile",
    "delete_profile",
    "show_in_game_character",
    "game_view",
    "start_game",
    "cancel_start",
    "show_start",
    "open_sign_in",
    "forget_sign_in",
    "account_view",
    "read_account",
    "show_account",
    "cancel_account",
    "equip",
    "unequip",
    "build_view",
    "build_check",
    "roadmap",
    "confirm_roadmap",
    "campaign_view",
    "save_progress",
    "import_build",
    "save_wants",
    "remove_build",
    "prices",
    "add_price",
    "delete_price",
    "settings_view",
    "save_settings",
    "delete_records",
    "update_view",
    "check_update",
    "install_update",
    "set_auto_update",
    "set_update_notice",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build script");
}
