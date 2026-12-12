fn show_my_world_saving(
    game: &crate::game::Game<'_>,
    operation: mod_api::ClosingSaveOperation,
    batch: &mut horizon_client::hud::HudBatch,
) {
    if matches!(operation, mod_api::ClosingSaveOperation::LeaveWorld) && game.on("show_my_world") {
        mod_show_my_world::panorama!(
            &game.gui.atlas,
            batch,
            mod_show_my_world::Mode::Saving,
            horizon_client::font::Patch
        );
    }
}
