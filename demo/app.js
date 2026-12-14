const GRID_RES = 14;
const NUM_MODES = 14;

const VS = `#version 300 es
const vec2 P[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
out vec2 v_uv;
void main() {
    gl_Position = vec4(P[gl_VertexID], 0.0, 1.0);
    v_uv = P[gl_VertexID] * 0.5 + 0.5;
}`;

const FS = `#version 300 es
precision highp float;
precision highp sampler3D;
in vec2 v_uv;
out vec4 fragColor;

uniform vec2 u_res;
uniform vec3 u_ro, u_fwd, u_right, u_up;
uniform int u_shapeA, u_shapeB, u_mat;
uniform float u_morph, u_time, u_strike_age, u_mode_energy;
uniform vec3 u_strike_pos;
uniform int u_show_chladni;
uniform sampler3D u_mode_vol;

float sdBox(vec3 p, vec3 b) {
    vec3 q = abs(p) - b;
    return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0);
}

float evalShape(int s, vec3 p) {
    if (s == 0) {
        float rxz = length(p.xz);
        float t = clamp((p.y + 0.72) / 1.44, 0.0, 1.0);
        float tr = 0.78 - 0.44 * t * t;
        float dShell = abs(rxz - tr) - 0.14;
        float dBody = max(dShell, abs(p.y) - 0.70);
        float dCrown = length(vec2(rxz, p.y - 0.54)) - 0.44;
        return min(dBody, dCrown);
    }
    if (s == 1) {
        float r = length(p - vec3(0.0, 0.12, 0.0));
        return max(abs(r - 0.76) - 0.14, p.y - 0.22);
    }
    if (s == 2) {
        float p1 = sdBox(p + vec3(0.36, -0.22, 0.0), vec3(0.14, 0.58, 0.14));
        float p2 = sdBox(p + vec3(-0.36, -0.22, 0.0), vec3(0.14, 0.58, 0.14));
        float br = sdBox(p + vec3(0.0, 0.26, 0.0), vec3(0.50, 0.14, 0.14));
        float st = sdBox(p + vec3(0.0, 0.58, 0.0), vec3(0.14, 0.32, 0.14));
        return min(min(p1, p2), min(br, st));
    }
    if (s == 3) {
        float plate = sdBox(p, vec3(0.82, 0.15, 0.82));
        float s1 = sdBox(p - vec3(0.35, 0.0, 0.0), vec3(0.10, 0.40, 0.42));
        float s2 = sdBox(p + vec3(0.35, 0.0, 0.0), vec3(0.10, 0.40, 0.42));
        return max(plate, -min(s1, s2));
    }
    return length(p) - 0.76;
}

float map(vec3 p) {
    if (u_morph <= 0.001 || u_shapeA == u_shapeB) return evalShape(u_shapeA, p);
    if (u_morph >= 0.999) return evalShape(u_shapeB, p);
    return mix(evalShape(u_shapeA, p), evalShape(u_shapeB, p), u_morph);
}

vec3 calcNormal(vec3 p) {
    vec2 e = vec2(0.0025, -0.0025);
    return normalize(
        e.xyy * map(p + e.xyy) + e.yyx * map(p + e.yyx) +
        e.yxy * map(p + e.yxy) + e.xxx * map(p + e.xxx)
    );
}

vec3 materialAlbedo(int m) {
    if (m == 1) return vec3(0.72, 0.88, 0.96);
    if (m == 2) return vec3(0.74, 0.78, 0.82);
    if (m == 3) return vec3(0.90, 0.86, 0.78);
    if (m == 4) return vec3(0.58, 0.36, 0.20);
    return vec3(0.82, 0.60, 0.28);
}

void main() {
    float aspect = u_res.x / max(1.0, u_res.y);
    vec2 ndc = v_uv * 2.0 - 1.0;
    vec3 rd = normalize(u_fwd * 1.65 + u_right * ndc.x * aspect + u_up * ndc.y);

    float t = 0.0;
    bool hit = false;
    vec3 p = u_ro;
    for (int i = 0; i < 96; i++) {
        p = u_ro + rd * t;
        float d = map(p);
        if (d < 0.003) { hit = true; break; }
        t += d;
        if (t > 8.0) break;
    }

    vec3 bg = mix(vec3(0.06, 0.06, 0.05), vec3(0.13, 0.12, 0.10), clamp(1.0 - length(ndc) * 0.7, 0.0, 1.0));
    if (!hit) { fragColor = vec4(bg, 1.0); return; }

    vec3 n = calcNormal(p);
    vec3 l1 = normalize(vec3(0.7, 0.85, 0.6));
    vec3 l2 = normalize(vec3(-0.7, -0.3, -0.6));
    vec3 base = materialAlbedo(u_mat);

    float diff1 = max(dot(n, l1), 0.0);
    float diff2 = max(dot(n, l2), 0.0) * 0.3;
    vec3 h1 = normalize(l1 - rd);
    float specPow = (u_mat == 4) ? 16.0 : 64.0;
    float spec = pow(max(dot(n, h1), 0.0), specPow) * ((u_mat == 4) ? 0.2 : 0.72);
    float fres = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);

    vec3 col = base * (0.20 + 0.75 * diff1 + diff2) + vec3(spec) + vec3(0.26, 0.22, 0.16) * fres;

    if (u_show_chladni == 1) {
        vec3 uvw = clamp(p * 0.5 + 0.5, 0.0, 1.0);
        float phi = texture(u_mode_vol, uvw).r * 2.0 - 1.0;
        float osc = sin(u_time * 9.0) * (0.35 + 0.65 * clamp(u_mode_energy * 3.0, 0.0, 1.0));
        float signedPhi = phi * (0.7 + 0.3 * osc);
        vec3 lobeCol = signedPhi >= 0.0 ? vec3(0.25, 0.85, 0.48) : vec3(0.95, 0.55, 0.18);
        float nodal = 1.0 - smoothstep(0.0, 0.085, abs(phi));
        col = mix(col, lobeCol, clamp(abs(phi) * 0.50, 0.0, 0.52));
        col = mix(col, vec3(1.0, 0.96, 0.82), nodal * 0.72);
    }

    if (u_strike_age < 1.2) {
        float distS = length(p - u_strike_pos);
        float ring = exp(-pow((distS - u_strike_age * 1.4) * 14.0, 2.0)) * (1.0 - u_strike_age / 1.2);
        col += vec3(0.98, 0.78, 0.30) * ring * 1.1;
    }

    col = pow(clamp(col, 0.0, 1.0), vec3(1.0 / 2.15));
    fragColor = vec4(col, 1.0);
}`;

