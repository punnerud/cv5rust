//! Multi-scale diffusion inpainting.
//!
//! The masked region is reconstructed coarse-to-fine: the image is repeatedly
//! downsampled (averaging only known pixels), the hole is filled at the
//! coarsest level, and each finer level is initialised from the level below
//! and relaxed with Jacobi iterations over the hole pixels only.

const COARSE_SIZE: usize = 8;
const ITERATIONS_PER_LEVEL: usize = 80;

struct Level {
    w: usize,
    h: usize,
    rgb: Vec<f32>,    // 3 channels
    unknown: Vec<bool>,
}

/// `mask`: one byte per pixel, non-zero marks the region to fill.
pub fn inpaint(data: &mut [u8], w: usize, h: usize, mask: &[u8]) {
    if !mask.iter().any(|&m| m != 0) {
        return;
    }
    let base = Level {
        w,
        h,
        rgb: data
            .chunks_exact(4)
            .flat_map(|px| [px[0] as f32, px[1] as f32, px[2] as f32])
            .collect(),
        unknown: mask.iter().map(|&m| m != 0).collect(),
    };

    // Build pyramid.
    let mut pyramid = vec![base];
    while {
        let top = pyramid.last().unwrap();
        top.w.min(top.h) > COARSE_SIZE && top.unknown.iter().any(|&u| u)
    } {
        let next = downsample(pyramid.last().unwrap());
        pyramid.push(next);
    }

    // Fill coarsest level: init unknowns with mean of known pixels, then relax.
    {
        let top = pyramid.last_mut().unwrap();
        let mut mean = [0f32; 3];
        let mut n = 0f32;
        for (i, &u) in top.unknown.iter().enumerate() {
            if !u {
                for c in 0..3 {
                    mean[c] += top.rgb[i * 3 + c];
                }
                n += 1.0;
            }
        }
        if n > 0.0 {
            for c in 0..3 {
                mean[c] /= n;
            }
        } else {
            mean = [128.0; 3];
        }
        for (i, &u) in top.unknown.iter().enumerate() {
            if u {
                for c in 0..3 {
                    top.rgb[i * 3 + c] = mean[c];
                }
            }
        }
        relax(top, ITERATIONS_PER_LEVEL * 4);
    }

    // Propagate up.
    for li in (0..pyramid.len() - 1).rev() {
        let (fine_slice, coarse_slice) = pyramid.split_at_mut(li + 1);
        let fine = &mut fine_slice[li];
        let coarse = &coarse_slice[0];
        for y in 0..fine.h {
            for x in 0..fine.w {
                let i = y * fine.w + x;
                if fine.unknown[i] {
                    let cx = (x / 2).min(coarse.w - 1);
                    let cy = (y / 2).min(coarse.h - 1);
                    let ci = cy * coarse.w + cx;
                    for c in 0..3 {
                        fine.rgb[i * 3 + c] = coarse.rgb[ci * 3 + c];
                    }
                }
            }
        }
        relax(fine, ITERATIONS_PER_LEVEL);
    }

    let filled = &pyramid[0];
    for (i, px) in data.chunks_exact_mut(4).enumerate() {
        if filled.unknown[i] {
            for c in 0..3 {
                px[c] = filled.rgb[i * 3 + c].max(0.0).min(255.0) as u8;
            }
            px[3] = 255;
        }
    }
}

