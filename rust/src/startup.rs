fn show_my_world_startup(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    line: &str,
    progress: f32,
    phase: LoadingOverlayPhase,
) -> std::ops::ControlFlow<()> {
    use std::ops::ControlFlow::*;
    if !matches!(phase, LoadingOverlayPhase::Startup) {
        return Continue(());
    }
    let start = batch.vertices.len();
    mod_show_my_world::panorama!(
        atlas,
        &mut *batch,
        mod_show_my_world::Mode::Loading,
        horizon_client::font::Patch
    );
    if batch.vertices.len() == start {
        return Continue(());
    }
    horizon_client::level_loading::draw_progress(batch, atlas, line, progress);
    Break(())
}
