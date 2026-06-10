import init, {
  grayscale, invert, sepia, adjust, blur, sharpen, edges, pixelate,
  inpaint, erase_object, remove_background,
} from "./pkg/cv5rust.js";

const MAX_DIM = 1600;
const HISTORY_LIMIT = 12;

const $ = (id) => document.getElementById(id);
const canvas = $("canvas");
const overlay = $("overlay");
const ctx = canvas.getContext("2d", { willReadFrequently: true });
const octx = overlay.getContext("2d");
const video = $("video");
const stack = $("canvas-stack");
const placeholder = $("placeholder");
const status = $("status");

const state = {
  ready: false,
  hasImage: false,
  original: null,        // ImageData of the loaded image
  history: [],
  mode: "none",          // none | erase | brush
  maskCanvas: document.createElement("canvas"),
  maskDirty: false,
  stream: null,
  liveRaf: 0,
  painting: false,
  lastPt: null,
};
const mctx = state.maskCanvas.getContext("2d", { willReadFrequently: true });

// ---------- status / timing ----------

function setStatus(text, busy = false) {
  status.textContent = text;
  status.classList.toggle("busy", busy);
}

// Run a synchronous WASM op without freezing the status text update.
function run(name, fn) {
  setStatus(`${name}…`, true);
  setTimeout(() => {
    const t0 = performance.now();
    try {
      fn();
      const ms = (performance.now() - t0).toFixed(0);
      setStatus(`${name} · ${ms} ms in Rust/WASM`);
    } catch (e) {
      console.error(e);
      setStatus(`${name} failed: ${e}`);
    }
  }, 20);
}

// ---------- image state ----------

function getPixels() {
  return ctx.getImageData(0, 0, canvas.width, canvas.height);
}

function putPixels(bytes) {
  const img = new ImageData(new Uint8ClampedArray(bytes), canvas.width, canvas.height);
  ctx.putImageData(img, 0, 0);
}

function pushHistory() {
  state.history.push(getPixels());
  if (state.history.length > HISTORY_LIMIT) state.history.shift();
  $("btn-undo").disabled = false;
}

function applyWasm(name, fn) {
  if (!state.hasImage || !state.ready) return;
  clearOverlay();
  pushHistory();
  run(name, () => {
    const img = getPixels();
    const out = fn(new Uint8Array(img.data.buffer.slice(0)), canvas.width, canvas.height);
    putPixels(out);
  });
}

function loadImageSource(source, w, h) {
  stopWebcam();
  let sw = w, sh = h;
  const scale = Math.min(1, MAX_DIM / Math.max(sw, sh));
  sw = Math.round(sw * scale);
  sh = Math.round(sh * scale);
  canvas.width = sw;
  canvas.height = sh;
  overlay.width = sw;
  overlay.height = sh;
  state.maskCanvas.width = sw;
  state.maskCanvas.height = sh;
  ctx.clearRect(0, 0, sw, sh);
  ctx.drawImage(source, 0, 0, sw, sh);
  state.original = getPixels();
  state.history = [];
  state.hasImage = true;
  state.maskDirty = false;
  clearOverlay();
  $("btn-undo").disabled = true;
  stack.hidden = false;
  placeholder.hidden = true;
  setStatus(`Loaded ${sw}×${sh}${scale < 1 ? " (downscaled for speed)" : ""}`);
}

function loadFile(file) {
  if (!file) {
    setStatus("No file received — try a JPEG or PNG");
    return;
  }
  if (!file.type.startsWith("image/")) {
    setStatus(`"${file.name}" is not an image file`);
    return;
  }
  setStatus(`Loading ${file.name}…`, true);
  const url = URL.createObjectURL(file);
  const img = new Image();
  img.onload = () => {
    loadImageSource(img, img.naturalWidth, img.naturalHeight);
    URL.revokeObjectURL(url);
  };
  img.onerror = () => {
    URL.revokeObjectURL(url);
    setStatus(`Could not decode "${file.name}" — your browser may not support this format (e.g. HEIC). Try JPEG or PNG.`);
  };
  img.src = url;
}

// ---------- overlay / mask ----------

function clearOverlay() {
  octx.clearRect(0, 0, overlay.width, overlay.height);
  mctx.clearRect(0, 0, state.maskCanvas.width, state.maskCanvas.height);
  state.maskDirty = false;
}

