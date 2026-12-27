fn show_my_world_views(views: &mut WorldViews<'_>) {
    use mod_show_my_world as smw;
    let mut guard = smw::job();
    let Some(job) = guard.as_ref() else { return };
    if job.last_face.elapsed().as_secs() >= 4 {
        *guard = None;
        return;
    }
    let i = job.next;
    let face = horizon_client_render::gfx::cube_capture::FACES[i];
    let _ = views.push(WorldView::new(
        smw::FIRST + i as u64,
        job.eye.into(),
        face.yaw,
        face.pitch,
        90.,
        [smw::SIDE; 2],
    ));
}
