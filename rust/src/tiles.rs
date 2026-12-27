pub const W: usize = 2048;
pub const H: usize = 1024;
pub const BYTES: usize = W * H * 4;
pub const OLD: usize = BYTES / 4;
// Older files may lack a yaw or capture point. They still make good
// backgrounds, but are not evidence of where this session will start.
pub const TRAILER: usize = 4 + 3 * 8;
pub fn decode(mut data: Vec<u8>) -> Option<(Vec<u8>, Option<f32>, Option<[f64; 3]>)> {
    let len = [BYTES, OLD].into_iter().find(|&n| {
        data.len() == n || data.len() == n + 4 || data.len() == n + TRAILER
    })?;
    let yaw = data.get(len..len + 4)
        .and_then(|b| b.try_into().ok()).map(f32::from_le_bytes).filter(|v| v.is_finite());
    let eye = data.get(len + 4..len + TRAILER).map(|xyz| {
        std::array::from_fn(|i| f64::from_le_bytes(xyz[i * 8..i * 8 + 8].try_into().unwrap()))
    }).filter(|xyz: &[f64; 3]| xyz.iter().all(|c| c.is_finite()));
    data.truncate(len);
    Some((data, yaw, eye))
}
// The shared atlas has room for a 1024 x 512 window. Keep the original
// texels while loading. Wide or steep views can use the complete sphere.
pub fn tile(bytes: &[u8], center: Option<i32>) -> Vec<u8> {
    if bytes.len() == OLD {
        return bytes.to_vec();
    }
    let mut out = Vec::with_capacity(OLD);
    if let Some(mid) = center {
        let x = (mid - W as i32 / 4).rem_euclid(W as i32) as usize;
        let first = (W - x).min(W / 2);
        for row in bytes.chunks_exact(W * 4).skip(313).take(H / 2) {
            out.extend_from_slice(&row[x * 4..(x + first) * 4]);
            out.extend_from_slice(&row[..(W / 2 - first) * 4]);
        }
    } else {
        for row in bytes.chunks_exact(W * 4).step_by(2) {
            for p in row.chunks_exact(8) {
                out.extend_from_slice(&p[..4]);
            }
        }
    }
    out
}
pub fn uv([u, v]: [f32; 2], mid: Option<i32>) -> [f32; 2] {
    if let Some(m) = mid {
        [
            0.5 + 2. * ((u - m as f32 / W as f32 + 0.5).rem_euclid(1.) - 0.5),
            (v * H as f32 - 313.) / 512.,
        ]
    } else {
        [u, v]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration() {
        for n in [BYTES, OLD] {
            let mut b = vec![0; n];
            b.extend(25f32.to_le_bytes());
            let (bytes, y, point) = decode(b).unwrap();
            assert!(point.is_none());
            let mut located = bytes.clone();
            for component in [25f32.to_le_bytes().as_slice(), &1f64.to_le_bytes(),
                              &2f64.to_le_bytes(), &3f64.to_le_bytes()] {
                located.extend_from_slice(component);
            }
            assert_eq!(decode(located).unwrap().2, Some([1., 2., 3.]));
            assert_eq!(y, Some(25.));
            assert_eq!(tile(&bytes, None).len(), OLD);
        }
        assert!(decode(vec![0; 103]).is_none());
    }
    #[test]
    fn seam() {
        let mut b = vec![0; BYTES];
        b[313 * W * 4] = 42;
        let t = tile(&b, Some(0));
        assert_eq!(t.len(), OLD);
        assert_eq!(t[512 * 4], 42);
        assert!((uv([0.99, 0.5], Some(0))[0] - 0.48).abs() < 0.001);
    }
}