function drawMaskOverlay() {
  octx.clearRect(0, 0, overlay.width, overlay.height);
  octx.globalAlpha = 0.45;
  octx.drawImage(state.maskCanvas, 0, 0);
  octx.globalAlpha = 1;
}

function canvasPoint(ev) {
  const rect = canvas.getBoundingClientRect();
  const cx = (ev.touches ? ev.touches[0].clientX : ev.clientX) - rect.left;
  const cy = (ev.touches ? ev.touches[0].clientY : ev.clientY) - rect.top;
  return {
    x: Math.round(cx * (canvas.width / rect.width)),
    y: Math.round(cy * (canvas.height / rect.height)),
  };
}

function brushStroke(from, to) {
  const size = +$("brush-size").value;
  mctx.strokeStyle = "#ff2d2d";
  mctx.fillStyle = "#ff2d2d";
  mctx.lineWidth = size;
  mctx.lineCap = "round";
  mctx.lineJoin = "round";
  mctx.beginPath();
  mctx.moveTo(from.x, from.y);
  mctx.lineTo(to.x, to.y);
  mctx.stroke();
  state.maskDirty = true;
  drawMaskOverlay();
}

function maskBytes() {
  const d = mctx.getImageData(0, 0, state.maskCanvas.width, state.maskCanvas.height).data;
  const m = new Uint8Array(state.maskCanvas.width * state.maskCanvas.height);
  for (let i = 0; i < m.length; i++) m[i] = d[i * 4 + 3] > 32 ? 1 : 0;
  return m;
}

// ---------- pointer interaction ----------

function onPointerDown(ev) {
  if (!state.hasImage) return;
  const pt = canvasPoint(ev);
  if (state.mode === "erase") {
    ev.preventDefault();
    const tol = +$("erase-tol").value;
    clearOverlay();
    pushHistory();
    run("Magic eraser", () => {
      const img = getPixels();
      const out = erase_object(new Uint8Array(img.data.buffer.slice(0)),
        canvas.width, canvas.height, pt.x, pt.y, tol);
      putPixels(out);
    });
  } else if (state.mode === "brush") {
    ev.preventDefault();
    state.painting = true;
    state.lastPt = pt;
    brushStroke(pt, pt);
  }
}

function onPointerMove(ev) {
  if (!state.painting || state.mode !== "brush") return;
  ev.preventDefault();
  const pt = canvasPoint(ev);
  brushStroke(state.lastPt, pt);
  state.lastPt = pt;
}

function onPointerUp() {
  state.painting = false;
  state.lastPt = null;
}

canvas.addEventListener("mousedown", onPointerDown);
window.addEventListener("mousemove", onPointerMove);
window.addEventListener("mouseup", onPointerUp);
canvas.addEventListener("touchstart", onPointerDown, { passive: false });
canvas.addEventListener("touchmove", onPointerMove, { passive: false });
window.addEventListener("touchend", onPointerUp);

// ---------- modes ----------

document.querySelectorAll(".mode-btn").forEach((btn) => {
  btn.addEventListener("click", () => {
    document.querySelectorAll(".mode-btn").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    state.mode = btn.dataset.mode;
    $("opts-erase").hidden = state.mode !== "erase";
    $("opts-brush").hidden = state.mode !== "brush";
    canvas.style.cursor = state.mode === "none" ? "default" : "crosshair";
    if (state.mode !== "brush") clearOverlay();
  });
});

// ---------- buttons: load ----------

$("btn-file").addEventListener("click", () => $("file-input").click());
$("btn-ph-file").addEventListener("click", () => $("file-input").click());
$("btn-ph-cam").addEventListener("click", () => $("btn-webcam").click());
$("btn-ph-sample").addEventListener("click", () => $("btn-sample").click());
$("file-input").addEventListener("change", (e) => {
  loadFile(e.target.files[0]);
  e.target.value = ""; // allow re-selecting the same file later
});

