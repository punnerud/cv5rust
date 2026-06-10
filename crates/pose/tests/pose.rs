//! Native tests for pose detection. Skipped if the ONNX model is missing.

use std::path::Path;

const STRIDE: usize = 5 + 17 * 3;

fn model_path() -> Option<std::path::PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/models/yolov8n-pose.onnx");
    p.exists().then_some(p)
}

#[test]
fn pose_pipeline_runs() {
    let Some(model) = model_path() else {
        eprintln!("model missing, skipping");
        return;
    };
    let bytes = std::fs::read(model).unwrap();
    cv5rust_pose::init_pose(bytes).expect("model should load");
    assert!(cv5rust_pose::pose_ready());

    // Synthetic gradient: must run cleanly and find nothing person-shaped.
    let (w, h) = (320u32, 240u32);
    let mut img = vec![60u8; (w * h * 4) as usize];
    for px in img.chunks_exact_mut(4) {
        px[3] = 255;
    }
    let out = cv5rust_pose::detect_pose(img, w, h).expect("inference should run");
    assert_eq!(out.len() % STRIDE, 0);
}

#[test]
fn pose_detects_people_in_real_photo() {
    let Some(model) = model_path() else {
        eprintln!("model missing, skipping");
        return;
    };
    let photo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/bus.jpg");
    if !photo.exists() {
        eprintln!("test photo missing, skipping");
        return;
    }
    let bytes = std::fs::read(model).unwrap();
    cv5rust_pose::init_pose(bytes).expect("model should load");

    let img = image::open(photo).unwrap().to_rgba8();
    let (w, h) = (img.width(), img.height());
    let out = cv5rust_pose::detect_pose(img.into_raw(), w, h).expect("inference should run");
    let persons = out.len() / STRIDE;
    assert!(persons >= 2, "expected >= 2 people in bus.jpg, got {persons}");

    // Keypoints must land inside the image.
    for p in out.chunks_exact(STRIDE) {
        assert!(p[0] >= 0.35, "score below threshold: {}", p[0]);
        for k in 0..17 {
            let (kx, ky) = (p[5 + k * 3], p[5 + k * 3 + 1]);
            assert!(kx >= 0.0 && kx < w as f32, "kx out of range: {kx}");
            assert!(ky >= 0.0 && ky < h as f32, "ky out of range: {ky}");
        }
    }
    println!("detected {persons} people");
}