const canvas = document.getElementById("gl");
const fallbackBanner = document.getElementById("fallback-banner");
const fallbackMsg = document.getElementById("fallback-msg");
const gl = canvas.getContext("webgl2", { antialias: true });

function showFallback(msg) {
  fallbackMsg.textContent = msg;
  fallbackBanner.hidden = false;
}

if (!gl) {
  showFallback("WebGL2 is unavailable in this browser.");
  throw new Error("WebGL2 unavailable");
}

let shapeA = 0;
let shapeB = 1;
let morph = 0.0;
let stiffness = 0.65;
let material = 0;
let pitch = 1.0;
let interactionMode = "strike";
let showChladni = true;
let viewMode = 0;
let yaw = 0.55;
let pitchCam = 0.35;
let camDist = 2.75;
let strikePos = [0, -10, 0];
let strikeTime = -10;

let glReady = false;
let prog = null;
let modeTex3D = null;
const U = {};

let wasmBytes = null;
let pickerWasm = null; // Lightweight main-thread Wasm instance for SDF picking + instant volume preview
let audioCtx = null;
let workletNode = null;
let audioInitPromise = null;
let workletReady = false;
let workletBuilt = false;
let modeFreqs = new Array(NUM_MODES).fill(0);
let modeAmps = new Array(NUM_MODES).fill(0);
let lastVolume = new Uint8Array(GRID_RES ** 3).fill(128);

const clamp = (x, lo, hi) => Math.max(lo, Math.min(hi, x));

function mkShader(type, src) {
  const s = gl.createShader(type);
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
    throw new Error(gl.getShaderInfoLog(s) || "Shader compile error");
  }
  return s;
}

