mod first_visit;
pub mod transition;
pub mod tiles;
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, mpsc},
    time::Instant,
};
use transition::{Camera, Transition};
#[derive(Default)]
struct ShowMyWorld;
#[mod_api::horizon_mod]
impl mod_api::Hooks for ShowMyWorld {
    fn loading_overlay_style(&self, event: &mut mod_api::LoadingOverlayStyleEvent<'_>) {
        event.style.logo = mod_api::LoadingOverlayLogo::Hidden;
        if matches!(event.phase, mod_api::LoadingOverlayPhase::Reload) {
            // Keep the engine's progress bar and input lock. A transparent
            // background also routes opaque frames through the normal HUD.
            event.style.background = 0;
        }
    }

    fn client_tick_post(&self, host: &mut dyn mod_api::ClientHost, _: &mut mod_api::ClientTickPostEvent) {
        if !LOADED.load(std::sync::atomic::Ordering::Relaxed) {
            read_settings(host);
        }
    }

    fn setting_changed(&self, host: &mut dyn mod_api::ClientHost, _: &mut mod_api::SettingChangedEvent<'_>) {
        read_settings(host);
    }

    fn register(&self, r: &mut dyn mod_api::Registrar, _: &mod_api::RegistrationContext) {
        r.register_setting(mod_api::SettingSpec::toggle("capture", "show_my_world.setting.capture", true)).expect("capture");
        r.register_setting(mod_api::SettingSpec::toggle("fade", "show_my_world.setting.fade", true)).expect("fade");
    }

    fn client_resources_reloaded(
        &self,
        _: &mut dyn mod_api::ClientHost,
        _: &mut mod_api::ClientResourcesReloadedEvent,
    ) {
        invalidate_upload();
    }

    // Register the reload listener so the native hook sees pack reloads.
    fn reload_overlay(&self, _: &dyn mod_api::ClientHost, _: &mut mod_api::ReloadOverlayEvent<'_>) -> mod_api::Flow {
        mod_api::Flow::Continue
    }

