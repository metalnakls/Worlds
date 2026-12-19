fn show_my_world_join_reload(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    progress: f32,
    canceled: &mut bool,
    enabled: bool,
) -> std::ops::ControlFlow<()> {
    use std::ops::ControlFlow::*;
    if *canceled || !enabled || !mod_show_my_world::joining() {
        return Continue(());
    }
    let start = batch.vertices.len();
    mod_show_my_world::panorama!(atlas, &mut *batch, mod_show_my_world::Mode::Loading, horizon_client::font::Patch);
    if batch.vertices.len() > start {
        horizon_client::level_loading::draw_progress(batch, atlas, "", progress);
        *canceled = true;
        return Break(());
    }
    Continue(())
}
