# ModalSDF

**Sub-20 KB, zero-dependency procedural modal audio engine directly from 2D & 3D Signed Distance Fields (SDFs).**

**[Live Interactive 3D Audio & Chladni Demo](https://crynspier.github.io/modalsdf/)**

Instead of shipping megabytes of static `.wav` samples, pass the exact same mathematical SDF $f(x, y, z) \le 0$ used for rendering. `ModalSDF` extracts the object's lowest vibrational eigenmodes via a matrix-free sparse stencil + preconditioned LOBPCG eigensolver and synthesizes realistic **strike-position-dependent ringing and surface scraping** in real time.

## Highlights

- **Single-header C99 (`include/modalsdf.h`)**: Zero external dependencies, zero heap allocations (caller-provided scratch arena).
- **15.35 KB `no_std` WebAssembly binary (`demo/modalsdf.wasm`) & AudioWorklet (`wasm/worklet.js`)**: Contains the full 3D voxelizer, connected-component BFS, matrix-free Neumann/biharmonic stiffness operator, preconditioned LOBPCG eigensolver, damped resonator bank, scrape exciter, and 3D Chladni volume packer, plus a standalone WebAudio `AudioWorkletProcessor` (`"modalsdf-processor"`).
- **Matrix-free biharmonic shell physics**: Blends scalar Neumann Laplacian $L$ with bending-stiff thin-shell stiffness $K = (1-\gamma)L + \gamma h^2 L^2$ for realistic metallic bell, crystal glass, ceramic, steel, and hardwood partials—without tetrahedral meshing or dense matrices.
- **Interactive WebGL2 + WebAudio playground (`demo/index.html`)**: Morph live between 5 raymarched 3D SDF shapes, click anywhere on the surface to strike it, drag to scrape it, and toggle animated **3D Chladni nodal mode overlays**.

## Quick Start (C99)

```c
#define MODALSDF_IMPLEMENTATION
#include "include/modalsdf.h"
#include <stdlib.h>

static float my_sphere_sdf(float x, float y, float z, void *ctx) {
    (void)ctx;
    return sqrtf(x*x + y*y + z*z) - 0.75f;
}

int main(void) {
    msdf_build_config cfg = { 16, 16, 16, -1,-1,-1, 1,1,1, 16, 35, 0.65f };
    size_t mb = msdf_model_buffer_bytes(2048, 16);
    size_t sb = msdf_scratch_bytes(16, 16, 16, 2048, 16);
    void *model_mem = malloc(mb), *scratch = malloc(sb);

    msdf_model model;
    msdf_build(&cfg, my_sphere_sdf, NULL, model_mem, mb, scratch, sb, &model);

    msdf_material bronze = msdf_get_material(MSDF_MAT_BRONZE);
    msdf_voice voice;
    msdf_voice_init(&voice, &model, &bronze, 48000.0f, 1.0f);
    msdf_voice_strike(&voice, &model, 0.7f, 0.0f, 0.0f, 1.0f);

    float pcm[512];
    msdf_voice_render(&voice, pcm, 512);
    free(model_mem); free(scratch);
    return 0;
}
```

## Verified Metrics

| Metric | Measured Result |
| :--- | :--- |
| **Compiled Wasm (`no_std`)** | **15,720 bytes (15.35 KB)** |
| **Analytical 2D `[0,1]^2` accuracy** | **0.57% max error** across lowest 7 Neumann modes |
| **Real-time 48 kHz audio cost** | **1.00 ms / 1s audio (0.10% of 1 CPU core)** |
| **Audio playback RAM** | **< 1 KB per voice** (`sizeof(msdf_voice)`) |

## Build & Verify

Prerequisites: CMake 3.16+ and a C99 compiler (link `-lm` on POSIX when compiling `include/modalsdf.h` directly); Rust with `rustup target add wasm32-unknown-unknown` and Python 3 for the Wasm and demo bundle.

```bash
# Run C99 analytical & 3D bell/tuning-fork verification suite (add -G Ninja if installed)
cmake -S . -B build && cmake --build build && ctest --test-dir build --output-on-failure

# Build sub-20 KB Wasm, update demo/modalsdf.wasm, and bundle standalone WebGL2 + WebAudio demo
cd wasm && cargo build --release --target wasm32-unknown-unknown && cd ..
cp wasm/target/wasm32-unknown-unknown/release/modalsdf_wasm.wasm demo/modalsdf.wasm
python tools/build_demo.py
```

## License

MIT — see [LICENSE](LICENSE).
