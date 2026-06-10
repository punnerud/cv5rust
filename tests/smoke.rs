//! Native smoke tests for the image pipeline (run with `cargo test`).

fn gradient_image(w: usize, h: usize) -> Vec<u8> {
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            data[i] = (x * 255 / w) as u8;
            data[i + 1] = (y * 255 / h) as u8;
            data[i + 2] = 128;
            data[i + 3] = 255;
        }
    }
    data
}

#[test]
fn filters_run_without_panicking() {
    let (w, h) = (64u32, 48u32);
    let img = gradient_image(w as usize, h as usize);
    for out in [
        cv5rust::grayscale(img.clone(), w, h),
        cv5rust::invert(img.clone(), w, h),
        cv5rust::sepia(img.clone(), w, h),
        cv5rust::adjust(img.clone(), w, h, 10.0, 10.0, 10.0),
        cv5rust::blur(img.clone(), w, h, 3),
        cv5rust::sharpen(img.clone(), w, h, 0.8),
        cv5rust::edges(img.clone(), w, h),
        cv5rust::pixelate(img.clone(), w, h, 8),
    ] {
        assert_eq!(out.len(), img.len());
    }
}

#[test]
fn inpaint_fills_masked_region() {
    let (w, h) = (64usize, 64usize);
    let mut img = gradient_image(w, h);
    // poke a hole with a garbage colour
    let mut mask = vec![0u8; w * h];
    for y in 20..40 {
        for x in 20..40 {
            mask[y * w + x] = 1;
            let i = (y * w + x) * 4;
            img[i] = 0;
            img[i + 1] = 255;
            img[i + 2] = 0;
        }
    }
    let out = cv5rust::inpaint(img, w as u32, h as u32, mask);
    // centre of the hole should no longer be pure green
    let i = (30 * w + 30) * 4;
    assert!(out[i + 1] < 250, "hole was not filled: g={}", out[i + 1]);
    assert!(out[i] > 20, "hole was not filled: r={}", out[i]);
}

#[test]
fn erase_object_removes_blob() {
    let (w, h) = (64usize, 64usize);
    let mut img = vec![200u8; w * h * 4]; // light grey
    for i in 0..w * h {
        img[i * 4 + 3] = 255;
    }
    // dark blob in the middle
    for y in 25..38 {
        for x in 25..38 {
            let i = (y * w + x) * 4;
            img[i] = 10;
            img[i + 1] = 10;
            img[i + 2] = 10;
        }
    }
    let out = cv5rust::erase_object(img, w as u32, h as u32, 30, 30, 30.0);
    let i = (30 * w + 30) * 4;
    assert!(out[i] > 150, "blob not erased: r={}", out[i]);
}

#[test]
fn background_removal_makes_border_transparent() {
    let (w, h) = (64usize, 64usize);
    let mut img = vec![240u8; w * h * 4]; // near-white bg
    for i in 0..w * h {
        img[i * 4 + 3] = 255;
    }
    // solid red square as foreground
    for y in 20..44 {
        for x in 20..44 {
            let i = (y * w + x) * 4;
            img[i] = 220;
            img[i + 1] = 30;
            img[i + 2] = 30;
        }
    }
    let out = cv5rust::remove_background(img, w as u32, h as u32, 30.0, 1);
    let corner = 4 * (2 * w + 2);
    let center = 4 * (32 * w + 32);
    assert!(out[corner + 3] < 60, "border still opaque: a={}", out[corner + 3]);
    assert!(out[center + 3] > 200, "foreground lost: a={}", out[center + 3]);
}

#[test]
fn face_detection_runs_on_blank_image() {
    let img = gradient_image(80, 80);
    let boxes = cv5rust::detect_faces(img, 80, 80);
    assert_eq!(boxes.len() % 4, 0);
}