    fn closing_save_screen_draw(
        &self,
        _: &dyn mod_api::ClientHost,
        _: &mut mod_api::ClosingSaveScreenDrawEvent<'_>,
    ) -> Option<()> {
        None
    }
}
pub const WIDTH: u32 = 2048;
pub const HEIGHT: u32 = 1024;
const LEN: usize = (WIDTH * HEIGHT * 4) as usize;
pub fn key(server: bool, id: &str) -> u64 {
    let id = if server {
        id.trim().to_ascii_lowercase()
    } else {
        id.to_string()
    };
    id.bytes()
        .fold(0xcbf29ce484222325u64 ^ server as u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
}
fn path(id: u64) -> PathBuf {
    PathBuf::from("cache/panoramas").join(format!("{id:016x}.rgba"))
}
pub fn store(id: u64, pixels: Vec<u8>, yaw: f32, eye: [f64; 3]) -> std::io::Result<()> {
    use std::io::Write;
    if pixels.len() != LEN {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let file = path(id);
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&tmp)?;
    let result = f
        .write_all(&pixels)
        .and_then(|_| f.write_all(&yaw.to_le_bytes()))
        .and_then(|_| {
            for axis in eye {
                f.write_all(&axis.to_le_bytes())?;
            }
            fs::rename(&tmp, file)
        });
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    if result.is_ok() {
        let mut p = preview();
        if p.id == Some(id) {
            p.pixels = Some(pixels.into());
            p.saved_yaw = Some(yaw);
            p.saved_eye = Some(eye);
            p.pending = None;
            p.upload = None;
        }
    }
    result
}
type Loaded = (Arc<[u8]>, Option<f32>, Option<[f64; 3]>);

#[derive(Default)]
struct Preview {
    id: Option<u64>,
    pixels: Option<Arc<[u8]>>,
    pending: Option<mpsc::Receiver<Option<Loaded>>>,
    last_draw: Option<Instant>,
    motion: f32,
    transition: Transition,
    saved_yaw: Option<f32>,
    saved_eye: Option<[f64; 3]>,
    live_eye: Option<[f64; 3]>,
    live: [f32; 3],
    upload: Option<(Mode, usize, Option<tiles::Window>)>,
    joining: bool,
    returning: bool,
}
static JOINING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn joining() -> bool {
    JOINING.load(std::sync::atomic::Ordering::Relaxed)
}
static PREVIEW: LazyLock<Mutex<Preview>> = LazyLock::new(Default::default);
fn preview() -> std::sync::MutexGuard<'static, Preview> {
    PREVIEW.lock().unwrap_or_else(|e| e.into_inner())
}
fn invalidate_upload() {
    // The texture can be replaced while its atlas keeps the same address.
    preview().upload = None;
}
pub fn select(id: Option<u64>) {
    let mut v = preview();
    // Home temporarily has no selection while MCUI reads the world list.
    if v.returning && id.is_none() {
        return;
    }
    if id == v.id && !v.joining {
        return;
    }
    JOINING.store(false, std::sync::atomic::Ordering::Relaxed);
    *v = Preview {
        id,
        ..Default::default()
    };
    let Some(id) = id else { return };
    let (tx, rx) = mpsc::channel();
    v.pending = Some(rx);
    let _ = std::thread::Builder::new()
        .name("panorama-read".into())
        .spawn(move || {
            let p = path(id);
            let data = fs::symlink_metadata(&p)
                .ok()
                .filter(|m| m.is_file() && m.len() <= (LEN + tiles::TRAILER) as u64)
                .and_then(|_| fs::read(p).ok())
                .and_then(tiles::decode)
                .map(|(bytes, yaw, eye)| (Arc::from(bytes), yaw, eye));
            let _ = tx.send(data);
        });
}
pub fn join(id: u64) {
    if preview().id != Some(id) { select(Some(id)); }
    let mut v = preview();
    v.returning = false;
    v.transition = Transition::default();
    v.live_eye = None;
    v.joining = true;
    JOINING.store(true, std::sync::atomic::Ordering::Relaxed);
}
pub fn leave(id: u64, camera: [f32; 3]) {
    select(Some(id));
    let mut v = preview();
    v.live = camera;
    v.motion = 0.;
    v.returning = true;
    v.upload = None;
    v.last_draw = None;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Home,
    Loading,
    Saving,
    Enter,
}
pub fn live_camera(eye: [f64; 3], yaw: f32, pitch: f32, fov: f32) {
    let mut v = preview();
    v.live_eye = Some(eye);
    v.live = [yaw, pitch, fov];
}
pub fn presented() {
    if !joining() {
        return;
    }
    let mut v = preview();
    if v.joining {
        v.transition.presented(Instant::now())
    }
}
// Home and the loading HUD can run before a world camera exists.
static HOME_FOV: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(70f32.to_bits());
pub fn set_home_fov(fov: f32) {
    if fov.is_finite() {
        HOME_FOV.store(fov.clamp(1., 179.).to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
}
pub fn view(mode: Mode, atlas: usize, aspect:f32) -> Option<(Option<Vec<u8>>, Camera, u8,Option<tiles::Window>)> {
    let home_fov = f32::from_bits(HOME_FOV.load(std::sync::atomic::Ordering::Relaxed));
    let mut v = preview();
    if mode == Mode::Saving && !v.returning {
        return None;
    }
    if mode == Mode::Enter && !v.joining {
        return None;
    }
    let fade = FADE.load(std::sync::atomic::Ordering::Relaxed);
    if let Some(rx) = &v.pending {
        match rx.try_recv() {
            Ok(data) => {
                if let Some((pixels, yaw, eye)) = data {
                    // Replace even a same-size fallback on the same atlas.
                    v.upload = None;
                    if v.pixels.is_none() && v.last_draw.is_some() {
                        // The fallback was already presented. Do not fade from black again.
                        v.motion = v.motion.max(0.25);
                    }
                    v.pixels = Some(pixels);
                    v.saved_yaw = yaw;
                    v.saved_eye = eye;
                }
                v.pending = None
            }
            Err(mpsc::TryRecvError::Disconnected) => v.pending = None,
            Err(_) => {}
        }
    }
    if mode == Mode::Enter {
        // A server can move a player between visits. Do not fly the camera
        // into a room that isn't the one behind the first playable frame.
        let close = v.saved_eye.zip(v.live_eye).is_some_and(|(a, b)| {
            a.into_iter().zip(b).map(|(x,y)| (x-y).powi(2)).sum::<f64>() <= 1.
        });
        if !fade || !close || v.transition.seconds >= 0.94 {
            JOINING.store(false, std::sync::atomic::Ordering::Relaxed);
            v.joining = false;
            return None;
        }
    }
    let pixels = v.pixels.clone();
    let now = Instant::now();
    if let Some(last) = v.last_draw.replace(now) {
        v.motion += now
            .saturating_duration_since(last)
            .as_secs_f32()
            .min(1. / 30.);
    }
    let t = v.motion;
    let spin = (t / 34.2).sin() * 68.4;
    let (camera, alpha) = if v.returning {
        let camera = transition::return_camera(if fade { t } else { 0.72 }, v.live, v.saved_yaw, spin, home_fov);
        if mode == Mode::Home && (!fade || t >= 0.72) {
            v.returning = false
        }
        (camera, 255)
    } else if mode == Mode::Enter {
        let live = v.live;
        let saved = v.saved_yaw;
        v.transition.camera(spin, live, saved, home_fov)
    } else {
        (
            Camera::new(spin, 10., home_fov),
            if mode == Mode::Home && fade && pixels.is_some() {
                (255. * (t / 0.25).min(1.)) as u8
            } else {
                255
            },
        )
    };
    let tile = if pixels.as_ref().is_some_and(|p| p.len() == LEN) {
        camera.window(aspect)
    } else {
        None
    };
    let stamp=(mode,atlas,tile);
    let send = v.upload.replace(stamp)!=Some(stamp);
    let patch = send.then(|| match pixels {
        Some(bytes) => tiles::tile(&bytes, tile),
        None => first_visit::SKY.clone(),
    });
    Some((patch, camera, alpha, tile))
}
#[macro_export]
macro_rules! panorama {
    ($atlas:expr,$batch:expr,$mode:expr,$patch:path) => {{
        let a = $atlas;
        let b = $batch;
        if let Some(r) = a.sprites.get("horizon/modimage") {
            let mode = $mode;
            let view = $crate::view(mode, a as *const _ as usize,b.physical_size[0] as f32/b.physical_size[1].max(1) as f32);
            // Keep the stock panorama from flashing through asynchronous reads and fades.
            if matches!(mode, $crate::Mode::Home | $crate::Mode::Loading)
                && view.as_ref().is_some_and(|(_, _, alpha, _)| *alpha < 255)
            {
                let start = b.vertices.len();
                let [w, h] = b.physical_size.map(|n| n as f32 / b.scale);
                b.fill(a, 0., 0., w, h, 0xff000000);
                b.keep_window_space(start);
            }
            if let Some((upload, camera, alpha,tile)) = view {
                // Diorama uploads its minimap into the top-left of this shared page
                // after HUD assembly. Keep the panorama in the bottom half.
                let offset = 512u32;
                if let Some(bytes) = upload {
                    use $patch as Patch;
                    b.patches.push(Patch {
                        x: (r.u0 * a.width as f32).round() as u32,
                        y: (r.v0 * a.height as f32).round() as u32 + offset,
                        width: 1024u32,
                        height: 512u32,
                        rgba: bytes,
                    });
                }
                let start = b.vertices.len();
                let [w, h] = b.physical_size.map(|n| n as f32 / b.scale);
                let point = |i: u32, j: u32| {
                    let (x, y) = (i as f32 / 44., j as f32 / 24.);
                    ([x * w, y * h],  $crate::tiles::uv(camera.uv(x, y, w / h),tile))
                };
                for j in 0..24 {
                    for i in 0..44 {
                        let q = [
                            point(i, j),
                            point(i + 1, j),
                            point(i + 1, j + 1),
                            point(i, j + 1),
                        ];
                        $crate::transition::cell(q, |quad| {
                            b.quad(
                                quad.map(|t| t.0),
                                quad.map(|(_, [u, v])| {
                                    [
                                        r.u0 + (0.5 + u * (1024u32 - 1) as f32) / a.width as f32,
                                        r.v0 + (offset as f32 + 0.5 + v * (512u32 - 1) as f32)
                                            / a.height as f32,
                                    ]
                                }),
                                ((alpha as u32) << 24) | 0xffffff,
                            );
                        });
                    }
                }
                b.keep_window_space(start);
            }
        }
    }};
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolation() {
        assert_ne!(key(true, "A"), key(false, "A"));
        assert_eq!(key(true, "a"), key(true, "A"));
        assert_ne!(key(false, "a"), key(false, "A"));
    }
    #[test]
    fn nested_menu_keeps_selected_camera_and_upload() {
        let id = key(true, "test.invalid");
        let (send, receive) = mpsc::channel();
        *preview() = Preview { id: Some(id), pending: Some(receive), ..Default::default() };
        // The destination is still reading. Both Home and terrain loading
        // get a panorama and repeated frames reuse the atlas upload.
        let sky = view(Mode::Home, 1, 1.5).unwrap().0.unwrap();
        assert_eq!(sky.len(), tiles::OLD);
        assert_ne!(sky[..4], sky[sky.len()-4..]);
        assert!(preview().pending.is_some());
        join(id);
        assert_eq!(view(Mode::Loading, 1, 1.5).unwrap().0.unwrap(), sky);
        assert!(view(Mode::Loading, 1, 1.5).unwrap().0.is_none());
        send.send(Some((vec![0; LEN].into(), Some(45.), Some([1., 2., 3.])))).unwrap();
        assert_eq!(view(Mode::Loading, 1, 1.5).unwrap().0.unwrap(), vec![0; tiles::OLD]);
        assert!(preview().pending.is_none());
        assert!(view(Mode::Loading, 1, 1.5).unwrap().3.is_some());
        live_camera([5., 2., 3.], 0., 0., 80.);
        assert!(view(Mode::Enter, 1, 1.5).is_none());
        assert!(!joining());
        assert!(view(Mode::Home, 1, 1.5).unwrap().0.is_some());
        select(Some(id));
        assert!(view(Mode::Home, 1, 1.5).unwrap().0.is_none());
        assert!(view(Mode::Home, 2, 1.5).unwrap().0.is_some());
        // The player can exist before terrain is ready. Both the resource
        // overlay and terrain background still need the same selection.
        join(id);
        live_camera([1., 2., 3.], 0., 0., 80.);
        assert!(view(Mode::Enter, 2, 1.5).is_some());
        preview().transition.seconds = 1.0;
        assert!(view(Mode::Enter, 2, 1.5).is_none());
        assert!(!joining());
        assert!(view(Mode::Loading, 2, 1.5).is_some());
        join(id);
        assert!(view(Mode::Loading, 3, 1.5).unwrap().0.is_some());
        assert!(view(Mode::Loading, 3, 1.5).unwrap().0.is_none());
        invalidate_upload();
        assert!(view(Mode::Loading, 3, 1.5).unwrap().0.is_some());
        assert!(view(Mode::Loading, 3, 1.5).unwrap().0.is_none());
        assert!(joining());
        select(None);
        assert_eq!(view(Mode::Home, 1, 1.5).unwrap().0.unwrap(), sky);
        assert!(preview().pixels.is_none());
    }
    #[test]
    fn bounds() {
        for ratio in [0.5, 1.6, 3.7] {
            for yaw in [-0.19, 0.19] {
                for x in [0., 1.] {
                    assert!(
                        Camera::new(yaw, 10., 85.)
                            .uv(x, x, ratio)
                            .iter()
                            .all(|c| (0.0..=1.).contains(c))
                    )
                }
            }
        }
    }
}

pub const SIDE: u32 = 768;
pub const FIRST: u64 = 0x534d57000000;
pub type Faces = [Vec<u8>; 6];
pub struct Capture {
    pub eye: [f64; 3],
    pub last_face: Instant,
    pub next: usize,
    pub paused: bool,
    pub send: mpsc::Sender<(usize, Vec<u8>)>,
}
pub static JOB: Mutex<Option<Capture>> = Mutex::new(None);
pub fn job() -> std::sync::MutexGuard<'static, Option<Capture>> {
    JOB.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn begin(eye: [f64; 3], paused: bool, work: impl FnOnce(Faces) + Send + 'static) {
    let (tx, rx) = mpsc::channel::<(usize, Vec<u8>)>();
    let mut job = job();
    if job
        .as_ref()
        .is_some_and(|j| (!paused || j.paused) && j.last_face.elapsed().as_secs() < 4)
    {
        return;
    }
    let result = std::thread::Builder::new()
        .name("panorama-save".into())
        .spawn(move || {
            let mut faces: Faces = Default::default();
            for _ in 0..6 {
                let Ok((k, v)) = rx.recv_timeout(std::time::Duration::from_secs(4)) else {
                    return;
                };
                if k >= 6 || v.len() != (SIDE * SIDE * 4) as usize || !faces[k].is_empty() {
                    return;
                }
                faces[k] = v;
            }
            work(faces)
        });
    if result.is_ok() {
        *job = Some(Capture {
            eye,
            last_face: Instant::now(),
            next: 0,
            paused,
            send: tx,
        })
    }
}

static LOADED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn read_settings(host: &dyn mod_api::ClientHost) {
    use std::sync::atomic::Ordering::Relaxed;
    let Some(capture) = host.setting_bool("capture") else { return };
    CAPTURE.store(capture, Relaxed);
    FADE.store(host.setting_bool("fade").unwrap_or(true), Relaxed);
    LOADED.store(true, Relaxed);
}

use std::sync::atomic::AtomicBool;
static CAPTURE: AtomicBool = AtomicBool::new(true);
static FADE: AtomicBool = AtomicBool::new(true);
pub fn capture_enabled() -> bool { CAPTURE.load(std::sync::atomic::Ordering::Relaxed) }

// Only a completed write ends automatic seeding. A slow disk or GPU can
// abandon a capture even after all six passes have been requested.
#[derive(Clone, Copy)]
struct Seed {
    key: u64,
    since: Instant,
    attempts: usize,
}
const RETRIES: [u64; 3] = [8, 20, 45];
thread_local! {
    static SEED: std::cell::Cell<Option<Seed>> = const { std::cell::Cell::new(None) };
}
pub fn reset_seed() {
    SEED.set(None);
    // Never complete the previous destination's partial cube with new terrain.
    job().take();
}
pub fn seed_due(id: u64) -> bool {
    let mut seed = SEED.get().filter(|s| s.key == id).unwrap_or_else(|| {
        let started = Seed { key: id, since: Instant::now(), attempts: 0 };
        SEED.set(Some(started));
        started
    });
    let Some(&after) = RETRIES.get(seed.attempts) else { return false };
    if seed.since.elapsed().as_secs() < after { return false }
    if job().as_ref().is_some_and(|job| job.last_face.elapsed().as_secs() < 4) {
        return false
    }
    let saved = fs::symlink_metadata(path(id)).is_ok_and(|m| {
        let bytes = m.len() as usize;
        m.is_file() && bytes == LEN + tiles::TRAILER
    });
    seed.attempts = if saved { RETRIES.len() } else { seed.attempts + 1 };
    SEED.set(Some(seed));
    !saved
}

#[test]
fn an_incomplete_seed_retries_with_a_limit() {
    let key = key(true, "missing.invalid:65527");
    let start = Instant::now();
    for (n, delay) in RETRIES.iter().enumerate() {
        SEED.set(Some(Seed { key, since:start - std::time::Duration::from_secs(*delay), attempts:n }));
        assert!(seed_due(key));
        assert!(!seed_due(key));
    }
    assert!(!seed_due(key.wrapping_add(1)));
    reset_seed();
}
