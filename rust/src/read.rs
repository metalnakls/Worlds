fn show_my_world_read(view: &mut WorldViewDrawn<'_>) {
    use mod_show_my_world as smw;
    use wgpu::{BufferUsages as B, TextureFormat as F};
    if !(smw::FIRST..smw::FIRST + 6).contains(&view.id) || view.size != [smw::SIDE; 2] {
        return;
    }
    let i = (view.id - smw::FIRST) as usize;
    let sender = {
        let mut guard = smw::job();
        let Some(job) = guard.as_mut() else { return };
        if i != job.next {
            return;
        }
        let tx = job.send.clone();
        job.next += 1;
        job.last_face = std::time::Instant::now();
        if job.next == 6 {
            *guard = None;
        }
        tx
    };
    let fmt = view.color_format.remove_srgb_suffix();
    let bpp = match fmt {
        F::Rgba16Float => 8,
        F::Rgba8Unorm | F::Bgra8Unorm => 4,
        _ => return,
    };
    let row = smw::SIDE * bpp;
    let buffer = view.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Show My World"),
        size: u64::from(row * smw::SIDE),
        usage: B::COPY_DST | B::MAP_READ,
        mapped_at_creation: false,
    });
    view.encoder.copy_texture_to_buffer(
        view.color.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: smw::SIDE,
            height: smw::SIDE,
            depth_or_array_layers: 1,
        },
    );
    let read = buffer.clone();
    view.encoder
        .map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            if result.is_err() {
                return;
            }
            let Ok(data) = read.get_mapped_range(..) else {
                return;
            };
            let mut bytes = Vec::with_capacity((smw::SIDE * smw::SIDE * 4) as usize);
            if fmt == F::Rgba16Float {
                for p in data.chunks_exact(8) {
                    for c in [0, 2, 4] {
                        let linear = half::f16::from_le_bytes([p[c], p[c + 1]]).to_f32().max(0.);
                        let v = if linear > 0.8 {
                            1. - 0.04 / (linear - 0.6)
                        } else {
                            linear
                        };
                        let srgb = if v <= 0.0031308 {
                            v * 12.92
                        } else {
                            1.055 * v.powf(1. / 2.4) - 0.055
                        };
                        bytes.push((srgb * 255. + 0.5) as u8);
                    }
                    bytes.push(255);
                }
            } else {
                bytes.extend_from_slice(&data);
                for p in bytes.chunks_exact_mut(4) {
                    if fmt == F::Bgra8Unorm {
                        p.swap(0, 2)
                    }
                    p[3] = 255;
                }
            }
            drop(data);
            read.unmap();
            let _ = sender.send((i, bytes));
        });
}
