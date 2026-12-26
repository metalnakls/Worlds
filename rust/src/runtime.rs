use super::{Game, Screen};
use horizon_client::hud::HudBatch;
use mod_show_my_world as smw;
use std::cell::Cell;
thread_local! {
 static PAUSED:Cell<bool>=const{Cell::new(false)};
}
pub(super) fn frame(g: &mut Game<'_>, _: std::time::Duration) {
    if g.remote_screen_up() || g.pack_reload.is_some() { return; }
    let paused = g.screen == Screen::Paused
        && g.title.is_none()
        && g.player.is_some()
        && g.on("show_my_world");
    let was = PAUSED.replace(paused);
    if (!paused || was) && !(g.playing() && g.remote.is_some() && g.integrated.is_none()) {return;}
    if !g.on("show_my_world") || g.panorama.is_some() || g.title.is_some() {return;}
    let Some(id) = world_id(g) else { return };
    // A quick disconnect can close the world before all six paused frames.
    // Seed a missing server preview after terrain has settled, once per join.
    if !paused {
        if !smw::capture_enabled() || !smw::seed_due(id) { return; }
    }
    // Warm the outgoing texture during pause, before teardown clears the player.
    smw::select(Some(id));
    if !smw::capture_enabled() { return; }
    let Some(eye) = g.eye_position() else { return };
    let yaw = g.yaw;
    smw::begin(eye, move |faces| {
        let pixels = horizon_client_render::gfx::cube_capture::equirect(
            &faces,
            smw::SIDE,
            yaw,
            smw::WIDTH,
            smw::HEIGHT,
        );
        if let Err(e) = smw::store(id, pixels, yaw) {
            log::warn!("Show My World: {e}");
        }
    });
}
pub(super) fn entry(g: &Game<'_>, batch: &mut HudBatch) {
    if g.pack_reload.is_some() && !g.remote_screen_up() && !smw::joining() && g.on("show_my_world") {
        let start = batch.vertices.len();
        smw::panorama!(&g.gui.atlas, &mut *batch, smw::Mode::Loading, horizon_client::font::Patch);
        if batch.vertices.len() == start {
            batch.fill(&g.gui.atlas, 0., 0., batch.width, batch.height, 0xff181b22);
        }
        return;
    }
    if smw::joining()
        && !g.remote_screen_up() && g.pack_reload.is_none()
        && g.playing()
        && g.on("show_my_world")
        && let Some((_, yaw, pitch, fov)) = g.locator_camera
    {
        smw::live_camera(yaw, pitch, fov);
        smw::panorama!(
            &g.gui.atlas,
            batch,
            smw::Mode::Enter,
            horizon_client::font::Patch
        );
    }
}

fn world_id(g: &Game<'_>) -> Option<u64> {
    // The single-player client also has a remote connection. Only its
    // integrated server owns the actual folder used by the title card.
    let id = if let Some(server) = &g.integrated {
        smw::key(false, &server.save_folder)
    } else if let Some(remote) = &g.remote {
        smw::key(true, g.last_server.address().unwrap_or(&remote.session.address))
    } else if let Some(folder) = g.world_root.file_name() {
        smw::key(false, &folder.to_string_lossy())
    } else {
        return None;
    };
    Some(id)
}

pub(super) fn leave(g: &Game<'_>) {
    smw::reset_seed();
    if !g.on("show_my_world") || g.title.is_some() || g.replay.playing() {
        return;
    }
    let Some(id) = world_id(g) else { return };
    let camera = g
        .locator_camera
        .map(|(_, y, p, f)| [y, p, f])
        .unwrap_or([g.yaw, g.pitch, 70.]);
    smw::leave(id, camera);
}
