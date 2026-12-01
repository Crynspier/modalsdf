// Dedicated-thread AudioWorkletProcessor driving ModalSDF Wasm
class ModalSDFWorkletProcessor extends AudioWorkletProcessor {
  constructor(options) {
    super();
    this.ready = false;
    this.built = false;
    this.wasm = null;
    this.meterCounter = 0;
    this.pendingMessages = [];

    const wasmBytes = options.processorOptions?.wasmBytes;
    if (wasmBytes) {
      WebAssembly.instantiate(wasmBytes)
        .then(({ instance }) => {
          this.wasm = instance.exports;
          this.ready = true;
          this.port.postMessage({ type: "ready", sampleRate });
          const queued = this.pendingMessages;
          this.pendingMessages = [];
          for (const msg of queued) {
            this.handleMessage(msg);
          }
        })
        .catch((err) => {
          this.port.postMessage({ type: "error", message: String(err) });
        });
    }

    this.port.onmessage = (ev) => {
      if (!this.ready || !this.wasm) {
        this.pendingMessages.push(ev.data);
        return;
      }
      this.handleMessage(ev.data);
    };
  }

  handleMessage(d) {
    if (d.type === "build") {
      const t0 = Date.now();
      const cells = this.wasm.msdf_build_scene(
        d.shapeA,
        d.shapeB,
        d.morph,
        d.grid,
        d.modes,
        d.stiffness,
      );
      this.wasm.msdf_set_material(d.material, d.pitch, sampleRate);
      this.built = true;
      const n = this.wasm.msdf_get_num_modes();
      const freqs = Array.from(
        new Float32Array(this.wasm.memory.buffer, this.wasm.msdf_get_freqs_ptr(), n),
      );
      const volPtr = this.wasm.msdf_fill_mode_volume(d.viewMode || 0);
      const vol = new Uint8Array(
        this.wasm.memory.buffer,
        volPtr,
        d.grid * d.grid * d.grid,
      ).slice();
      this.port.postMessage({
        type: "built",
        cells,
        freqs,
        vol,
        grid: d.grid,
        ms: Date.now() - t0,
      });
    } else if (d.type === "material") {
      if (!this.built) return;
      this.wasm.msdf_set_material(d.material, d.pitch, sampleRate);
      const n = this.wasm.msdf_get_num_modes();
      const freqs = Array.from(
        new Float32Array(this.wasm.memory.buffer, this.wasm.msdf_get_freqs_ptr(), n),
      );
      this.port.postMessage({ type: "freqs", freqs });
    } else if (d.type === "modeVol") {
      if (!this.built) return;
      const volPtr = this.wasm.msdf_fill_mode_volume(d.modeIdx);
      const vol = new Uint8Array(
        this.wasm.memory.buffer,
        volPtr,
        d.grid * d.grid * d.grid,
      ).slice();
      this.port.postMessage({ type: "modeVol", vol, grid: d.grid });
    } else if (d.type === "strike") {
      if (!this.built) return;
      this.wasm.msdf_strike(d.x, d.y, d.z, d.impulse);
    } else if (d.type === "scrape") {
      if (!this.built) return;
      this.wasm.msdf_scrape(d.x, d.y, d.z, d.velocity, d.pressure);
    }
  }

  process(_inputs, outputs) {
    const out = outputs[0]?.[0];
    if (!this.ready || !this.built || !this.wasm || !out) return true;
    const ptr = this.wasm.msdf_render(out.length);
    const pcm = new Float32Array(this.wasm.memory.buffer, ptr, out.length);
    out.set(pcm);
    if (outputs[0].length > 1) {
      outputs[0][1].set(pcm);
    }
    this.meterCounter++;
    if (this.meterCounter >= 12) {
      this.meterCounter = 0;
      const n = this.wasm.msdf_get_num_modes();
      const amps = Array.from(
        new Float32Array(this.wasm.memory.buffer, this.wasm.msdf_get_amps_ptr(), n),
      );
      this.port.postMessage({ type: "amps", amps });
    }
    return true;
  }
}

registerProcessor("modalsdf-processor", ModalSDFWorkletProcessor);
