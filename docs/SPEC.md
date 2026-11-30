# ModalSDF — Sub-20 KB Procedural Modal Audio Engine Directly from Signed Distance Fields

## 1. Name and Concept
**`ModalSDF`** is a sub-20 KB, zero-dependency procedural audio engine that synthesizes physically grounded **impact, ringing, and friction sounds directly from any 2D or 3D Signed Distance Field (SDF)**. Instead of playing `.wav` samples or manually tuning synthesizers, you pass the exact same mathematical SDF $f(x, y, z)$ used for rendering; `ModalSDF` extracts the object's vibrational eigenmodes and plays strike-location-dependent audio in real time.

---

## 2. Originality & Competitive Verification
* **Verification Date:** November 30, 2026
* **Qualification Status:** **QUALIFIES — Condition 1 (No meaningful existing equivalent)**

### Existing Projects Discovered
1. **Creative Sound Modeling with Signed Distance Fields** (MuC 2022, `https://dl.gi.de/bitstreams/0ec55474-7569-41ef-91e8-9f0a606f178a/download`)
   * **Status:** Academic paper / prototype (2022).
   * **Overlap:** Uses 3D SDFs to generate sound.
   * **Difference:** Uses *scanned wavetable synthesis* (slicing the SDF with a moving plane to form a raw waveform), not physical vibrational eigenmode analysis or impact/resonance synthesis.
2. **Learning-based Modal Sound Synthesis with Acoustic Transfer** (arXiv:2108.07425) & **Differentiable Modal Synthesis for Physical Modeling of Planar** (arXiv:2407.05516, July 2024)
   * **Status:** Active academic research domain.
   * **Overlap:** Physically-based modal sound synthesis using eigenvalues and damped sinusoids.
   * **Difference:** Relies on heavy tetrahedral meshing, full FEM stiffness matrices, or neural networks (PyTorch/CUDA) rather than a sub-20 KB, zero-dependency, matrix-free SDF stencil solver.
3. **Steam Audio / Resonance Audio / Faust / Pure Data**
   * **Status:** Actively maintained industry/DSP tools.
   * **Overlap:** Game audio physics or modal resonator banks.
   * **Difference:** Steam/Resonance handle *acoustic propagation* (reverb/occlusion), not object synthesis; Faust/Pd require manually supplied resonant frequencies rather than automatically solving eigenmodes of arbitrary user-supplied 3D SDFs.

### Why `ModalSDF` Is Different
It bridges **implicit SDF geometry** directly to **modal physics audio** using a tiny, grid-masked finite-difference Laplacian/elasticity stencil and a lightweight matrix-free Lanczos eigensolver—eliminating mesh generation, tetrahedralization, and external linear algebra libraries entirely.

---

## 3. Purpose and Usefulness
* **Problem solved:** Procedural 3D worlds and tiny interactive apps (WebGL demos, 64K intros, indie games, CAD/sculpting tools) can represent complex shapes in bytes using SDFs, yet still rely on megabytes of static `.wav` files that do not react when an object's shape or dimensions change.
* **Target audience:** Demoscene developers, WebGL/WebGPU creative coders, procedural game developers, and audio DSP researchers.

---

## 4. Technical Approach
1. **Sparse Interior Voxelization:** Evaluate $f(x, y, z) \le 0$ on a coarse bounding grid ($16^3$ to $24^3$, yielding $N \approx 400\text{–}3,000$ interior cells). Store only active interior cells and their 6-neighbor indices in a compact sparse array.
2. **Matrix-Free Operator:** Define a discrete Helmholtz / scalar wave or simplified Navier-Cauchy stiffness operator $K$ directly as a stencil over the active interior cells (with free-boundary Neumann conditions where a neighbor lies outside $f > 0$). No dense $N \times N$ matrix is ever allocated.
3. **Micro-Eigensolver:** Run a small Block Lanczos / LOBPCG iteration (25–40 iterations) with lightweight Gram-Schmidt reorthogonalization to extract the lowest $M = 12\text{–}24$ non-zero eigenvalues $\lambda_k$ and eigenvectors $\phi_k$:
   * Mode frequency: $\omega_k = c_{\text{mat}} \sqrt{\lambda_k}$
   * Rayleigh damping: $d_k = \alpha + \beta \omega_k^2$
