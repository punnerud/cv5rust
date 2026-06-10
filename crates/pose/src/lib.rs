//! Lazy-loaded WASM module for pose estimation.
//!
//! Kept separate from the main cv5rust module because tract adds ~14 MB of
//! WASM; the page only fetches this module (and the ONNX model) when the
//! user actually asks for pose detection.

mod pose;

use wasm_bindgen::prelude::*;

/// Load the YOLOv8-pose ONNX model (bytes fetched by the page on demand).
#[wasm_bindgen]
pub fn init_pose(model_bytes: Vec<u8>) -> Result<(), JsValue> {
    pose::init(&model_bytes).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn pose_ready() -> bool {
    pose::is_ready()
}

/// Detect human poses. Returns persons as flat f32 groups of
/// [score, x, y, w, h, 17 × (kx, ky, kconf)].
#[wasm_bindgen]
pub fn detect_pose(data: Vec<u8>, w: u32, h: u32) -> Result<Vec<f32>, JsValue> {
    let (w, h) = (w as usize, h as usize);
    if w == 0 || h == 0 || data.len() < w * h * 4 {
        return Ok(Vec::new());
    }
    pose::detect(&data, w, h).map_err(|e| JsValue::from_str(&e))
}
