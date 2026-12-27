//! Camera handoff for an equirectangular preview. Angles are degrees.
use std::time::Instant;

#[derive(Default)]
pub struct Transition {
    pub seconds: f32,
    last: Option<Instant>,
    queued: bool,
    origin: Option<f32>,
}

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Transition {
    pub fn presented(&mut self, now: Instant) {
        if !std::mem::take(&mut self.queued) {
            return;
        }
        if let Some(last) = self.last.replace(now) {
            // Loader stalls never count as time that the animation was visible.
            self.seconds += now
                .saturating_duration_since(last)
                .as_secs_f32()
                .min(1. / 30.);
        }
    }
    pub fn camera(
        &mut self,
        spin: f32,
        [yaw, pitch, fov]: [f32; 3],
        saved_yaw: Option<f32>,
        home_fov: f32,
    ) -> (Camera, u8) {
        self.queued = true;
        let origin = *self.origin.get_or_insert(spin);
        let target = yaw - saved_yaw.unwrap_or(yaw);
        let delta = (target - origin + 180.).rem_euclid(360.) - 180.;
        let t = ease(self.seconds / 0.72);
        let alpha = 1. - ease((self.seconds - 0.62) / 0.32);
        let camera = Camera::new(
            origin + delta * t,
            10. + (pitch - 10.) * t,
            home_fov + (fov - home_fov) * t,
        );
        (camera, (alpha * 255.).round() as u8)
    }
}

/// Ease from the last live view to the home panorama. The final heading
/// matches the idle spin even if the saving screen lasts only one frame.
pub fn return_camera(
    seconds: f32,
    [yaw, pitch, fov]: [f32; 3],
    saved: Option<f32>,
    spin: f32,
    home_fov: f32,
) -> Camera {
    let t = ease(seconds / 0.72);
    let start = yaw - saved.unwrap_or(yaw);
    let delta = (spin - start + 180.).rem_euclid(360.) - 180.;
    Camera::new(
        start + delta * t,
        pitch + (10. - pitch) * t,
        fov + (home_fov - fov) * t,
    )
}

