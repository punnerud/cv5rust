//! Background removal for images with a reasonably uniform background.
//!
//! Strategy: sample the border ring, cluster its colours with k-means,
//! then flood-fill from the border through pixels that are close to any
//! background cluster. The resulting mask is feathered into the alpha
//! channel so edges stay soft.

const K: usize = 4;
const KMEANS_ITER: usize = 12;
const MAX_SAMPLES: usize = 4000;

pub fn remove_background(data: &mut [u8], w: usize, h: usize, tolerance: f32, feather: usize) {
    if w < 4 || h < 4 {
        return;
    }
    let ring = (w.min(h) / 100).max(2);

    // 1. Sample border colours.
    let mut samples: Vec<[f32; 3]> = Vec::new();
    let push = |x: usize, y: usize, samples: &mut Vec<[f32; 3]>| {
        let i = (y * w + x) * 4;
        samples.push([data[i] as f32, data[i + 1] as f32, data[i + 2] as f32]);
    };
    for y in 0..h {
        for x in 0..w {
            if x < ring || x >= w - ring || y < ring || y >= h - ring {
                push(x, y, &mut samples);
            }
        }
    }
    if samples.len() > MAX_SAMPLES {
        let step = samples.len() / MAX_SAMPLES;
        samples = samples.into_iter().step_by(step.max(1)).collect();
    }

    // 2. K-means over the border samples.
    let centers = kmeans(&samples);

    // 3. Flood fill from the border through background-coloured pixels.
    let tol2 = tolerance * tolerance * 3.0;
    let close = |i: usize| -> bool {
        let px = [
            data[i * 4] as f32,
            data[i * 4 + 1] as f32,
            data[i * 4 + 2] as f32,
        ];
        centers.iter().any(|c| dist2(c, &px) <= tol2)
    };
    let mut bg = vec![0u8; w * h];
    let mut queue: Vec<usize> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if (x == 0 || x == w - 1 || y == 0 || y == h - 1) && close(y * w + x) {
                bg[y * w + x] = 1;
                queue.push(y * w + x);
            }
        }
    }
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
            if bg[ni] == 0 && close(ni) {
                bg[ni] = 1;
                queue.push(ni);
            }
        }
    }

    // 4. Feathered alpha: blur the hard mask.
    let mut alpha: Vec<f32> = bg.iter().map(|&b| if b != 0 { 0.0 } else { 255.0 }).collect();
    for _ in 0..feather.max(1) {
        alpha = blur_mask(&alpha, w, h);
    }
    for (i, px) in data.chunks_exact_mut(4).enumerate() {
        let a = alpha[i].max(0.0).min(255.0) as u8;
        px[3] = px[3].min(a);
    }
}

fn blur_mask(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0f32;
            let mut n = 0f32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        sum += src[ny as usize * w + nx as usize];
                        n += 1.0;
                    }
                }
            }
            out[y * w + x] = sum / n;
        }
    }
    out
}

fn dist2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    (0..3).map(|c| (a[c] - b[c]) * (a[c] - b[c])).sum()
}

fn kmeans(samples: &[[f32; 3]]) -> Vec<[f32; 3]> {
    if samples.is_empty() {
        return vec![[255.0; 3]];
    }
    // Deterministic init: spread starting points across the sample list.
    let k = K.min(samples.len());
    let mut centers: Vec<[f32; 3]> = (0..k)
        .map(|i| samples[i * samples.len() / k])
        .collect();
    let mut assign = vec![0usize; samples.len()];
    for _ in 0..KMEANS_ITER {
        for (si, s) in samples.iter().enumerate() {
            let mut best = 0;
            let mut best_d = f32::MAX;
            for (ci, c) in centers.iter().enumerate() {
                let d = dist2(s, c);
                if d < best_d {
                    best_d = d;
                    best = ci;
                }
            }
            assign[si] = best;
        }
        let mut sums = vec![[0f32; 3]; k];
        let mut counts = vec![0f32; k];
        for (si, s) in samples.iter().enumerate() {
            let a = assign[si];
            counts[a] += 1.0;
            for c in 0..3 {
                sums[a][c] += s[c];
            }
        }
        for ci in 0..k {
            if counts[ci] > 0.0 {
                for c in 0..3 {
                    centers[ci][c] = sums[ci][c] / counts[ci];
                }
            }
        }
    }
    centers
}
