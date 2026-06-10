//! Human pose estimation with YOLOv8n-pose running on tract (pure Rust ONNX).
//!
//! The ~13 MB model is not embedded in the wasm binary; the page fetches it
//! on demand and hands the bytes to `init` once.

use std::cell::RefCell;
use tract_onnx::prelude::*;

const INPUT: usize = 640;
const ANCHORS: usize = 8400;
const KEYPOINTS: usize = 17;
const CONF_THRESHOLD: f32 = 0.35;
const IOU_THRESHOLD: f32 = 0.45;
/// Floats per detected person: score + box(4) + 17 × (x, y, conf).
pub const STRIDE: usize = 5 + KEYPOINTS * 3;

type Model = std::sync::Arc<TypedSimplePlan>;

thread_local! {
    static MODEL: RefCell<Option<Model>> = RefCell::new(None);
}

pub fn init(model_bytes: &[u8]) -> Result<(), String> {
    let model = tract_onnx::onnx()
        .model_for_read(&mut std::io::Cursor::new(model_bytes))
        .map_err(|e| format!("parse: {e}"))?
        .into_optimized()
        .map_err(|e| format!("optimize: {e}"))?
        .into_runnable()
        .map_err(|e| format!("plan: {e}"))?;
    MODEL.with(|m| *m.borrow_mut() = Some(model));
    Ok(())
}

pub fn is_ready() -> bool {
    MODEL.with(|m| m.borrow().is_some())
}

/// Returns detected persons as a flat array, `STRIDE` floats each:
/// [score, x, y, w, h, kpt0x, kpt0y, kpt0conf, ... kpt16conf, ...]
/// Box and keypoint coordinates are in source-image pixels.
pub fn detect(data: &[u8], w: usize, h: usize) -> Result<Vec<f32>, String> {
    // Letterbox into INPUT×INPUT, normalised to 0..1, NCHW.
    let scale = (INPUT as f32 / w as f32).min(INPUT as f32 / h as f32);
    let nw = (w as f32 * scale).round() as usize;
    let nh = (h as f32 * scale).round() as usize;
    let pad_x = (INPUT - nw) as f32 / 2.0;
    let pad_y = (INPUT - nh) as f32 / 2.0;

    let mut input = vec![114.0f32 / 255.0; 3 * INPUT * INPUT];
    for y in 0..nh {
        for x in 0..nw {
            // bilinear sample from the source image
            let sx = (x as f32 + 0.5) / scale - 0.5;
            let sy = (y as f32 + 0.5) / scale - 0.5;
            let x0 = sx.floor().max(0.0) as usize;
            let y0 = sy.floor().max(0.0) as usize;
            let x1 = (x0 + 1).min(w - 1);
            let y1 = (y0 + 1).min(h - 1);
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);
            let fy = (sy - y0 as f32).clamp(0.0, 1.0);
            let dx = x + pad_x as usize;
            let dy = y + pad_y as usize;
            for c in 0..3 {
                let p00 = data[(y0 * w + x0) * 4 + c] as f32;
                let p10 = data[(y0 * w + x1) * 4 + c] as f32;
                let p01 = data[(y1 * w + x0) * 4 + c] as f32;
                let p11 = data[(y1 * w + x1) * 4 + c] as f32;
                let v = p00 * (1.0 - fx) * (1.0 - fy)
                    + p10 * fx * (1.0 - fy)
                    + p01 * (1.0 - fx) * fy
                    + p11 * fx * fy;
                input[c * INPUT * INPUT + dy * INPUT + dx] = v / 255.0;
            }
        }
    }

    let tensor = tract_ndarray::Array4::from_shape_vec((1, 3, INPUT, INPUT), input)
        .map_err(|e| e.to_string())?;
    let result = MODEL.with(|m| -> Result<Vec<f32>, String> {
        let slot = m.borrow();
        let model = slot.as_ref().ok_or("pose model not initialised")?;
        let out = model
            .run(tvec!(Tensor::from(tensor).into()))
            .map_err(|e| format!("run: {e}"))?;
        Ok(out[0]
            .to_plain_array_view::<f32>()
            .map_err(|e: TractError| e.to_string())?
            .iter()
            .copied()
            .collect())
    })?;

    // Output is [1, 56, 8400]: cx, cy, w, h, conf, then 17 × (x, y, conf).
    let at = |c: usize, i: usize| result[c * ANCHORS + i];
    let mut dets: Vec<Vec<f32>> = Vec::new();
    for i in 0..ANCHORS {
        let conf = at(4, i);
        if conf < CONF_THRESHOLD {
            continue;
        }
        let unpad = |px: f32, py: f32| -> (f32, f32) {
            (
                ((px - pad_x) / scale).clamp(0.0, w as f32 - 1.0),
                ((py - pad_y) / scale).clamp(0.0, h as f32 - 1.0),
            )
        };
        let (cx, cy, bw, bh) = (at(0, i), at(1, i), at(2, i), at(3, i));
        let (x0, y0) = unpad(cx - bw / 2.0, cy - bh / 2.0);
        let (x1, y1) = unpad(cx + bw / 2.0, cy + bh / 2.0);
        let mut det = vec![conf, x0, y0, x1 - x0, y1 - y0];
        for k in 0..KEYPOINTS {
            let (kx, ky) = unpad(at(5 + k * 3, i), at(5 + k * 3 + 1, i));
            det.push(kx);
            det.push(ky);
            det.push(at(5 + k * 3 + 2, i));
        }
        dets.push(det);
    }

    // Non-maximum suppression on the boxes.
    dets.sort_by(|a, b| b[0].partial_cmp(&a[0]).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<Vec<f32>> = Vec::new();
    for det in dets {
        if keep.iter().all(|k| iou(&det[1..5], &k[1..5]) < IOU_THRESHOLD) {
            keep.push(det);
        }
    }
    Ok(keep.into_iter().flatten().collect())
}

fn iou(a: &[f32], b: &[f32]) -> f32 {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = (a[0] + a[2]).min(b[0] + b[2]);
    let y1 = (a[1] + a[3]).min(b[1] + b[3]);
    let inter = (x1 - x0).max(0.0) * (y1 - y0).max(0.0);
    let union = a[2] * a[3] + b[2] * b[3] - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}