fn downsample(src: &Level) -> Level {
    let w = (src.w + 1) / 2;
    let h = (src.h + 1) / 2;
    let mut rgb = vec![0f32; w * h * 3];
    let mut unknown = vec![true; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0f32; 3];
            let mut all = [0f32; 3];
            let mut known = 0f32;
            let mut total = 0f32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let sx = x * 2 + dx;
                    let sy = y * 2 + dy;
                    if sx < src.w && sy < src.h {
                        let si = sy * src.w + sx;
                        total += 1.0;
                        for c in 0..3 {
                            all[c] += src.rgb[si * 3 + c];
                        }
                        if !src.unknown[si] {
                            known += 1.0;
                            for c in 0..3 {
                                sum[c] += src.rgb[si * 3 + c];
                            }
                        }
                    }
                }
            }
            let di = y * w + x;
            if known > 0.0 {
                unknown[di] = false;
                for c in 0..3 {
                    rgb[di * 3 + c] = sum[c] / known;
                }
            } else {
                for c in 0..3 {
                    rgb[di * 3 + c] = all[c] / total;
                }
            }
        }
    }
    Level { w, h, rgb, unknown }
}

/// Jacobi relaxation: every unknown pixel becomes the average of its
/// 4-neighbourhood. Known pixels are fixed boundary conditions.
fn relax(level: &mut Level, iterations: usize) {
    let (w, h) = (level.w, level.h);
    let holes: Vec<usize> = (0..w * h).filter(|&i| level.unknown[i]).collect();
    if holes.is_empty() {
        return;
    }
    let mut next = level.rgb.clone();
    for _ in 0..iterations {
        for &i in &holes {
            let x = i % w;
            let y = i / w;
            let mut sum = [0f32; 3];
            let mut n = 0f32;
            let mut acc = |ni: usize| {
                for c in 0..3 {
                    sum[c] += level.rgb[ni * 3 + c];
                }
                n += 1.0;
            };
            if x > 0 {
                acc(i - 1);
            }
            if x + 1 < w {
                acc(i + 1);
            }
            if y > 0 {
                acc(i - w);
            }
            if y + 1 < h {
                acc(i + w);
            }
            for c in 0..3 {
                next[i * 3 + c] = sum[c] / n;
            }
        }
        for &i in &holes {
            for c in 0..3 {
                level.rgb[i * 3 + c] = next[i * 3 + c];
            }
        }
    }
}

/// Flood-fill a region of similar colour starting at (sx, sy); returns a
/// per-pixel mask (1 = selected) dilated by `grow` pixels.
pub fn flood_select(
    data: &[u8],
    w: usize,
    h: usize,
    sx: usize,
    sy: usize,
    tolerance: f32,
    grow: usize,
) -> Vec<u8> {
    let mut mask = vec![0u8; w * h];
    if sx >= w || sy >= h {
        return mask;
    }
    let seed = sy * w + sx;
    let seed_rgb = [
        data[seed * 4] as f32,
        data[seed * 4 + 1] as f32,
        data[seed * 4 + 2] as f32,
    ];
    let tol2 = tolerance * tolerance * 3.0;
    let mut queue = vec![seed];
    mask[seed] = 1;
    while let Some(i) = queue.pop() {
        let x = i % w;
        let y = i / w;
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx >= w || ny >= h {
                continue;
            }
            let ni = ny * w + nx;
            if mask[ni] != 0 {
                continue;
            }
            let d: f32 = (0..3)
                .map(|c| {
                    let v = data[ni * 4 + c] as f32 - seed_rgb[c];
                    v * v
                })
                .sum();
            if d <= tol2 {
                mask[ni] = 1;
                queue.push(ni);
            }
        }
    }
    dilate(&mut mask, w, h, grow);
    mask
}

pub fn dilate(mask: &mut [u8], w: usize, h: usize, steps: usize) {
    for _ in 0..steps {
        let snapshot = mask.to_vec();
        for y in 0..h {
            for x in 0..w {
                if snapshot[y * w + x] != 0 {
                    continue;
                }
                let hit = (x > 0 && snapshot[y * w + x - 1] != 0)
                    || (x + 1 < w && snapshot[y * w + x + 1] != 0)
                    || (y > 0 && snapshot[(y - 1) * w + x] != 0)
                    || (y + 1 < h && snapshot[(y + 1) * w + x] != 0);
                if hit {
                    mask[y * w + x] = 1;
                }
            }
        }
    }
}
