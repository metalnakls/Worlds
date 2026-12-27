fn show_my_world_reload(g: &Game<'_>, batch: &mut horizon_client::hud::HudBatch) {
    use mod_show_my_world as smw;
    // The final HUD hook also runs with F1 and after all in-game overlays.
    if smw::joining() {
        crate::game::show_my_world::entry(g, batch);
        return;
    }
    if g.pack_reload.is_some() && !g.remote_screen_up() && g.on("show_my_world") {
        let start = batch.vertices.len();
        smw::panorama!(&g.gui.atlas, &mut *batch, smw::Mode::Loading, horizon_client::font::Patch);
        if batch.vertices.len() == start {
            batch.fill(&g.gui.atlas, 0., 0., batch.width, batch.height, 0xff181b22);
        }
    }
}
