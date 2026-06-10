//! Face detection via the SeetaFace cascade (rustface), pure Rust.

use crate::filters::luma;
use rustface::{create_detector_with_model, read_model, Detector, ImageData};
use std::cell::RefCell;

static MODEL_BYTES: &[u8] = include_bytes!("seeta_fd_frontal_v1.0.bin");

thread_local! {
    static DETECTOR: RefCell<Option<Box<dyn Detector>>> = RefCell::new(None);
}

/// Returns flat boxes: [x, y, w, h, x, y, w, h, ...]
pub fn detect_faces(data: &[u8], w: usize, h: usize) -> Vec<i32> {
    let gray: Vec<u8> = data
        .chunks_exact(4)
        .map(|px| luma(px[0], px[1], px[2]))
        .collect();
    DETECTOR.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let model = match read_model(MODEL_BYTES) {
                Ok(m) => m,
                Err(_) => return Vec::new(),
            };
            let mut det = create_detector_with_model(model);
            det.set_min_face_size(20);
            det.set_score_thresh(2.0);
            det.set_pyramid_scale_factor(0.8);
            det.set_slide_window_step(4, 4);
            *slot = Some(det);
        }
        let image = ImageData::new(&gray, w as u32, h as u32);
        slot.as_mut()
            .unwrap()
            .detect(&image)
            .iter()
            .flat_map(|f| {
                let b = f.bbox();
                [b.x(), b.y(), b.width() as i32, b.height() as i32]
            })
            .collect()
    })
}
