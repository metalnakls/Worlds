fn show_my_world_join_reload(
    batch: &mut HudBatch,
    game: &crate::game::Game<'_>,
    progress: f32,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    use std::ops::ControlFlow::*;
    if *canceled || !game.on("show_my_world") {
        return Continue(());
    }
    let from_server = game.pack_reload.as_ref().is_some_and(|reload|
        reload.kind() == crate::game::packs::ReloadKind::Server);
    if !from_server && !game.remote_screen_up() && !mod_show_my_world::joining() {
        return Continue(());
    }
    // Cancel only the branded overlay. The normal connection HUD owns the
    // panorama, status and Cancel button, even on a first visit with no cache.
    horizon_client::level_loading::draw_progress(batch, &game.gui.atlas, "", progress);
    *canceled = true;
    Break(())
}
