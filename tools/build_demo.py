#!/usr/bin/env python3
"""Bundle demo/modalsdf.wasm into standalone demo/index.html."""
import base64
import pathlib

repo = pathlib.Path(__file__).resolve().parent.parent
tpl = (repo / "demo" / "template.html").read_text(encoding="utf-8")
wasm_b64 = base64.b64encode((repo / "demo" / "modalsdf.wasm").read_bytes()).decode("ascii")
out = tpl.replace("__MODALSDF_WASM_BASE64__", wasm_b64)
(repo / "demo" / "index.html").write_text(out, encoding="utf-8", newline="\n")
print(f"Built standalone ModalSDF demo/index.html ({len(out):,} bytes)")
