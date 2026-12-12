fn show_my_world_loading(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    reason: horizon_client::level_loading::Reason,
) {
    if game.on("show_my_world") && matches!(reason, horizon_client::level_loading::Reason::Other) {
        mod_show_my_world::panorama!(
            &game.gui.atlas,
            batch,
            mod_show_my_world::Mode::Loading,
            horizon_client::font::Patch
        );
    }
}
