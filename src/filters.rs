//! Pixel filters operating on RGBA buffers.

pub fn grayscale(data: &mut [u8]) {
    for px in data.chunks_exact_mut(4) {
        let l = luma(px[0], px[1], px[2]);
        px[0] = l;
        px[1] = l;
        px[2] = l;
    }
}

pub fn invert(data: &mut [u8]) {
    for px in data.chunks_exact_mut(4) {
        px[0] = 255 - px[0];
        px[1] = 255 - px[1];
        px[2] = 255 - px[2];
    }
}

pub fn sepia(data: &mut [u8]) {
    for px in data.chunks_exact_mut(4) {
        let (r, g, b) = (px[0] as f32, px[1] as f32, px[2] as f32);
        px[0] = clamp_u8(0.393 * r + 0.769 * g + 0.189 * b);
        px[1] = clamp_u8(0.349 * r + 0.686 * g + 0.168 * b);
        px[2] = clamp_u8(0.272 * r + 0.534 * g + 0.131 * b);
    }
}

/// Brightness in [-100, 100], contrast in [-100, 100], saturation in [-100, 100].
pub fn adjust(data: &mut [u8], brightness: f32, contrast: f32, saturation: f32) {
    let b = brightness * 1.27;
    let c = (contrast + 100.0) / 100.0;
    let c = c * c;
    let s = (saturation + 100.0) / 100.0;
    for px in data.chunks_exact_mut(4) {
        let l = luma(px[0], px[1], px[2]) as f32;
        for i in 0..3 {
            let mut v = px[i] as f32;
            v = l + (v - l) * s; // saturation around luma
            v = (v - 128.0) * c + 128.0 + b; // contrast + brightness
            px[i] = clamp_u8(v);
        }
    }
}

/// Separable box blur, `radius` passes approximate a gaussian when repeated.
pub fn box_blur(data: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = data.to_vec();
    blur_pass(data, &mut tmp, w, h, radius, true);
    blur_pass(&tmp, data, w, h, radius, false);
}

fn blur_pass(src: &[u8], dst: &mut [u8], w: usize, h: usize, radius: usize, horizontal: bool) {
    let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
    let idx = |o: usize, i: usize| -> usize {
        if horizontal {
            (o * w + i) * 4
        } else {
            (i * w + o) * 4
        }
    };
    for o in 0..outer {
        let mut sums = [0u32; 4];
        let win = (2 * radius + 1) as u32;
        for i in 0..inner.min(radius + 1) {
            for c in 0..4 {
                sums[c] += src[idx(o, i) + c] as u32;
            }
        }
        // pad with edge pixels
        for c in 0..4 {
            sums[c] += src[idx(o, 0) + c] as u32 * radius as u32;
            if inner <= radius + 1 {
                sums[c] += src[idx(o, inner - 1) + c] as u32 * (radius + 1 - inner) as u32;
            }
        }
        for i in 0..inner {
            for c in 0..4 {
                dst[idx(o, i) + c] = (sums[c] / win) as u8;
            }
            let add = (i + radius + 1).min(inner - 1);
            let sub = i.saturating_sub(radius);
            for c in 0..4 {
                sums[c] += src[idx(o, add) + c] as u32;
                sums[c] -= src[idx(o, sub) + c] as u32;
            }
        }
    }
}

pub fn sharpen(data: &mut [u8], w: usize, h: usize, amount: f32) {
    let blurred = {
        let mut b = data.to_vec();
        box_blur(&mut b, w, h, 1);
        b
    };
    for (px, bl) in data.chunks_exact_mut(4).zip(blurred.chunks_exact(4)) {
        for i in 0..3 {
            let v = px[i] as f32 + amount * (px[i] as f32 - bl[i] as f32);
            px[i] = clamp_u8(v);
        }
    }
}

pub fn sobel_edges(data: &mut [u8], w: usize, h: usize) {
    let gray: Vec<f32> = data
        .chunks_exact(4)
        .map(|px| luma(px[0], px[1], px[2]) as f32)
        .collect();
    let at = |x: isize, y: isize| -> f32 {
        let x = x.clamp(0, w as isize - 1) as usize;
        let y = y.clamp(0, h as isize - 1) as usize;
        gray[y * w + x]
    };
    for y in 0..h as isize {
        for x in 0..w as isize {
            let gx = -at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1)
                + at(x + 1, y - 1)
                + 2.0 * at(x + 1, y)
                + at(x + 1, y + 1);
            let gy = -at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1)
                + at(x - 1, y + 1)
                + 2.0 * at(x, y + 1)
                + at(x + 1, y + 1);
            let m = clamp_u8((gx * gx + gy * gy).sqrt());
            let i = (y as usize * w + x as usize) * 4;
            data[i] = m;
            data[i + 1] = m;
            data[i + 2] = m;
            data[i + 3] = 255;
        }
    }
}

pub fn pixelate(data: &mut [u8], w: usize, h: usize, block: usize) {
    let block = block.max(2);
    for by in (0..h).step_by(block) {
        for bx in (0..w).step_by(block) {
            let mut sums = [0u32; 4];
            let mut n = 0u32;
            for y in by..(by + block).min(h) {
                for x in bx..(bx + block).min(w) {
                    let i = (y * w + x) * 4;
                    for c in 0..4 {
                        sums[c] += data[i + c] as u32;
                    }
                    n += 1;
                }
            }
            let avg: Vec<u8> = sums.iter().map(|s| (s / n) as u8).collect();
            for y in by..(by + block).min(h) {
                for x in bx..(bx + block).min(w) {
                    let i = (y * w + x) * 4;
                    data[i..i + 4].copy_from_slice(&avg);
                }
            }
        }
    }
}

#[inline]
pub fn luma(r: u8, g: u8, b: u8) -> u8 {
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) as u8
}

#[inline]
pub fn clamp_u8(v: f32) -> u8 {
    v.max(0.0).min(255.0) as u8
}