$("btn-sample").addEventListener("click", () => {
  const c = document.createElement("canvas");
  c.width = 900;
  c.height = 620;
  const g = c.getContext("2d");
  // light, fairly uniform background (good for the bg-removal demo)
  const bg = g.createLinearGradient(0, 0, 0, c.height);
  bg.addColorStop(0, "#dfe6ee");
  bg.addColorStop(1, "#cdd6e2");
  g.fillStyle = bg;
  g.fillRect(0, 0, c.width, c.height);
  // shapes to play with
  g.fillStyle = "#f74c00";
  g.beginPath(); g.arc(260, 260, 110, 0, 7); g.fill();
  g.fillStyle = "#2563eb";
  g.fillRect(450, 150, 200, 200);
  g.fillStyle = "#16a34a";
  g.beginPath();
  g.moveTo(620, 520); g.lineTo(760, 290); g.lineTo(870, 520); g.closePath(); g.fill();
  g.fillStyle = "#111827";
  g.font = "bold 44px sans-serif";
  g.fillText("cv5rust", 120, 520);
  g.fillStyle = "#7c3aed";
  g.beginPath(); g.arc(700, 120, 48, 0, 7); g.fill();
  loadImageSource(c, c.width, c.height);
  setStatus("Sample loaded — try the magic eraser on a shape, or remove the background");
});

// drag & drop + paste
["dragenter", "dragover"].forEach((t) =>
  window.addEventListener(t, (e) => {
    e.preventDefault();
    document.body.classList.add("dragging");
  })
);
["dragleave", "drop"].forEach((t) =>
  window.addEventListener(t, (e) => {
    e.preventDefault();
    if (t === "dragleave" && e.relatedTarget) return;
    document.body.classList.remove("dragging");
    if (t === "drop") loadFile(e.dataTransfer.files[0]);
  })
);
window.addEventListener("paste", (e) => {
  for (const item of e.clipboardData?.items ?? []) {
    if (item.type.startsWith("image/")) loadFile(item.getAsFile());
  }
});

// ---------- live detection while the webcam runs ----------

const liveBusy = { face: false, pose: false };
const live = { faces: null, persons: null, faceScale: 1, poseScale: 1, ms: {} };

function grabFrame(maxW) {
  const s = Math.min(1, maxW / video.videoWidth);
  const w = Math.round(video.videoWidth * s);
  const h = Math.round(video.videoHeight * s);
  const sc = (state.scratch ??= document.createElement("canvas"));
  sc.width = w;
  sc.height = h;
  const g = sc.getContext("2d", { willReadFrequently: true });
  if ($("cam-mirror").checked) {
    g.save();
    g.translate(w, 0);
    g.scale(-1, 1);
    g.drawImage(video, 0, 0, w, h);
    g.restore();
  } else {
    g.drawImage(video, 0, 0, w, h);
  }
  return { buf: g.getImageData(0, 0, w, h).data.buffer, w, h };
}

function renderLiveOverlay() {
  octx.clearRect(0, 0, overlay.width, overlay.height);
  if (live.faces) paintFaces(live.faces, live.faceScale);
  if (live.persons) paintSkeleton(live.persons, live.poseScale);
}

function updateCamStats() {
  const parts = [];
  if (live.ms.fps) parts.push(`filter ${live.ms.fps} fps`);
  if ($("live-faces").checked && live.ms.face) parts.push(`face ${live.ms.face.toFixed(0)} ms`);
  if ($("live-pose").checked && live.ms.pose) parts.push(`pose ${live.ms.pose.toFixed(0)} ms`);
  $("cam-fps").textContent = parts.length ? parts.join(" · ") + " — Rust/WASM in a worker" : "";
}

function scheduleLiveDetections() {
  if (!state.stream || !state.ready) return;
  if ($("live-faces").checked && !liveBusy.face) {
    liveBusy.face = true;
    const f = grabFrame(420);
    detectInWorker("detect-face", f.buf, f.w, f.h)
      .then((r) => {
        live.faces = r.boxes;
        live.faceScale = canvas.width / r.w;
        live.ms.face = r.ms;
        if (state.stream) renderLiveOverlay();
        updateCamStats();
      })
      .catch((e) => {
        console.error(e);
        $("live-faces").checked = false;
        setStatus(`Live face detection failed: ${e.message ?? e}`);
      })
      .finally(() => (liveBusy.face = false));
  }
  if ($("live-pose").checked && !liveBusy.pose) {
    liveBusy.pose = true;
    const f = grabFrame(640);
    detectInWorker("detect-pose", f.buf, f.w, f.h)
      .then((r) => {
        live.persons = r.persons;
        live.poseScale = canvas.width / r.w;
        live.ms.pose = r.ms;
        if (state.stream) renderLiveOverlay();
        updateCamStats();
      })
      .catch((e) => {
        console.error(e);
        $("live-pose").checked = false;
        setStatus(`Live pose detection failed: ${e.message ?? e}`);
      })
      .finally(() => (liveBusy.pose = false));
  }
}