function initGLResources() {
  prog = gl.createProgram();
  gl.attachShader(prog, mkShader(gl.VERTEX_SHADER, VS));
  gl.attachShader(prog, mkShader(gl.FRAGMENT_SHADER, FS));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    throw new Error(gl.getProgramInfoLog(prog) || "Program link error");
  }
  gl.useProgram(prog);

  modeTex3D = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_3D, modeTex3D);
  gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_R, gl.CLAMP_TO_EDGE);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texImage3D(
    gl.TEXTURE_3D,
    0,
    gl.R8,
    GRID_RES,
    GRID_RES,
    GRID_RES,
    0,
    gl.RED,
    gl.UNSIGNED_BYTE,
    lastVolume,
  );

  const uniformNames = [
    "u_res",
    "u_ro",
    "u_fwd",
    "u_right",
    "u_up",
    "u_shapeA",
    "u_shapeB",
    "u_mat",
    "u_morph",
    "u_time",
    "u_strike_age",
    "u_mode_energy",
    "u_strike_pos",
    "u_show_chladni",
    "u_mode_vol",
  ];
  for (const name of uniformNames) {
    U[name] = gl.getUniformLocation(prog, name);
  }
  glReady = true;
}

canvas.addEventListener("webglcontextlost", (e) => {
  e.preventDefault();
  glReady = false;
  showFallback("WebGL2 context lost. Waiting for GPU recovery...");
});
canvas.addEventListener("webglcontextrestored", () => {
  fallbackBanner.hidden = true;
  initGLResources();
  resize();
});

function uploadVolume(volBytes) {
  lastVolume = volBytes;
  if (!glReady) return;
  gl.bindTexture(gl.TEXTURE_3D, modeTex3D);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texImage3D(
    gl.TEXTURE_3D,
    0,
    gl.R8,
    GRID_RES,
    GRID_RES,
    GRID_RES,
    0,
    gl.RED,
    gl.UNSIGNED_BYTE,
    volBytes,
  );
}

function getCameraBasis() {
  const cx = camDist * Math.cos(pitchCam) * Math.sin(yaw);
  const cy = camDist * Math.sin(pitchCam);
  const cz = camDist * Math.cos(pitchCam) * Math.cos(yaw);
  const ro = [cx, cy, cz];
  const fLen = Math.hypot(cx, cy, cz);
  const fwd = [-cx / fLen, -cy / fLen, -cz / fLen];
  let rx = -fwd[2];
  let rz = fwd[0];
  const rLen = Math.hypot(rx, rz) || 1;
  rx /= rLen;
  rz /= rLen;
  const ux = -rz * fwd[1];
  const uy = rz * fwd[0] - rx * fwd[2];
  const uz = rx * fwd[1];
  return { ro, fwd, right: [rx, 0, rz], up: [ux, uy, uz] };
}

// Single-source-of-truth picking via modalsdf.wasm (zero duplicated JS SDFs!)
function raymarchPick(clientX, clientY) {
  if (!pickerWasm) return null;
  const rect = canvas.getBoundingClientRect();
  const aspect = rect.width / Math.max(1, rect.height);
  const ndcX = ((clientX - rect.left) / rect.width) * 2 - 1;
  const ndcY = 1 - ((clientY - rect.top) / rect.height) * 2;
  const { ro, fwd, right, up } = getCameraBasis();
  const fov = 1.65;
  let dx = fwd[0] * fov + right[0] * ndcX * aspect + up[0] * ndcY;
  let dy = fwd[1] * fov + right[1] * ndcX * aspect + up[1] * ndcY;
  let dz = fwd[2] * fov + right[2] * ndcX * aspect + up[2] * ndcY;
  const dLen = Math.hypot(dx, dy, dz);
  dx /= dLen;
  dy /= dLen;
  dz /= dLen;
  const hit = pickerWasm.msdf_raymarch_pick(
    shapeA,
    shapeB,
    morph,
    ro[0],
    ro[1],
    ro[2],
    dx,
    dy,
    dz,
  );
  if (!hit) return null;
  const p = new Float32Array(pickerWasm.memory.buffer, pickerWasm.msdf_pick_out_ptr(), 4);
  return [p[0], p[1], p[2]];
}

