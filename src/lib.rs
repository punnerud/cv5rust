mod bgremove;
mod face;
mod filters;
mod inpaint;

use wasm_bindgen::prelude::*;

fn dims(data: &[u8], w: u32, h: u32) -> Option<(usize, usize)> {
    let (w, h) = (w as usize, h as usize);
    if w == 0 || h == 0 || data.len() < w * h * 4 {
        None
    } else {
        Some((w, h))
    }
}

#[wasm_bindgen]
pub fn grayscale(mut data: Vec<u8>, _w: u32, _h: u32) -> Vec<u8> {
    filters::grayscale(&mut data);
    data
}

#[wasm_bindgen]
pub fn invert(mut data: Vec<u8>, _w: u32, _h: u32) -> Vec<u8> {
    filters::invert(&mut data);
    data
}

#[wasm_bindgen]
pub fn sepia(mut data: Vec<u8>, _w: u32, _h: u32) -> Vec<u8> {
    filters::sepia(&mut data);
    data
}

#[wasm_bindgen]
pub fn adjust(mut data: Vec<u8>, _w: u32, _h: u32, brightness: f32, contrast: f32, saturation: f32) -> Vec<u8> {
    filters::adjust(&mut data, brightness, contrast, saturation);
    data
}

#[wasm_bindgen]
pub fn blur(mut data: Vec<u8>, w: u32, h: u32, radius: u32) -> Vec<u8> {
    if let Some((w, h)) = dims(&data, w, h) {
        // Two passes of box blur approximate a gaussian.
        filters::box_blur(&mut data, w, h, radius as usize);
        filters::box_blur(&mut data, w, h, radius as usize);
    }
    data
}

#[wasm_bindgen]
pub fn sharpen(mut data: Vec<u8>, w: u32, h: u32, amount: f32) -> Vec<u8> {
    if let Some((w, h)) = dims(&data, w, h) {
        filters::sharpen(&mut data, w, h, amount);
    }
    data
}

#[wasm_bindgen]
pub fn edges(mut data: Vec<u8>, w: u32, h: u32) -> Vec<u8> {
    if let Some((w, h)) = dims(&data, w, h) {
        filters::sobel_edges(&mut data, w, h);
    }
    data
}

#[wasm_bindgen]
pub fn pixelate(mut data: Vec<u8>, w: u32, h: u32, block: u32) -> Vec<u8> {
    if let Some((w, h)) = dims(&data, w, h) {
        filters::pixelate(&mut data, w, h, block as usize);
    }
    data
}

/// Fill the masked region (`mask`: 1 byte per pixel, non-zero = fill).
#[wasm_bindgen]
pub fn inpaint(mut data: Vec<u8>, w: u32, h: u32, mask: Vec<u8>) -> Vec<u8> {
    if let Some((w, h)) = dims(&data, w, h) {
        if mask.len() >= w * h {
            inpaint::inpaint(&mut data, w, h, &mask);
        }
    }
    data
}

/// Click-to-erase: flood-select the object under (x, y) and inpaint it away.
#[wasm_bindgen]
pub fn erase_object(mut data: Vec<u8>, w: u32, h: u32, x: u32, y: u32, tolerance: f32) -> Vec<u8> {
    if let Some((w, h)) = dims(&data, w, h) {
        let mask = inpaint::flood_select(&data, w, h, x as usize, y as usize, tolerance, 2);
        inpaint::inpaint(&mut data, w, h, &mask);
    }
    data
}

/// Returns the flood-selection mask without applying it (for previews).
#[wasm_bindgen]
pub fn flood_mask(data: Vec<u8>, w: u32, h: u32, x: u32, y: u32, tolerance: f32) -> Vec<u8> {
    match dims(&data, w, h) {
        Some((w, h)) => inpaint::flood_select(&data, w, h, x as usize, y as usize, tolerance, 2),
        None => Vec::new(),
    }
}

/// Detect faces; returns flat boxes [x, y, w, h, ...].
#[wasm_bindgen]
pub fn detect_faces(data: Vec<u8>, w: u32, h: u32) -> Vec<i32> {
    match dims(&data, w, h) {
        Some((w, h)) => face::detect_faces(&data, w, h),
        None => Vec::new(),
    }
}

/// Make the background transparent. `tolerance` ~10..80, `feather` in pixels.
#[wasm_bindgen]
pub fn remove_background(mut data: Vec<u8>, w: u32, h: u32, tolerance: f32, feather: u32) -> Vec<u8> {
    if let Some((w, h)) = dims(&data, w, h) {
        bgremove::remove_background(&mut data, w, h, tolerance, feather as usize);
    }
    data
}