for (const [toggle, key] of [["live-faces", "faces"], ["live-pose", "persons"]]) {
  $(toggle).addEventListener("change", (e) => {
    if (!e.target.checked) {
      live[key] = null;
      if (state.stream) renderLiveOverlay();
      updateCamStats();
    }
  });
}

// ---------- webcam ----------

const liveFilters = {
  none: null,
  grayscale: (d, w, h) => grayscale(d, w, h),
  edges: (d, w, h) => edges(d, w, h),
  invert: (d, w, h) => invert(d, w, h),
  sepia: (d, w, h) => sepia(d, w, h),
  pixelate: (d, w, h) => pixelate(d, w, h, 10),
};

$("btn-webcam").addEventListener("click", async () => {
  try {
    state.stream = await navigator.mediaDevices.getUserMedia({
      video: { width: { ideal: 960 }, height: { ideal: 720 } },
    });
  } catch (e) {
    setStatus(`Webcam unavailable: ${e.name}`);
    return;
  }
  video.srcObject = state.stream;
  await video.play();
  canvas.width = video.videoWidth;
  canvas.height = video.videoHeight;
  overlay.width = canvas.width;
  overlay.height = canvas.height;
  state.maskCanvas.width = canvas.width;
  state.maskCanvas.height = canvas.height;
  stack.hidden = false;
  placeholder.hidden = true;
  $("panel-webcam").hidden = false;
  let frames = 0;
  let t0 = performance.now();
  const loop = () => {
    if (!state.stream) return;
    if ($("cam-mirror").checked) {
      ctx.save();
      ctx.translate(canvas.width, 0);
      ctx.scale(-1, 1);
      ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
      ctx.restore();
    } else {
      ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
    }
    const f = liveFilters[$("live-filter").value];
    if (f && state.ready) {
      const img = getPixels();
      putPixels(f(new Uint8Array(img.data.buffer.slice(0)), canvas.width, canvas.height));
    }
    scheduleLiveDetections();
    frames++;
    const dt = performance.now() - t0;
    if (dt > 1000) {
      live.ms.fps = f ? ((frames * 1000) / dt).toFixed(0) : null;
      updateCamStats();
      frames = 0;
      t0 = performance.now();
    }
    state.liveRaf = requestAnimationFrame(loop);
  };
  loop();
  setStatus("Webcam running — pick a live filter or capture a frame");
});

$("btn-capture").addEventListener("click", () => {
  if (!state.stream) return;
  stopWebcam();
  state.original = getPixels();
  state.history = [];
  state.hasImage = true;
  $("btn-undo").disabled = true;
  setStatus("Frame captured — edit away");
});

$("btn-stop-cam").addEventListener("click", () => {
  stopWebcam();
  if (!state.hasImage) {
    stack.hidden = true;
    placeholder.hidden = false;
  }
  setStatus("Webcam stopped");
});

function stopWebcam() {
  cancelAnimationFrame(state.liveRaf);
  if (state.stream) {
    state.stream.getTracks().forEach((t) => t.stop());
    state.stream = null;
  }
  video.srcObject = null;
  $("panel-webcam").hidden = true;
  $("cam-fps").textContent = "";
  live.faces = null;
  live.persons = null;
  live.ms = {};
  octx.clearRect(0, 0, overlay.width, overlay.height);
}

// ---------- editing actions ----------

$("btn-inpaint").addEventListener("click", () => {
  if (!state.maskDirty) {
    setStatus("Paint a mask first");
    return;
  }
  const mask = maskBytes();
  pushHistory();
  run("Inpainting", () => {
    const img = getPixels();
    const out = inpaint(new Uint8Array(img.data.buffer.slice(0)), canvas.width, canvas.height, mask);
    putPixels(out);
    clearOverlay();
  });
});

$("btn-clear-mask").addEventListener("click", clearOverlay);