// Build accessible spectrum meter buttons with permanent modal profile + live audio energy
const barsEl = document.getElementById("spec-bars");
const barWraps = [];
const barNodes = [];
const barBases = [];
const barFreqs = [];
for (let k = 0; k < NUM_MODES; k++) {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = k === 0 ? "sbar-wrap is-selected" : "sbar-wrap";
  btn.setAttribute("role", "listitem");
  btn.setAttribute("aria-label", `Inspect vibration mode ${k}`);

  const freqLbl = document.createElement("span");
  freqLbl.className = "sbar-freq";
  freqLbl.textContent = "--";

  const track = document.createElement("span");
  track.className = "sbar-track";

  const base = document.createElement("span");
  base.className = "sbar-base";
  const restingPct = Math.round(52 / (1 + 0.08 * k));
  base.style.height = `${restingPct}%`;

  const bar = document.createElement("span");
  bar.className = k === 0 ? "sbar selected" : "sbar";

  track.appendChild(base);
  track.appendChild(bar);

  const lbl = document.createElement("span");
  lbl.className = "sbar-lbl";
  lbl.textContent = `M${k}`;

  btn.appendChild(freqLbl);
  btn.appendChild(track);
  btn.appendChild(lbl);
  btn.addEventListener("click", () => selectMode(k));
  barsEl.appendChild(btn);
  barWraps.push(btn);
  barNodes.push(bar);
  barBases.push(base);
  barFreqs.push(freqLbl);
}

function formatShortHz(hz) {
  if (!hz || hz <= 0) return "--";
  if (hz >= 1000) return `${(hz / 1000).toFixed(1)}k`;
  return `${Math.round(hz)}`;
}

function updateModeSelectionUI() {
  const maxF = Math.max(1, ...modeFreqs);
  for (let i = 0; i < barNodes.length; i++) {
    const isSel = i === viewMode;
    barWraps[i].classList.toggle("is-selected", isSel);
    barNodes[i].classList.toggle("selected", isSel);
    const hz = modeFreqs[i] || 0;
    barFreqs[i].textContent = formatShortHz(hz);
    barWraps[i].setAttribute("aria-label", `Inspect vibration mode ${i}, ${hz.toFixed(0)} Hz`);
    // Standing modal prominence envelope (always visible even at rest)
    const weight = 1 / (1 + 0.08 * i);
    const freqNorm = hz > 0 ? Math.min(1, Math.log10(1 + (9 * hz) / maxF)) : 0.3;
    const basePct = Math.round(20 + 36 * weight * (0.65 + 0.35 * freqNorm));
    barBases[i].style.height = `${basePct}%`;
  }
  const f = modeFreqs[viewMode] || 0;
  document.getElementById("vmode-val").textContent = `Mode ${viewMode} (${f.toFixed(0)} Hz)`;
  document.getElementById("vmode-slider").value = String(viewMode);
}

function selectMode(k) {
  viewMode = clamp(k, 0, NUM_MODES - 1);
  updateModeSelectionUI();
  if (workletNode) {
    workletNode.port.postMessage({ type: "modeVol", modeIdx: viewMode, grid: GRID_RES });
  } else if (pickerWasm) {
    const ptr = pickerWasm.msdf_fill_mode_volume(viewMode);
    uploadVolume(new Uint8Array(pickerWasm.memory.buffer, ptr, GRID_RES ** 3).slice());
  }
}

function updateAudioBadge() {
  const badge = document.getElementById("audio-badge");
  if (!audioCtx) {
    badge.textContent = "AUDIO: STANDBY";
  } else if (audioCtx.state === "running" && workletReady) {
    badge.textContent = `AUDIO: LIVE ${(audioCtx.sampleRate / 1000).toFixed(1)}KHZ`;
  } else if (workletReady) {
    badge.textContent = "AUDIO: READY (CLICK)";
  } else {
    badge.textContent = "AUDIO: LOADING";
  }
}

function buildPayload() {
  return {
    type: "build",
    shapeA,
    shapeB,
    morph,
    grid: GRID_RES,
    modes: NUM_MODES,
    stiffness,
    material,
    pitch,
    viewMode,
  };
}

