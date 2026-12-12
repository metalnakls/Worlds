fn show_my_world_loading(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    in_world: bool,
) -> std::ops::ControlFlow<()> {
    use std::ops::ControlFlow::*;
    if in_world || [x, y, w, h] != [0., 0., batch.width, batch.height] {
        return Continue(());
    }
    let start = batch.vertices.len();
    mod_show_my_world::panorama!(
        atlas,
        &mut *batch,
        mod_show_my_world::Mode::Loading,
        crate::font::Patch
    );
    if batch.vertices.len() > start {
        Break(())
    } else {
        Continue(())
    }
}
