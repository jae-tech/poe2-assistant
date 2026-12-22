/// Every command the UI may call. A window can only use the ones its
/// capability file lists.
const COMMANDS: &[&str] = &[
    "analyze_text",
    "overlay_state",
    "hide_overlay",
    "recent_items",
    "saved_items",
    "save_item",
    "delete_saved_item",
    "character_view",
    "build_types",
    "save_profile",
    "set_active_profile",
    "delete_profile",
    "equip",
    "unequip",
    "build_view",
    "build_check",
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
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("tauri build script");
}