#[derive(Clone, Copy)]
pub struct Camera {
    yaw: f32,
    sin: f32,
    cos: f32,
    tan: f32,
}
impl Camera {
    pub fn new(yaw: f32, pitch: f32, fov: f32) -> Self {
        let (sin, cos) = pitch.to_radians().sin_cos();
        Self {
            yaw: yaw / 360.,
            sin,
            cos,
            tan: (fov.clamp(1., 179.).to_radians() * 0.5).tan(),
        }
    }
    pub fn window(self, aspect: f32) -> Option<crate::tiles::Window> {
        // Looking over a pole needs longitudes on both sides of the camera.
        if self.cos <= self.sin.abs() * self.tan {
            return None;
        }
        let center = ((0.5 + self.yaw) * 64.).round() as i32 * 32;
        let (mut north, mut south) = (1.0f32, 0.0f32);
        // The extreme latitudes lie on the centerline or at the corners.
        for y in [0., 1.] {
            for x in [0., 0.5, 1.] {
                let [u, v] = self.uv(x, y, aspect);
                if ((u - center as f32 / 2048. + 0.5).rem_euclid(1.) - 0.5).abs() >= 0.25 {
                    return None;
                }
                north = north.min(v);
                south = south.max(v);
            }
        }
        // Move the strip with pitch. Wider views need more source rows,
        // never a horizontal resolution drop. Align uploads to 16 rows.
        let top = (north * 1024.).floor() as usize / 16 * 16;
        let bottom = (south * 1024.).ceil() as usize;
        let height = (bottom - top).div_ceil(16).clamp(32, 64) * 16;
        let top = top.min(1024 - height);
        Some(crate::tiles::Window { center, top, height })
    }
    pub fn uv(self, x: f32, y: f32, ratio: f32) -> [f32; 2] {
        let right = (2. * x - 1.) * ratio * self.tan;
        let down = (2. * y - 1.) * self.tan;
        let forward = self.cos - down * self.sin;
        let vertical = self.sin + down * self.cos;
        [
            (0.5 + self.yaw + right.atan2(forward) / std::f32::consts::TAU).rem_euclid(1.),
            0.5 + vertical.atan2(forward.hypot(right)) / std::f32::consts::PI,
        ]
    }
}
type Point = ([f32; 2], [f32; 2]);
/// Split cells crossing the texture seam so the GPU never interpolates across the whole map.
pub fn cell(mut q: [Point; 4], mut draw: impl FnMut([Point; 4])) {
    let lo = q.iter().map(|p| p.1[0]).fold(1., f32::min);
    let hi = q.iter().map(|p| p.1[0]).fold(0., f32::max);
    if hi - lo <= 0.5 {
        draw(q);
        return;
    }
    for p in &mut q {
        if p.1[0] < 0.5 {
            p.1[0] += 1.
        }
    }
    for right in [false, true] {
        let mut poly = [q[0]; 8];
        let mut n = 0;
        let mut a = q[3];
        for b in q {
            if (a.1[0] >= 1.) != (b.1[0] >= 1.) {
                let t = (1. - a.1[0]) / (b.1[0] - a.1[0]);
                let mix = |x: f32, y: f32| x + t * (y - x);
                poly[n] = (
                    [mix(a.0[0], b.0[0]), mix(a.0[1], b.0[1])],
                    [1., mix(a.1[1], b.1[1])],
                );
                n += 1;
            }
            if (b.1[0] >= 1.) == right {
                poly[n] = b;
                n += 1
            }
            a = b;
        }
        if right {
            for p in &mut poly[..n] {
                p.1[0] -= 1.
            }
        }
        for i in 2..n {
            draw([poly[0], poly[i - 1], poly[i], poly[i]])
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn exit_starts_at_live_view_and_finishes_on_home() {
        let pose = [359., -23., 72.];
        for (time, expected) in [
            (0., Camera::new(-2., -23., 72.)),
            (0.72, Camera::new(1., 10., 85.)),
        ] {
            let cam = return_camera(time, pose, Some(1.), 1., 85.);
            for x in [0.1, 0.5, 0.9] {
                let a = cam.uv(x, 0.4, 1.6);
                let b = expected.uv(x, 0.4, 1.6);
                assert!((a[0] - b[0]).abs() < 0.0001 && (a[1] - b[1]).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn stalls_cannot_skip_the_handoff() {
        let now = Instant::now();
        let mut t = Transition::default();
        for i in 0..2 {
            let (_, alpha) = t.camera(25., [125., 32., 70.], Some(95.), 85.);
            assert_eq!(alpha, 255);
            t.presented(now + Duration::from_secs(i * 4));
        }
        assert!(t.seconds < 0.034);
        t.presented(now + Duration::from_secs(20));
        assert!(t.seconds < 0.034);
    }
    #[test]
    fn projection_matches_live_view() {
        let mut t = Transition {
            seconds: 0.74,
            ..Default::default()
        };
        let (camera, alpha) = t.camera(25., [125., 36., 70.], Some(95.), 85.);
        assert!(alpha > 0);
        let [u, v] = camera.uv(0.5, 0.5, 1.6);
        assert!((u - 0.5 - 30. / 360.).abs() < 0.0001);
        assert!((v - 0.7).abs() < 0.0001);
        let flat = Camera::new(0., 0., 70.);
        assert!((flat.uv(0.5, 1., 1.6)[1] - 0.5 - 35. / 180.).abs() < 0.0001)
    }
    #[test]
    fn window_covers_loading_and_skips_poles() {
        for yaw in [0., 90., 179., -196.] {
            assert!(Camera::new(yaw, 10., 85.).window(1.54).is_some());
            assert!(Camera::new(yaw, -75., 85.).window(1.54).is_none());
        }
    }
    #[test]
    fn custom_lenses_keep_the_same_projection_through_the_handoff() {
        for fov in [30., 70., 84., 95., 110.] {
            let mut transition = Transition::default();
            let live = [179., 10., fov];
            let home = Camera::new(179., 10., fov);
            let (enter, _) = transition.camera(179., live, Some(0.), fov);
            let leave = return_camera(0.72, live, Some(0.), 179., fov);
            for ratio in [0.55, 1.54, 3.2] {
                let tile = enter.window(ratio).expect("keep the high resolution view");
                for x in [0., 0.5, 1.] {
                    for y in [0., 0.5, 1.] {
                        let point = home.uv(x, y, ratio);
                        assert_eq!(enter.uv(x, y, ratio), point);
                        assert_eq!(leave.uv(x, y, ratio), point);
                        let [u, v] = crate::tiles::uv(point, Some(tile));
                        assert!((0.0..=1.).contains(&u) && (0.0..=1.).contains(&v));
                    }
                }
            }
        }
    }
    #[test]
    fn rear_seam_does_not_smear() {
        let mut count = 0;
        cell(
            [
                ([0., 0.], [0.99, 0.]),
                ([1., 0.], [0.01, 0.]),
                ([1., 1.], [0.01, 1.]),
                ([0., 1.], [0.99, 1.]),
            ],
            |q| {
                count += 1;
                for p in q {
                    assert!((p.1[0] - q[0].1[0]).abs() < 0.03);
                }
            },
        );
        assert_eq!(count, 4)
    }
}
