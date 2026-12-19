fn show_my_world_join_reload(
    batch: &mut HudBatch,
    game: &crate::game::Game<'_>,
    progress: f32,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    use std::ops::ControlFlow::*;
    if *canceled || !game.on("show_my_world") || !mod_show_my_world::joining() {
        return Continue(());
    }
    let atlas = &game.gui.atlas;
    let start = batch.vertices.len();
    mod_show_my_world::panorama!(atlas, &mut *batch, mod_show_my_world::Mode::Loading, horizon_client::font::Patch);
    if batch.vertices.len() > start {
        horizon_client::level_loading::draw_progress(batch, atlas, "", progress);
        *canceled = true;
        return Break(());
    }
    Continue(())
}
