fn show_my_world_backdrop(
    atlas: &HudAtlas,
    batch: &mut HudBatch,
    mods: &horizon_client::mod_list::ModList,
) {
    use mod_show_my_world as smw;
    if mods.is_native_disabled("show_my_world") {
        return;
    }
    smw::panorama!(atlas, batch, if smw::joining() { smw::Mode::Loading } else { smw::Mode::Home }, horizon_client::font::Patch);
}