$("btn-removebg").addEventListener("click", () => {
  applyWasm("Background removal", (d, w, h) =>
    remove_background(d, w, h, +$("bg-tol").value, +$("bg-feather").value)
  );
});

$("btn-faces").addEventListener("click", async () => {
  if (!state.hasImage || !state.ready) return;
  const btn = $("btn-faces");
  btn.disabled = true;
  setStatus("Detecting faces…", true);
  try {
    const img = getPixels();
    const r = await detectInWorker("detect-face", img.data.buffer, canvas.width, canvas.height);
    octx.clearRect(0, 0, overlay.width, overlay.height);
    paintFaces(r.boxes, 1);
    const n = r.boxes.length / 4;
    setStatus(`Face detection · ${n} face${n === 1 ? "" : "s"} · ${r.ms.toFixed(0)} ms in Rust/WASM`);
  } catch (e) {
    console.error(e);
    setStatus(`Face detection failed: ${e.message ?? e}`);
  } finally {
    btn.disabled = false;
  }
});

// ---------- detection worker (face + pose off the main thread) ----------

let worker = null;
let workerSeq = 0;
const workerPending = new Map();

function getWorker() {
  if (!worker) {
    worker = new Worker("worker.js", { type: "module" });
    worker.onmessage = (e) => {
      const msg = e.data;
      if (msg.type === "progress") {
        setStatus(msg.text, true);
        return;
      }
      const p = workerPending.get(msg.seq);
      if (!p) return;
      workerPending.delete(msg.seq);
      if (msg.type === "error") p.reject(new Error(msg.error));
      else p.resolve(msg);
    };
    worker.onerror = (e) => setStatus(`Worker error: ${e.message}`);
  }
  return worker;
}

function detectInWorker(type, buf, w, h) {
  return new Promise((resolve, reject) => {
    const seq = ++workerSeq;
    workerPending.set(seq, { resolve, reject });
    getWorker().postMessage({ type, seq, buf, w, h }, [buf]);
  });
}

const POSE_STRIDE = 5 + 17 * 3;
// COCO keypoint skeleton: [from, to, colour]
const SKELETON = [
  [5, 7, "#22d3ee"], [7, 9, "#22d3ee"], [6, 8, "#22d3ee"], [8, 10, "#22d3ee"],   // arms
  [11, 13, "#fb923c"], [13, 15, "#fb923c"], [12, 14, "#fb923c"], [14, 16, "#fb923c"], // legs
  [5, 6, "#4ade80"], [5, 11, "#4ade80"], [6, 12, "#4ade80"], [11, 12, "#4ade80"], // torso
  [0, 5, "#e879f9"], [0, 6, "#e879f9"],                                           // head
];

// Paint helpers (no clearing — callers compose face + pose overlays).
function paintFaces(boxes, scale) {
  octx.strokeStyle = "#22d3ee";
  octx.lineWidth = Math.max(2, canvas.width / 400);
  octx.font = `${Math.max(13, canvas.width / 50)}px sans-serif`;
  octx.fillStyle = "#22d3ee";
  for (let i = 0; i < boxes.length; i += 4) {
    const [x, y, w, h] = [boxes[i] * scale, boxes[i + 1] * scale, boxes[i + 2] * scale, boxes[i + 3] * scale];
    octx.strokeRect(x, y, w, h);
    octx.fillText(`face ${i / 4 + 1}`, x, Math.max(14, y - 6));
  }
}

function paintSkeleton(persons, scale) {
  const lw = Math.max(2, canvas.width / 350);
  const r = Math.max(3, canvas.width / 250);
  for (let p = 0; p < persons.length; p += POSE_STRIDE) {
    const kpt = (k) => ({
      x: persons[p + 5 + k * 3] * scale,
      y: persons[p + 5 + k * 3 + 1] * scale,
      c: persons[p + 5 + k * 3 + 2],
    });
    octx.strokeStyle = "rgba(255,255,255,0.35)";
    octx.lineWidth = lw / 2;
    octx.strokeRect(
      persons[p + 1] * scale, persons[p + 2] * scale,
      persons[p + 3] * scale, persons[p + 4] * scale
    );
    octx.lineWidth = lw;
    for (const [a, b, colour] of SKELETON) {
      const ka = kpt(a);
      const kb = kpt(b);
      if (ka.c < 0.3 || kb.c < 0.3) continue;
      octx.strokeStyle = colour;
      octx.beginPath();
      octx.moveTo(ka.x, ka.y);
      octx.lineTo(kb.x, kb.y);
      octx.stroke();
    }
    octx.fillStyle = "#fff";
    for (let k = 0; k < 17; k++) {
      const kp = kpt(k);
      if (kp.c < 0.3) continue;
      octx.beginPath();
      octx.arc(kp.x, kp.y, r, 0, 7);
      octx.fill();
    }
  }
}

