// Both the opaque fast path and the transition frames draw here. Keep
// the engine's normal input lock during a reload outside the join HUD.
fn show_my_world_reload_panorama(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    progress: f32,
) -> std::ops::ControlFlow<()> {
    let start = batch.vertices.len();
    mod_show_my_world::panorama!(
        atlas,
        &mut *batch,
        mod_show_my_world::Mode::Loading,
        crate::font::Patch
    );
    if batch.vertices.len() == start {
        batch.fill(atlas, 0., 0., batch.width, batch.height, 0xff181b22);
    }
    crate::level_loading::draw_progress(batch, atlas, "", progress);
    std::ops::ControlFlow::Break(())
}