function sendBuildToEngine() {
  if (workletNode) {
    workletNode.port.postMessage(buildPayload());
    return;
  }
  if (!pickerWasm) return;
  const t0 = performance.now();
  const cells = pickerWasm.msdf_build_scene(shapeA, shapeB, morph, GRID_RES, NUM_MODES, stiffness);
  const ms = performance.now() - t0;
  pickerWasm.msdf_set_material(material, pitch, 48000);
  const n = pickerWasm.msdf_get_num_modes();
  modeFreqs = Array.from(
    new Float32Array(pickerWasm.memory.buffer, pickerWasm.msdf_get_freqs_ptr(), n),
  );
  const ptr = pickerWasm.msdf_fill_mode_volume(viewMode);
  uploadVolume(new Uint8Array(pickerWasm.memory.buffer, ptr, GRID_RES ** 3).slice());
  document.getElementById("solve-info").textContent = `SOLVED ${n}M / ${ms.toFixed(0)}MS`;
  document.getElementById("stat-cells").textContent = `Cells: ${cells}`;
  document.getElementById("stat-f0").textContent = `f₀: ${(modeFreqs[0] || 0).toFixed(1)} Hz`;
  updateModeSelectionUI();
}

function getOrCreateAudioContext() {
  if (audioCtx) return audioCtx;
  const AC = window.AudioContext || window.webkitAudioContext;
  if (!AC || typeof AudioWorkletNode !== "function") {
    document.getElementById("audio-badge").textContent = "AUDIO: WORKLET UNSUPPORTED";
    return null;
  }
  const ctx = new AC();
  if (!ctx.audioWorklet || typeof ctx.audioWorklet.addModule !== "function") {
    document.getElementById("audio-badge").textContent = "AUDIO: WORKLET UNSUPPORTED";
    return null;
  }
  audioCtx = ctx;
  audioCtx.addEventListener("statechange", updateAudioBadge);
  return audioCtx;
}

// Call synchronously at the top of any user gesture so browser autoplay policies always unlock AudioContext.
function unlockAudioSync() {
  const ctx = getOrCreateAudioContext();
  if (!ctx) return;
  if (ctx.state === "suspended") {
    ctx.resume().catch((err) => {
      console.debug("AudioContext resume awaiting gesture:", err);
    });
  }
  updateAudioBadge();
}

function ensureAudioWorklet() {
  if (!wasmBytes) return Promise.resolve(false);
  const ctx = getOrCreateAudioContext();
  if (!ctx) return Promise.resolve(false);
  if (!audioInitPromise) {
    updateAudioBadge();
    audioInitPromise = (async () => {
      try {
        await ctx.audioWorklet.addModule("worklet.js");
        workletNode = new AudioWorkletNode(ctx, "modalsdf-processor", {
          numberOfInputs: 0,
          numberOfOutputs: 1,
          outputChannelCount: [2],
          processorOptions: { wasmBytes: wasmBytes.slice(0) },
        });
        workletNode.port.onmessage = (ev) => {
          const d = ev.data;
          if (d.type === "ready") {
            workletReady = true;
            updateAudioBadge();
          } else if (d.type === "built") {
            workletBuilt = true;
            modeFreqs = d.freqs;
            uploadVolume(d.vol);
            document.getElementById("solve-info").textContent =
              `SOLVED ${d.freqs.length}M / ${d.ms}MS`;
            document.getElementById("stat-cells").textContent = `Cells: ${d.cells}`;
            document.getElementById("stat-f0").textContent =
              `f₀: ${(modeFreqs[0] || 0).toFixed(1)} Hz`;
            updateModeSelectionUI();
          } else if (d.type === "freqs") {
            modeFreqs = d.freqs;
            document.getElementById("stat-f0").textContent =
              `f₀: ${(modeFreqs[0] || 0).toFixed(1)} Hz`;
            updateModeSelectionUI();
          } else if (d.type === "modeVol") {
            uploadVolume(d.vol);
          } else if (d.type === "amps") {
            modeAmps = d.amps;
          } else if (d.type === "error") {
            document.getElementById("audio-badge").textContent = "AUDIO: WASM ERR";
            showFallback(`AudioWorklet Wasm error: ${d.message}`);
          }
        };
        workletNode.connect(ctx.destination);
        // Queued inside worklet.js until Wasm instantiation completes, then runs immediately.
        workletNode.port.postMessage(buildPayload());
        return true;
      } catch (err) {
        audioInitPromise = null;
        document.getElementById("audio-badge").textContent = "AUDIO: INIT ERR";
        showFallback(`AudioWorklet requires HTTP/HTTPS serving: ${err.message || err}`);
        return false;
      }
    })();
  }
  return audioInitPromise;
}

