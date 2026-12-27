//! A seamless dusk sky for a destination that has never supplied a frame.
//! It exists only in memory. The first real capture always owns the disk key.
use std::f32::consts::TAU;
use std::sync::LazyLock;
type Color = [u8; 3];
const W: usize = super::tiles::W / 2;
const H: usize = super::tiles::H / 2;

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|k| (a[k] as f32 * (1. - t) + b[k] as f32 * t) as u8)
}
fn noise(i: usize) -> usize {
    let n = (i as u32).wrapping_mul(0x9e3779b9);
    ((n >> 16) ^ n) as usize
}
// Steps align with texels. All angular frequencies wrap after one turn.
fn column(x: usize, pixels: &mut [u8]) {
    let angle = |step: usize| TAU * ((x / step * step) as f32 / W as f32 - 0.5);
    let a = angle(1);
    let sun = (a - 0.72).cos().max(0.).powi(12);
    let b = angle(2);
    let peaks = 36.
        + 14. * (4. * b).sin()
        + 9. * (9. * b + 0.5).sin()
        + 6. * (19. * b).sin()
        + 3. * (41. * b).cos();
    let ridge = H / 2 - (peaks as usize / 2) * 2;
    let coast = H / 2 + 4;
    let hill = coast - (13. + 8. * (3. * b - 1.3).sin() + 5. * (7. * b + 0.9).cos()) as usize;
    let tree = noise(x / 8);
    let pine = hill - (5 + tree % 14).saturating_sub((x % 8).abs_diff(4) * 3);
    let mut sky = [0; 3];
    for y in 0..coast {
        let t = y as f32 / (H / 2) as f32;
        let mut color = mix([27, 48, 92], [145, 191, 218], t * t);
        color = mix(color, [252, 168, 116], ((t - 0.48) * 2.).max(0.) * sun);
        let dx = (a - 0.72).abs();
        let dy = (y as f32 - 182.).abs();
        if dx < 0.071 && dy < 10. {
            color = [255, 237, 183]
        } else if (103..205).contains(&y) {
            let cloud = noise((x / 30) + (y / 6) * 137);
            if cloud % 16 == 0 && noise(y / 6) % 3 != 0 {
                color = mix(color, [255, 222, 196], 0.25);
            }
        }
        if y >= ridge {
            color = mix([78, 109, 145], [153, 133, 142], sun);
            if y - ridge < 3 && peaks > 40. {
                color = mix(color, [202, 212, 226], 0.72)
            }
        }
        if y >= pine {
            color = mix([32, 66, 83], [60, 82, 93], sun);
            if y >= hill {
                color = mix(color, [23, 49, 70], 0.5)
            }
        }
        if y == coast - 1 {
            sky = color;
        }
        set(pixels, x, y, color);
    }
    for y in coast..H {
        let d = y - coast;
        let shimmer = noise(x / 5 + noise(y)) % 24;
        let c = mix([70, 123, 154], [15, 40, 69], d as f32 / 174.);
        let c = mix(c, sky, (1. - d as f32 / 22.) * 0.77);
        let c = mix(
            c,
            [255, 195, 129],
            sun * sun * (shimmer as f32 / 42.) * (1. - d as f32 / 105.),
        );
        set(pixels, x, y, c);
    }
}
fn set(buf: &mut [u8], x: usize, y: usize, c: Color) {
    let i = 4 * (x + y * W);
    buf[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
}
pub(super) static SKY: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut data = vec![0; W * H * 4];
    for x in 0..W {
        column(x, &mut data)
    }
    data
});
