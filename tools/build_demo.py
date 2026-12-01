#!/usr/bin/env python3
"""Sync wasm/worklet.js and compiled Wasm into demo/ for GitHub Pages."""
import pathlib
import shutil

repo = pathlib.Path(__file__).resolve().parent.parent
shutil.copy2(repo / "wasm" / "worklet.js", repo / "demo" / "worklet.js")
wasm_src = (
    repo / "wasm" / "target" / "wasm32-unknown-unknown" / "release"
    / "modalsdf_wasm.wasm"
)
if wasm_src.exists():
    shutil.copy2(wasm_src, repo / "demo" / "modalsdf.wasm")
print("Synced demo/worklet.js and demo/modalsdf.wasm.")
