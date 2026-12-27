fn show_my_world_join_reload(
    game: &crate::game::Game<'_>,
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
    // The connection screen owns its status. A second progress-only batch
    // is appended above every screen, even after the HUD becomes playable.
    *canceled = true;
    Break(())
}
