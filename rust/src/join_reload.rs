fn show_my_world_join_reload(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    progress: f32,
) -> std::ops::ControlFlow<()> {
    use std::ops::ControlFlow::*;
    if !mod_show_my_world::joining() {
        return Continue(());
    }
    let start = batch.vertices.len();
    mod_show_my_world::panorama!(atlas, &mut *batch, mod_show_my_world::Mode::Loading, crate::font::Patch);
    if batch.vertices.len() == start {
        return Continue(());
    }
    draw_progress(batch, atlas, "", progress);
    Break(())
}