async function triggerStrike(pos, impulse = 1.15) {
  unlockAudioSync();
  strikePos = pos;
  strikeTime = performance.now() * 0.001;
  document.getElementById("strike-info").textContent =
    `HIT: ${pos[0].toFixed(2)}, ${pos[1].toFixed(2)}, ${pos[2].toFixed(2)}`;
  const ok = await ensureAudioWorklet();
  if (audioCtx && audioCtx.state === "suspended") {
    try {
      await audioCtx.resume();
    } catch (err) {
      console.debug("AudioContext resume deferred:", err);
    }
  }
  updateAudioBadge();
  if (ok && workletNode) {
    workletNode.port.postMessage({ type: "strike", x: pos[0], y: pos[1], z: pos[2], impulse });
  }
}

function setCanvasCursor(kind) {
  canvas.classList.toggle("cursor-strike", kind === "strike");
  canvas.classList.toggle("cursor-scrape", kind === "scrape");
  canvas.classList.toggle("cursor-orbit", kind === "orbit");
}

// Suppress native browser right-click menu on canvas and during/after right-drag orbit
let suppressContextMenuUntil = 0;
canvas.addEventListener("contextmenu", (e) => {
  e.preventDefault();
});
window.addEventListener("contextmenu", (e) => {
  if (pointerRole === "orbit" || performance.now() < suppressContextMenuUntil) {
    e.preventDefault();
    suppressContextMenuUntil = 0;
  }
});

// Unified Pointer Events:
// - Right-drag / Middle-drag anywhere, or Left-drag on backdrop: Orbit immediately
// - Left-click on object (Strike mode): Click (<threshold) strikes; Drag (>threshold) orbits smoothly
// - Left-drag on object (Scrape mode or Shift held): Continuously bows/scrapes the surface
let activePointer = null;
let pointerRole = null; // "orbit" | "scrape" | "pending-strike"
let downX = 0;
let downY = 0;
let lastX = 0;
let lastY = 0;
let downHit = null;

canvas.addEventListener("pointerdown", async (e) => {
  if (activePointer !== null) return;
  unlockAudioSync();
  activePointer = e.pointerId;
  downX = e.clientX;
  downY = e.clientY;
  lastX = e.clientX;
  lastY = e.clientY;
  downHit = null;
  try {
    canvas.setPointerCapture(e.pointerId);
  } catch (err) {
    console.debug("Pointer capture skipped:", err);
  }

  // Right-click (2) or Middle-click (1) ALWAYS orbits immediately without popping context menu
  if (e.button === 2 || e.button === 1) {
    if (e.button === 2) suppressContextMenuUntil = performance.now() + 250;
    pointerRole = "orbit";
    setCanvasCursor("orbit");
    return;
  }

  const hit = raymarchPick(e.clientX, e.clientY);
  if (!hit) {
    pointerRole = "orbit";
    setCanvasCursor("orbit");
    return;
  }

  if (interactionMode === "scrape" || e.shiftKey) {
    pointerRole = "scrape";
    setCanvasCursor("scrape");
    const ok = await ensureAudioWorklet();
    if (ok && workletNode) {
      workletNode.port.postMessage({
        type: "scrape",
        x: hit[0],
        y: hit[1],
        z: hit[2],
        velocity: 0.85,
        pressure: 1.0,
      });
    }
    strikePos = hit;
    strikeTime = performance.now() * 0.001;
  } else {
    // Wait for drag threshold: quick click strikes, drag smoothly orbits the object
    pointerRole = "pending-strike";
    downHit = hit;
  }
});