4. **Strike-Position-Dependent Synthesis:** When an impact occurs at surface point $\mathbf{p}$ with impulse $J$, sample the nearest interior cell $i$ and excite each mode $k$ by amplitude $A_k = J \cdot \phi_k[i]$. Render audio in real time using $M$ parallel 2nd-order IIR damped sinusoid resonators (4 multiplies + 3 adds per mode per sample).

---

## 5. Recommended Technology
* **Core engine:** **C99** or **Rust (`no_std`)** compiled to native or **WebAssembly (Wasm)** with a WebAudio `AudioWorkletProcessor` wrapper.
* **Why this stack:** Deterministic floating-point math, zero heap fragmentation (uses a single caller-provided scratch arena), and trivial integration into both native game engines and browser audio pipelines.

---

## 6. Resource Requirements
*Assumptions: $20^3$ grid (~1,500 active voxels), 16 extracted vibrational modes, 48 kHz mono/stereo output.*

| Metric | Realistic Estimate | Aspirational Target |
| :--- | :--- | :--- |
| **Source code** | 700–1,100 lines (~28 KB) | Under 500 lines (~15 KB) |
| **Compressed distribution** | 8–14 KB | Under 6 KB |
| **Compiled binary / Wasm** | 12–22 KB | Under 10 KB |
| **RAM (precomputation)** | 120–300 KB scratch arena | Under 64 KB |
| **RAM (audio playback)** | < 2 KB per object | < 512 B per object |
| **CPU (precomputation)** | 15–50 ms (one-time per shape edit) | Under 10 ms (SIMD) |
| **CPU (playback)** | < 0.3% of 1 core per sounding object | < 0.1% of 1 core |
| **GPU requirements** | None (pure CPU/Wasm) | Optional WebGL visual preview |

---

## 7. Demonstration
A single-page WebGL2 + WebAudio playground:
* A raymarched 3D SDF object floats on screen with sliders to morph its geometry (solid sphere $\leftrightarrow$ hollow bowl $\leftrightarrow$ bell $\leftrightarrow$ tuning fork $\leftrightarrow$ slotted plate) and a material selector (glass, bronze, steel, hardwood, ceramic).
* **Click anywhere on the 3D surface to strike it, or drag across it to scrape it.** The sound changes realistically depending on *where* you hit (edge vs. center, rim vs. base).
* Toggle **"Show Vibration Modes"** to overlay the computed eigenvector $\phi_k$ directly onto the 3D surface as animated nodal lines (3D Chladni patterns).

---

## 8. Distribution
* Single-header C library (`modalsdf.h`).
* npm/Wasm AudioWorklet package for web creative coders.
* Standalone interactive demo hosted on GitHub Pages.

---

## 9. Development Difficulty & MVP
* **Complexity:** High mathematically (numerical linear algebra + acoustics); moderate systems engineering.
* **Hardest components:** Ensuring Lanczos convergence without orthogonality loss and cleanly filtering out rigid-body zero-eigenvalue modes.
* **Minimum Viable Prototype (MVP):** A 2D SDF version ($24 \times 24$ plate with arbitrary cutouts), computing 8 modes via power iteration with deflation, outputting a 44.1 kHz `.wav` file when struck at $(x, y)$.

---

## 10. Long-Term Potential
Could establish a distinct niche in **procedural audio for implicit-geometry ecosystems** (Shadertoy-style tools, Wasm micro-games, CAD haptics/acoustics previews, and demoscene tooling).