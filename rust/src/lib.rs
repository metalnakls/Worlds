use std::{
    fs,
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex, mpsc},
    time::Instant,
};
#[derive(Default)]
struct ShowMyWorld;
#[mod_api::horizon_mod]
impl mod_api::Hooks for ShowMyWorld {}
pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 512;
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
pub fn store(id: u64, pixels: Vec<u8>) -> std::io::Result<()> {
    use std::io::Write;
    if pixels.len() != LEN {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let file = path(id);
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create_new(&tmp)?;
    let result = f.write_all(&pixels).and_then(|_| fs::rename(&tmp, file));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    if result.is_ok() {
        let mut p = preview();
        if p.id == Some(id) {
            p.pixels = Some(pixels.into());
            p.pending = None;
            p.upload = None;
        }
    }
    result
}
#[derive(Default)]
struct Preview {
    id: Option<u64>,
    pixels: Option<Arc<[u8]>>,
    pending: Option<mpsc::Receiver<Option<Arc<[u8]>>>>,
    start: Option<Instant>,
    entered: Option<Instant>,
    upload: Option<(Mode, usize)>,
    joining: bool,
}
static PREVIEW: LazyLock<Mutex<Preview>> = LazyLock::new(Default::default);
fn preview() -> std::sync::MutexGuard<'static, Preview> {
    PREVIEW.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn select(id: Option<u64>) {
    let mut v = preview();
    if id == v.id && !v.joining {
        return;
    }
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
                .filter(|m| m.is_file() && m.len() == LEN as u64)
                .and_then(|_| fs::read(p).ok())
                .filter(|b| b.len() == LEN)
                .map(Arc::from);
            let _ = tx.send(data);
        });
}
pub fn join(id: u64) {
    select(Some(id));
    preview().joining = true;
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Home,
    Loading,
    Enter,
}
pub fn view(mode: Mode, atlas: usize) -> Option<(Option<Arc<[u8]>>, f32, u8)> {
    let mut v = preview();
    if mode != Mode::Home && !v.joining {
        return None;
    }
    if mode == Mode::Enter
        && v.entered
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f32()
            >= 0.95
    {
        *v = Preview::default();
        return None;
    }
    if let Some(rx) = &v.pending {
        match rx.try_recv() {
            Ok(data) => {
                v.pixels = data;
                v.pending = None
            }
            Err(mpsc::TryRecvError::Disconnected) => v.pending = None,
            Err(_) => {}
        }
    }
    let pixels = v.pixels.clone()?;
    let t = v
        .start
        .get_or_insert_with(Instant::now)
        .elapsed()
        .as_secs_f32();
    let fade = v.entered.map_or(1., |at| {
        ((0.95 - at.elapsed().as_secs_f32()) / 0.55).clamp(0., 1.)
    });
    let alpha = if mode == Mode::Home {
        (t / 0.25).min(1.)
    } else {
        fade
    };
    let send = v.upload.replace((mode, atlas)) != Some((mode, atlas));
    Some((
        send.then_some(pixels),
        (0.15 * t).sin() * 0.19 * fade,
        (255. * alpha) as u8,
    ))
}
// A rectilinear view over an equirectangular texture. The mesh is fixed-size at every display scale.
pub fn uv(x: f32, y: f32, ratio: f32, yaw: f32) -> [f32; 2] {
    let horizontal = (x - 0.5) * ratio * 1.65;
    [
        0.5 + yaw + horizontal.atan() / std::f32::consts::TAU,
        0.5 + ((y - 0.5) * 1.65).atan2(horizontal.hypot(1.)) / std::f32::consts::PI,
    ]
}
#[macro_export]
macro_rules! panorama {
    ($atlas:expr,$batch:expr,$mode:expr,$patch:path) => {{
        let a = $atlas;
        let b = $batch;
        if let Some(r) = a.sprites.get("horizon/modimage")
            && let Some((upload, yaw, alpha)) = $crate::view($mode, a as *const _ as usize)
        {
            // Diorama uploads its minimap into the top-left of this shared page
            // after HUD assembly. Keep the panorama in the bottom half.
            let offset = $crate::HEIGHT;
            if let Some(bytes) = upload {
                use $patch as Patch;
                b.patches.push(Patch {
                    x: (r.u0 * a.width as f32).round() as u32,
                    y: (r.v0 * a.height as f32).round() as u32 + offset,
                    width: $crate::WIDTH,
                    height: $crate::HEIGHT,
                    rgba: bytes.to_vec(),
                });
            }
            let start = b.vertices.len();
            let [w, h] = b.physical_size.map(|n| n as f32 / b.scale);
            let point = |i: u32, j: u32| {
                let (x, y) = (i as f32 / 44., j as f32 / 24.);
                let [u, v] = $crate::uv(x, y, w / h, yaw);
                (
                    [x * w, y * h],
                    [
                        r.u0 + u * 1024. / a.width as f32,
                        r.v0 + (offset as f32 + v * $crate::HEIGHT as f32) / a.height as f32,
                    ],
                )
            };
            for j in 0..24 {
                for i in 0..44 {
                    let q = [
                        point(i, j),
                        point(i + 1, j),
                        point(i + 1, j + 1),
                        point(i, j + 1),
                    ];
                    b.quad(
                        q.map(|t| t.0),
                        q.map(|t| t.1),
                        ((alpha as u32) << 24) | 0xffffff,
                    );
                }
            }
            b.keep_window_space(start);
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
    fn bounds() {
        for ratio in [0.5, 1.6, 3.7] {
            for yaw in [-0.19, 0.19] {
                for x in [0., 1.] {
                    assert!(uv(x, x, ratio, yaw).iter().all(|c| (0.0..=1.).contains(c)))
                }
            }
        }
    }
}

pub const SIDE: u32 = 384;
pub const FIRST: u64 = 0x534d57000000;
pub type Faces = [Vec<u8>; 6];
pub struct Capture {
    pub eye: [f64; 3],
    pub started: Instant,
    pub next: usize,
    pub send: mpsc::Sender<(usize, Vec<u8>)>,
}
pub static JOB: Mutex<Option<Capture>> = Mutex::new(None);
pub fn job() -> std::sync::MutexGuard<'static, Option<Capture>> {
    JOB.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn begin(eye: [f64; 3], work: impl FnOnce(Faces) + Send + 'static) {
    let (tx, rx) = mpsc::channel::<(usize, Vec<u8>)>();
    let mut job = job();
    if job
        .as_ref()
        .is_some_and(|j| j.started.elapsed().as_secs() < 4)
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
            started: Instant::now(),
            next: 0,
            send: tx,
        })
    }
}
