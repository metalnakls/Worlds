// Home can prewarm a preview, but reconnect, quick play and transfers
// all converge here before the server can offer resources.
fn show_my_world_server_preview(game: &crate::game::Game<'_>, address: Option<&str>) {
    if game.on("show_my_world") && let Some(address) = address {
        mod_show_my_world::join(mod_show_my_world::key(true, address));
    }
}