canvas.addEventListener("pointermove", (e) => {
  if (activePointer !== e.pointerId) {
    if (activePointer === null && e.pointerType === "mouse") {
      const hoverHit = raymarchPick(e.clientX, e.clientY);
      if (hoverHit) {
        setCanvasCursor(interactionMode === "scrape" || e.shiftKey ? "scrape" : "strike");
      } else {
        setCanvasCursor("idle");
      }
    }
    return;
  }

  const dx = e.clientX - lastX;
  const dy = e.clientY - lastY;
  lastX = e.clientX;
  lastY = e.clientY;

  if (pointerRole === "pending-strike") {
    const threshold = e.pointerType === "touch" ? 10 : 5;
    if (Math.hypot(e.clientX - downX, e.clientY - downY) > threshold) {
      pointerRole = "orbit";
      downHit = null;
      setCanvasCursor("orbit");
      yaw -= dx * 0.008;
      pitchCam = clamp(pitchCam + dy * 0.008, -1.35, 1.35);
    }
    return;
  }

  if (pointerRole === "orbit") {
    yaw -= dx * 0.008;
    pitchCam = clamp(pitchCam + dy * 0.008, -1.35, 1.35);
  } else if (pointerRole === "scrape" && workletNode && workletBuilt) {
    const hit = raymarchPick(e.clientX, e.clientY);
    if (hit) {
      const velocity = Math.min(2.0, Math.hypot(dx, dy) * 0.14);
      if (velocity > 0.04) {
        workletNode.port.postMessage({
          type: "scrape",
          x: hit[0],
          y: hit[1],
          z: hit[2],
          velocity,
          pressure: 1.0,
        });
        strikePos = hit;
        strikeTime = performance.now() * 0.001;
      }
    }
  }
});

function releasePointer(e, shouldStrike) {
  if (activePointer !== e.pointerId) return;
  if (canvas.hasPointerCapture(e.pointerId)) {
    canvas.releasePointerCapture(e.pointerId);
  }
  const wasOrbit = pointerRole === "orbit";
  const hitToStrike = shouldStrike && pointerRole === "pending-strike" ? downHit : null;
  activePointer = null;
  pointerRole = null;
  downHit = null;
  setCanvasCursor("idle");
  if (wasOrbit && e.button === 2) {
    suppressContextMenuUntil = performance.now() + 250;
  }
  if (hitToStrike) {
    triggerStrike(hitToStrike);
  }
}

canvas.addEventListener("pointerup", (e) => releasePointer(e, true));
canvas.addEventListener("pointercancel", (e) => releasePointer(e, false));

canvas.addEventListener(
  "wheel",
  (e) => {
    e.preventDefault();
    camDist = clamp(camDist * Math.exp(e.deltaY * 0.001), 1.6, 5.2);
  },
  { passive: false },
);

const benchGrid = document.getElementById("bench-grid");
const btnToggleRack = document.getElementById("btn-toggle-rack");
function toggleRack() {
  const collapsed = benchGrid.classList.toggle("is-collapsed");
  btnToggleRack.setAttribute("aria-expanded", String(!collapsed));
  btnToggleRack.textContent = collapsed ? "Show Rack" : "Controls";
  resize();
}
btnToggleRack.addEventListener("click", toggleRack);

window.addEventListener("keydown", (e) => {
  if (e.target.tagName === "INPUT" || e.target.tagName === "SELECT") return;
  if (e.code === "Space") {
    e.preventDefault();
    triggerStrike([0.68, -0.48, 0.0]);
  } else if (e.key === "[") {
    selectMode(viewMode - 1);
  } else if (e.key === "]") {
    selectMode(viewMode + 1);
  } else if (e.key === "h" || e.key === "H") {
    toggleRack();
  }
});

let morphTimer = null;
const scheduleRebuild = () => {
  clearTimeout(morphTimer);
  morphTimer = setTimeout(sendBuildToEngine, 70);
};

document.getElementById("shape-a").addEventListener("change", (e) => {
  shapeA = Number(e.target.value);
  sendBuildToEngine();
});
document.getElementById("shape-b").addEventListener("change", (e) => {
  shapeB = Number(e.target.value);
  sendBuildToEngine();
});
document.getElementById("morph-slider").addEventListener("input", (e) => {
  morph = Number(e.target.value);
  document.getElementById("morph-val").textContent = morph.toFixed(2);
  scheduleRebuild();
});
document.getElementById("stiff-slider").addEventListener("input", (e) => {
  stiffness = Number(e.target.value);
  document.getElementById("stiff-val").textContent = stiffness.toFixed(2);
  scheduleRebuild();
});
document.getElementById("material").addEventListener("change", (e) => {
  material = Number(e.target.value);
  if (workletNode) {
    workletNode.port.postMessage({ type: "material", material, pitch });
  } else {
    sendBuildToEngine();
  }
});
document.getElementById("pitch-slider").addEventListener("input", (e) => {
  pitch = Number(e.target.value);
  document.getElementById("pitch-val").textContent = `${pitch.toFixed(2)}×`;
  if (workletNode) {
    workletNode.port.postMessage({ type: "material", material, pitch });
  } else {
    sendBuildToEngine();
  }
});

