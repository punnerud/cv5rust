// Detection worker: runs face/pose WASM off the main thread so the
// video preview and UI stay smooth. Modules are loaded on first use.

let faceMod = null;
let poseMod = null;

async function ensureFace() {
  if (!faceMod) {
    const mod = await import("./pkg/cv5rust.js");
    await mod.default();
    faceMod = mod;
  }
  return faceMod;
}

async function ensurePose() {
  if (!poseMod) {
    self.postMessage({ type: "progress", text: "Downloading pose module (~14 MB)…" });
    const mod = await import("./pkg-pose/cv5rust_pose.js");
    await mod.default();
    const resp = await fetch("models/yolov8n-pose.onnx");
    if (!resp.ok) throw new Error(`model fetch failed: HTTP ${resp.status}`);
    const total = +resp.headers.get("Content-Length") || 0;
    const reader = resp.body.getReader();
    const chunks = [];
    let got = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      chunks.push(value);
      got += value.length;
      const mb = (got / 1048576).toFixed(1);
      self.postMessage({
        type: "progress",
        text: `Downloading pose model… ${mb}${total ? ` / ${(total / 1048576).toFixed(1)}` : ""} MB`,
      });
    }
    const bytes = new Uint8Array(got);
    let off = 0;
    for (const c of chunks) {
      bytes.set(c, off);
      off += c.length;
    }
    self.postMessage({ type: "progress", text: "Preparing pose model…" });
    mod.init_pose(bytes);
    poseMod = mod;
  }
  return poseMod;
}

self.onmessage = async (e) => {
  const { type, seq, buf, w, h } = e.data;
  try {
    if (type === "detect-face") {
      const mod = await ensureFace();
      const t0 = performance.now();
      const boxes = mod.detect_faces(new Uint8Array(buf), w, h);
      self.postMessage({ type: "faces", seq, boxes, w, h, ms: performance.now() - t0 });
    } else if (type === "detect-pose") {
      const mod = await ensurePose();
      const t0 = performance.now();
      const persons = mod.detect_pose(new Uint8Array(buf), w, h);
      self.postMessage({ type: "pose", seq, persons, w, h, ms: performance.now() - t0 });
    }
  } catch (err) {
    self.postMessage({ type: "error", seq, error: String(err) });
  }
};
