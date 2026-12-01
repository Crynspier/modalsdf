# ModalSDF — Agent & Contributor Guide

## Architecture Invariants
- **Single-header C99 (`include/modalsdf.h`)**: Zero heap allocations (caller-provided scratch arena), zero external dependencies, strict C99 (`-Wall -Wextra -Werror -Wpedantic -Wconversion -Wshadow -fanalyzer`). Always zero-initialize `out_model` at entry to `msdf_build`.
- **Modularity**: Keep voxelization, connected-component BFS, adjacency building, LOBPCG stepping, and mode normalization in separate helpers (`CCN < 25`).
- **Wasm budget**: Keep all large arrays zero-initialized in `.bss` (never non-zero static initializers or huge stack arrays). `demo/modalsdf.wasm` must stay `< 20 KB`.
- **Audio thread safety**: Always use `AudioWorkletNode` (`demo/worklet.js`), never deprecated `ScriptProcessorNode`.

## Frontend Rules (`demo/`)
- Keep `demo/index.html`, `demo/styles.css`, `demo/app.js`, and `demo/worklet.js` cleanly separated; do not inline base64 `.wasm` blobs.
- Use `msdf_raymarch_pick` from Wasm for picking rather than duplicating SDF equations in JavaScript.
- Use Pointer Events, guard `if (!gl)` and `webglcontextlost`, and maintain `<label for>` + ARIA + keyboard triggers (`Space`, `[`, `]`).

## Required Verification Before Commit
```bash
cmake -S . -B build -G Ninja && cmake --build build && ctest --test-dir build --output-on-failure
cppcheck --enable=warning,performance,portability,style --error-exitcode=1 --std=c99 tests/test_modalsdf.c
cd wasm && cargo test && cargo clippy --target wasm32-unknown-unknown -- -D warnings && cargo build --release --target wasm32-unknown-unknown
python tools/build_demo.py && ruff check . && biome lint demo/ && htmlhint demo/index.html
```