const btnStrike = document.getElementById("mode-strike");
const btnScrape = document.getElementById("mode-scrape");
btnStrike.addEventListener("click", () => {
  interactionMode = "strike";
  btnStrike.classList.add("is-on");
  btnStrike.setAttribute("aria-pressed", "true");
  btnScrape.classList.remove("is-on");
  btnScrape.setAttribute("aria-pressed", "false");
});
btnScrape.addEventListener("click", () => {
  interactionMode = "scrape";
  btnScrape.classList.add("is-on");
  btnScrape.setAttribute("aria-pressed", "true");
  btnStrike.classList.remove("is-on");
  btnStrike.setAttribute("aria-pressed", "false");
});
document.getElementById("btn-test-strike").addEventListener("click", () => {
  triggerStrike([0.68, -0.48, 0.0]);
});
document.getElementById("show-chladni").addEventListener("change", (e) => {
  showChladni = e.target.checked;
});
document.getElementById("vmode-slider").addEventListener("input", (e) => {
  selectMode(Number(e.target.value));
});

function resize() {
  const rect = canvas.getBoundingClientRect();
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.max(1, Math.floor(rect.width * dpr));
  canvas.height = Math.max(1, Math.floor(rect.height * dpr));
  gl.viewport(0, 0, canvas.width, canvas.height);
}
window.addEventListener("resize", resize);

async function bootstrap() {
  try {
    initGLResources();
    const resp = await fetch("modalsdf.wasm");
    if (!resp.ok) {
      throw new Error("Serve demo/ over HTTP (e.g. `python -m http.server -d demo`).");
    }
    wasmBytes = await resp.arrayBuffer();
    const { instance } = await WebAssembly.instantiate(wasmBytes);
    pickerWasm = instance.exports;
    document.getElementById("wasm-badge").textContent =
      `WASM ${(wasmBytes.byteLength / 1024).toFixed(1)} KB`;
    sendBuildToEngine();
    // Preload AudioWorklet + Wasm while AudioContext is suspended so the very first click sounds immediately.
    ensureAudioWorklet();
  } catch (err) {
    document.getElementById("wasm-badge").textContent = "WASM ERR";
    showFallback(String(err.message || err));
  }
}

function renderLoop() {
  const now = performance.now() * 0.001;
  for (let k = 0; k < NUM_MODES; k++) {
    const pct = Math.min(100, (modeAmps[k] || 0) * 320);
    barNodes[k].style.height = `${pct.toFixed(1)}%`;
  }
  const energy = modeAmps[viewMode] || 0;
  if (glReady) {
    const cam = getCameraBasis();
    gl.uniform2f(U.u_res, canvas.width, canvas.height);
    gl.uniform3fv(U.u_ro, cam.ro);
    gl.uniform3fv(U.u_fwd, cam.fwd);
    gl.uniform3fv(U.u_right, cam.right);
    gl.uniform3fv(U.u_up, cam.up);
    gl.uniform1i(U.u_shapeA, shapeA);
    gl.uniform1i(U.u_shapeB, shapeB);
    gl.uniform1i(U.u_mat, material);
    gl.uniform1f(U.u_morph, morph);
    gl.uniform1f(U.u_time, now);
    gl.uniform1f(U.u_strike_age, now - strikeTime);
    gl.uniform1f(U.u_mode_energy, energy);
    gl.uniform3fv(U.u_strike_pos, strikePos);
    gl.uniform1i(U.u_show_chladni, showChladni ? 1 : 0);
    gl.uniform1i(U.u_mode_vol, 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_3D, modeTex3D);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  requestAnimationFrame(renderLoop);
}

resize();
bootstrap();
requestAnimationFrame(renderLoop);
