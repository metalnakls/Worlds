// The cold-start handoff builds its own progress HUD before the world exists.
fn show_my_world_pending(game: &mut Game<'_>) -> std::ops::ControlFlow<Result<bool>> {
    use std::ops::ControlFlow::*;
    mod_show_my_world::set_home_fov(game.settings.fov as f32);
    if game.pending_entry.is_none()
        || game.integrated_starting.is_some()
        || !game.on("show_my_world")
    {
        return Continue(());
    }
    let (Some(renderer), Some(loader)) = (&mut game.renderer, &game.rest_loader) else {
        return Continue(());
    };
    let mut hud = horizon_client::hud::HudBatch::new(
        [renderer.config.width, renderer.config.height],
        game.settings.gui_scale_inputs(),
    );
    let atlas = &game.gui.atlas;
    mod_show_my_world::panorama!(
        atlas,
        &mut hud,
        mod_show_my_world::Mode::Loading,
        horizon_client::font::Patch
    );
    if hud.vertices.is_empty() {
        return Continue(());
    }
    horizon_client::widgets::begin_screen(|| {
        screen_info::level_loading(Some(loader.progress.fraction()), &screen_info::tr)
    });
    horizon_client::level_loading::draw_progress(
        &mut hud,
        atlas,
        loader.progress.line(),
        loader.progress.fraction(),
    );
    Break(renderer.render(&loading_frame(&hud)))
}