$("btn-pose").addEventListener("click", async () => {
  if (!state.hasImage || !state.ready) {
    setStatus("Load an image first");
    return;
  }
  const btn = $("btn-pose");
  btn.disabled = true;
  setStatus("Running pose detection…", true);
  try {
    const img = getPixels();
    const r = await detectInWorker("detect-pose", img.data.buffer, canvas.width, canvas.height);
    octx.clearRect(0, 0, overlay.width, overlay.height);
    paintSkeleton(r.persons, 1);
    const n = r.persons.length / POSE_STRIDE;
    setStatus(`Pose detection · ${n} person${n === 1 ? "" : "s"} · ${r.ms.toFixed(0)} ms in Rust/WASM`);
  } catch (e) {
    console.error(e);
    setStatus(`Pose detection failed: ${e.message ?? e}`);
  } finally {
    btn.disabled = false;
  }
});

// filters
document.querySelectorAll("[data-filter]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const f = btn.dataset.filter;
    const ops = {
      grayscale: (d, w, h) => grayscale(d, w, h),
      sepia: (d, w, h) => sepia(d, w, h),
      invert: (d, w, h) => invert(d, w, h),
      edges: (d, w, h) => edges(d, w, h),
      sharpen: (d, w, h) => sharpen(d, w, h, 0.8),
      blur: (d, w, h) => blur(d, w, h, +$("blur-r").value),
      pixelate: (d, w, h) => pixelate(d, w, h, +$("pix").value),
    };
    applyWasm(btn.textContent.trim(), ops[f]);
  });
});

$("btn-adjust").addEventListener("click", () => {
  applyWasm("Adjust", (d, w, h) =>
    adjust(d, w, h, +$("adj-b").value, +$("adj-c").value, +$("adj-s").value)
  );
});

$("btn-adjust-reset").addEventListener("click", () => {
  for (const id of ["adj-b", "adj-c", "adj-s"]) {
    $(id).value = 0;
    $(id + "-v").textContent = "0";
  }
});

// undo / reset / download
$("btn-undo").addEventListener("click", undo);
function undo() {
  const prev = state.history.pop();
  if (!prev) return;
  ctx.putImageData(prev, 0, 0);
  clearOverlay();
  $("btn-undo").disabled = state.history.length === 0;
  setStatus("Undone");
}
window.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key === "z") {
    e.preventDefault();
    undo();
  }
});

$("btn-reset").addEventListener("click", () => {
  if (!state.original) return;
  canvas.width = state.original.width;
  canvas.height = state.original.height;
  overlay.width = canvas.width;
  overlay.height = canvas.height;
  state.maskCanvas.width = canvas.width;
  state.maskCanvas.height = canvas.height;
  ctx.putImageData(state.original, 0, 0);
  state.history = [];
  $("btn-undo").disabled = true;
  clearOverlay();
  setStatus("Back to original");
});

$("btn-download").addEventListener("click", () => {
  if (!state.hasImage) return;
  const a = document.createElement("a");
  a.download = "cv5rust.png";
  a.href = canvas.toDataURL("image/png");
  a.click();
});

// slider value labels
for (const [slider, label] of [
  ["erase-tol", "erase-tol-v"], ["brush-size", "brush-size-v"],
  ["bg-tol", "bg-tol-v"], ["bg-feather", "bg-feather-v"],
  ["blur-r", "blur-r-v"], ["pix", "pix-v"],
  ["adj-b", "adj-b-v"], ["adj-c", "adj-c-v"], ["adj-s", "adj-s-v"],
]) {
  $(slider).addEventListener("input", () => ($(label).textContent = $(slider).value));
}

// ---------- boot ----------

init().then(() => {
  state.ready = true;
  setStatus("Ready — load an image to start");
}).catch((e) => {
  setStatus(`Failed to load WASM: ${e}`);
});
