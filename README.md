# 🦀 cv5rust

**Computer vision in your browser — written in Rust, compiled to WebAssembly.**

**Live demo: <https://punnerud.github.io/cv5rust/>**

All processing happens locally in your browser. No uploads, no servers, no tracking.

## Features

- **Load images any way you like** — drag & drop, paste from clipboard, file picker, or webcam (with live WASM filters and frame capture)
- **Live face & pose detection on the webcam** — toggle on/off per detector; inference runs in a Web Worker so the preview never stutters
- **Magic eraser** — click an object to remove it (colour flood-select + multi-scale diffusion inpainting)
- **Inpaint brush** — paint over anything you want gone, then fill it in
- **Background removal** — k-means colour model of the border + flood fill + feathered alpha; download the result as transparent PNG
- **Face detection** — SeetaFace cascade via [rustface](https://github.com/atomashpolskiy/rustface), running entirely in WASM
- **Pose detection** — YOLOv8n-pose on the [tract](https://github.com/sonos/tract) ONNX runtime in WASM; the ~14 MB module and ~13 MB model are lazy-loaded from GitHub Pages the first time you use it
- **Filters & adjustments** — grayscale, sepia, invert, Sobel edge detection, blur, sharpen, pixelate, brightness/contrast/saturation
- **Undo, reset and PNG export**

## How it works

The image pipeline is plain Rust (`src/`), exposed to JavaScript with
[wasm-bindgen](https://rustwasm.github.io/wasm-bindgen/) and built with
[wasm-pack](https://rustwasm.github.io/wasm-pack/). The web page (`docs/`)
passes `ImageData` pixel buffers into WASM and draws the returned buffer back
onto a `<canvas>`.

| Module | What it does |
|---|---|
| `src/filters.rs` | Per-pixel filters, separable box blur, Sobel edges, pixelate |
| `src/inpaint.rs` | Multi-scale diffusion inpainting, flood selection, dilation |
| `src/bgremove.rs` | Border k-means + flood fill + feathered alpha matte |
| `src/face.rs` | SeetaFace frontal-face cascade (model embedded in the binary) |
| `crates/pose/` | Separate lazy-loaded WASM module: YOLOv8n-pose on tract (letterbox + inference + NMS) |
| `docs/worker.js` | Web Worker hosting the detection WASM so face/pose never block the UI thread |

## Build locally

```bash
cargo install wasm-pack   # if you don't have it
wasm-pack build --target web --release --out-dir docs/pkg
wasm-pack build crates/pose --target web --release --out-dir ../../docs/pkg-pose
cd docs && python3 -m http.server 8080
# open http://localhost:8080
```

The pose model was exported with `yolo export model=yolov8n-pose.pt format=onnx opset=12`
(ultralytics) and lives in `docs/models/`.

## Roadmap

- Smarter background matting for busy backgrounds
- Move the editing ops (inpaint, background removal) into the worker too

## License

The code is MIT. The bundled SeetaFace detection model comes from
[rustface](https://github.com/atomashpolskiy/rustface) (BSD-2-Clause), and the
YOLOv8n-pose model weights come from
[Ultralytics](https://github.com/ultralytics/ultralytics) (AGPL-3.0).
