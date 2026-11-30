#![no_std]

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

const PI: f32 = 3.14159265358979323846;
const MAX_GRID: usize = 16;
const MAX_VOX: usize = MAX_GRID * MAX_GRID * MAX_GRID; // 4096
const MAX_CELLS: usize = 2048;
const MAX_MODES: usize = 16;
const MAX_B: usize = 18;
const MAX_S: usize = 54;
const PCM_BUF_LEN: usize = 2048;

// ---- Minimal no_std math (fast & exact enough for acoustics/eigenmodes) ----
#[inline]
fn absf(x: f32) -> f32 { if x < 0.0 { -x } else { x } }

#[inline]
fn maxf(a: f32, b: f32) -> f32 { if a > b { a } else { b } }

#[inline]
fn minf(a: f32, b: f32) -> f32 { if a < b { a } else { b } }

#[inline]
fn clampf(x: f32, lo: f32, hi: f32) -> f32 { maxf(lo, minf(hi, x)) }

#[inline]
fn sqrtf(x: f32) -> f32 {
    if x <= 0.0 { return 0.0; }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

#[inline]
fn expf(x: f32) -> f32 {
    // Range-reduced polynomial exp(x) accurate to ~1e-6 for x in [-20, 10]
    let xc = clampf(x, -20.0, 20.0);
    let k = (xc * 1.44269504 + if xc >= 0.0 { 0.5 } else { -0.5 }) as i32;
    let r = xc - (k as f32) * 0.69314718;
    let p = 1.0 + r * (1.0 + r * (0.5 + r * (0.16666667 + r * (0.04166667 + r * 0.00833333))));
    let bits = ((k + 127) as u32) << 23;
    p * f32::from_bits(bits)
}

#[inline]
fn sin_cos(mut x: f32) -> (f32, f32) {
    // Reduce to [-pi, pi]
    let two_pi = 2.0 * PI;
    let k = (x / two_pi) as i32;
    x -= (k as f32) * two_pi;
    if x > PI { x -= two_pi; }
    if x < -PI { x += two_pi; }
    // Reduce to [-pi/2, pi/2]
    let mut sign_c = 1.0;
    if x > 0.5 * PI { x = PI - x; sign_c = -1.0; }
    else if x < -0.5 * PI { x = -PI - x; sign_c = -1.0; }
    let x2 = x * x;
    let s = x * (1.0 + x2 * (-0.16666667 + x2 * (0.008333333 - x2 * 0.0001984127)));
    let c = sign_c * (1.0 + x2 * (-0.5 + x2 * (0.041666668 - x2 * 0.0013888889)));
    (s, c)
}

#[inline]
fn tanhf(x: f32) -> f32 {
    if x > 5.0 { return 1.0; }
    if x < -5.0 { return -1.0; }
    let e2 = expf(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

// ---- Parametric 3D SDF Library (matches WebGL2 raymarcher bit-for-bit!) ----
fn sd_box(x: f32, y: f32, z: f32, bx: f32, by: f32, bz: f32) -> f32 {
    let qx = absf(x) - bx;
    let qy = absf(y) - by;
    let qz = absf(z) - bz;
    let out = sqrtf(maxf(qx, 0.0) * maxf(qx, 0.0) + maxf(qy, 0.0) * maxf(qy, 0.0) + maxf(qz, 0.0) * maxf(qz, 0.0));
    out + minf(maxf(qx, maxf(qy, qz)), 0.0)
}

fn eval_shape(shape: i32, x: f32, y: f32, z: f32) -> f32 {
    match shape {
        0 => {
            // Bronze Bell (flared hollow shell + closed crown)
            let rxz = sqrtf(x * x + z * z);
            let t = clampf((y + 0.72) / 1.44, 0.0, 1.0);
            let target_r = 0.78 - 0.44 * t * t;
            let d_shell = absf(rxz - target_r) - 0.14;
            let d_y = absf(y) - 0.70;
            let d_body = maxf(d_shell, d_y);
            let d_crown = sqrtf(rxz * rxz + (y - 0.54) * (y - 0.54)) - 0.44;
            minf(d_body, d_crown)
        }
        1 => {
            // Singing Bowl (hollow hemisphere)
            let r = sqrtf(x * x + (y - 0.12) * (y - 0.12) + z * z);
            let d_shell = absf(r - 0.76) - 0.14;
            maxf(d_shell, y - 0.22)
        }
        2 => {
            // Tuning Fork (two prongs + U bridge + stem)
            let p1 = sd_box(x + 0.36, y - 0.22, z, 0.14, 0.58, 0.14);
            let p2 = sd_box(x - 0.36, y - 0.22, z, 0.14, 0.58, 0.14);
            let br = sd_box(x, y + 0.26, z, 0.50, 0.14, 0.14);
            let st = sd_box(x, y + 0.58, z, 0.14, 0.32, 0.14);
            minf(minf(p1, p2), minf(br, st))
        }
        3 => {
            // Slotted Chladni Plate (thin rectangular plate with acoustic slots)
            let plate = sd_box(x, y, z, 0.82, 0.15, 0.82);
            let slot1 = sd_box(x - 0.35, y, z, 0.10, 0.40, 0.42);
            let slot2 = sd_box(x + 0.35, y, z, 0.10, 0.40, 0.42);
            maxf(plate, -minf(slot1, slot2))
        }
        _ => {
            // Solid Sphere
            sqrtf(x * x + y * y + z * z) - 0.76
        }
    }
}

#[inline]
fn eval_scene_sdf(shape_a: i32, shape_b: i32, morph: f32, x: f32, y: f32, z: f32) -> f32 {
    if morph <= 0.001 || shape_a == shape_b {
        eval_shape(shape_a, x, y, z)
    } else if morph >= 0.999 {
        eval_shape(shape_b, x, y, z)
    } else {
        let a = eval_shape(shape_a, x, y, z);
        let b = eval_shape(shape_b, x, y, z);
        a * (1.0 - morph) + b * morph
    }
}

// ---- Static Zero-Allocation Engine State ----
struct Engine {
    grid: usize,
    num_cells: usize,
    num_modes: usize,
    stiffness_blend: f32,
    sample_rate: f32,
    voxel_to_cell: [i16; MAX_VOX],
    mask: [u8; MAX_VOX],
    bfs_q: [i16; MAX_VOX],
    cell_coords: [u8; MAX_CELLS * 3],
    cell_pos: [f32; MAX_CELLS * 3],
    nbr: [i16; MAX_CELLS * 6],
    deg: [u8; MAX_CELLS],
    eigenvalues: [f32; MAX_MODES],
    modes: [f32; MAX_MODES * MAX_CELLS],
    // LOBPCG scratch
    v_mat: [f32; MAX_S * MAX_CELLS],
    kv_mat: [f32; MAX_S * MAX_CELLS],
    x_next: [f32; MAX_B * MAX_CELLS],
    p_dir: [f32; MAX_B * MAX_CELLS],
    tmp1: [f32; MAX_CELLS],
    h_mat: [f32; MAX_S * MAX_S],
    q_mat: [f32; MAX_S * MAX_S],
    evals: [f32; MAX_S],
    // Audio voice
    freqs_hz: [f32; MAX_MODES],
    amps: [f32; MAX_MODES],
    cos_w: [f32; MAX_MODES],
    sin_w: [f32; MAX_MODES],
    gain: [f32; MAX_MODES],
    re: [f32; MAX_MODES],
    im: [f32; MAX_MODES],
    mallet_amp: f32,
    mallet_phase: f32,
    mallet_step: f32,
    rng: u32,
    scrape_lp: f32,
    pcm: [f32; PCM_BUF_LEN],
    vol_tex: [u8; MAX_VOX],
}

// Strictly zero-initialized so the entire static arena lives in .bss (0 bytes in .wasm file!)
static mut ENG: Engine = Engine {
    grid: 0, num_cells: 0, num_modes: 0, stiffness_blend: 0.0, sample_rate: 0.0,
    voxel_to_cell: [0; MAX_VOX], mask: [0; MAX_VOX], bfs_q: [0; MAX_VOX],
    cell_coords: [0; MAX_CELLS * 3], cell_pos: [0.0; MAX_CELLS * 3],
    nbr: [0; MAX_CELLS * 6], deg: [0; MAX_CELLS],
    eigenvalues: [0.0; MAX_MODES], modes: [0.0; MAX_MODES * MAX_CELLS],
    v_mat: [0.0; MAX_S * MAX_CELLS], kv_mat: [0.0; MAX_S * MAX_CELLS],
    x_next: [0.0; MAX_B * MAX_CELLS], p_dir: [0.0; MAX_B * MAX_CELLS],
    tmp1: [0.0; MAX_CELLS],
    h_mat: [0.0; MAX_S * MAX_S], q_mat: [0.0; MAX_S * MAX_S], evals: [0.0; MAX_S],
    freqs_hz: [0.0; MAX_MODES], amps: [0.0; MAX_MODES],
    cos_w: [0.0; MAX_MODES], sin_w: [0.0; MAX_MODES], gain: [0.0; MAX_MODES],
    re: [0.0; MAX_MODES], im: [0.0; MAX_MODES],
    mallet_amp: 0.0, mallet_phase: 0.0, mallet_step: 0.0, rng: 0, scrape_lp: 0.0,
    pcm: [0.0; PCM_BUF_LEN], vol_tex: [0; MAX_VOX],
};

fn apply_lap(e: &Engine, inv_h2: f32, x: &[f32], y: &mut [f32]) {
    let n = e.num_cells;
    for i in 0..n {
        let mut acc = (e.deg[i] as f32) * x[i];
        let base = i * 6;
        for k in 0..6 {
            let j = e.nbr[base + k];
            if j >= 0 { acc -= x[j as usize]; }
        }
        y[i] = acc * inv_h2;
    }
}

fn apply_k(e: &Engine, h: f32, x: &[f32], y: &mut [f32], tmp: &mut [f32]) {
    let inv_h2 = 1.0 / (h * h);
    if e.stiffness_blend <= 1e-5 {
        apply_lap(e, inv_h2, x, y);
        return;
    }
    apply_lap(e, inv_h2, x, tmp);
    apply_lap(e, inv_h2, tmp, y);
    let c1 = 1.0 - e.stiffness_blend;
    let c2 = e.stiffness_blend * h * h;
    for i in 0..e.num_cells {
        y[i] = c1 * tmp[i] + c2 * y[i];
    }
}

fn precondition(e: &Engine, inv_h2: f32, r: &[f32], w: &mut [f32]) {
    let n = e.num_cells;
    for i in 0..n {
        let d = (e.deg[i] as f32) * inv_h2 + 0.08 * inv_h2;
        w[i] = r[i] / d;
    }
    let omega = 1.25;
    for _ in 0..2 {
        for i in 0..n {
            let d = (e.deg[i] as f32) * inv_h2 + 0.08 * inv_h2;
            let mut sum = 0.0;
            let base = i * 6;
            for k in 0..6 {
                let j = e.nbr[base + k];
                if j >= 0 { sum += w[j as usize]; }
            }
            w[i] = (1.0 - omega) * w[i] + omega * ((r[i] + inv_h2 * sum) / d);
        }
        for i in (0..n).rev() {
            let d = (e.deg[i] as f32) * inv_h2 + 0.08 * inv_h2;
            let mut sum = 0.0;
            let base = i * 6;
            for k in 0..6 {
                let j = e.nbr[base + k];
                if j >= 0 { sum += w[j as usize]; }
            }
            w[i] = (1.0 - omega) * w[i] + omega * ((r[i] + inv_h2 * sum) / d);
        }
    }
}

fn zero_mean(v: &mut [f32], n: usize) {
    let mut s = 0.0_f64;
    for i in 0..n { s += v[i] as f64; }
    let m = (s / (n as f64)) as f32;
    for i in 0..n { v[i] -= m; }
}

fn dot(a: &[f32], b: &[f32], n: usize) -> f32 {
    let mut s = 0.0_f64;
    for i in 0..n { s += (a[i] as f64) * (b[i] as f64); }
    s as f32
}

fn ortho_col(v_mat: &mut [f32], n: usize, k: usize, v: &mut [f32]) -> bool {
    zero_mean(v, n);
    for _ in 0..2 {
        for j in 0..k {
            let vj = &v_mat[j * n..(j + 1) * n];
            let d = dot(vj, v, n);
            for i in 0..n { v[i] -= d * vj[i]; }
        }
        zero_mean(v, n);
    }
    let nrm = sqrtf(dot(v, v, n));
    if nrm < 1e-6 { return false; }
    let inv = 1.0 / nrm;
    let dst = &mut v_mat[k * n..(k + 1) * n];
    for i in 0..n { dst[i] = v[i] * inv; }
    true
}

fn jacobi_sym(h: &mut [f32], q: &mut [f32], evals: &mut [f32], n: usize) {
    for i in 0..(n * n) { q[i] = 0.0; }
    for i in 0..n { q[i * n + i] = 1.0; }
    for _ in 0..24 {
        let mut off = 0.0;
        for p in 0..n {
            for r in (p + 1)..n {
                let v = h[p * n + r];
                off += v * v;
            }
        }
        if off < 1e-10 { break; }
        for p in 0..n {
            for r in (p + 1)..n {
                let hpq = h[p * n + r];
                if absf(hpq) < 1e-9 { continue; }
                let hpp = h[p * n + p];
                let hqq = h[r * n + r];
                let tau = (hqq - hpp) / (2.0 * hpq);
                let t = if tau >= 0.0 { 1.0 / (tau + sqrtf(1.0 + tau * tau)) }
                        else { -1.0 / (-tau + sqrtf(1.0 + tau * tau)) };
                let c = 1.0 / sqrtf(1.0 + t * t);
                let s = t * c;
                h[p * n + p] = hpp - t * hpq;
                h[r * n + r] = hqq + t * hpq;
                h[p * n + r] = 0.0;
                h[r * n + p] = 0.0;
                for k in 0..n {
                    if k == p || k == r { continue; }
                    let hkp = h[k * n + p];
                    let hkr = h[k * n + r];
                    let nkp = c * hkp - s * hkr;
                    let nkr = s * hkp + c * hkr;
                    h[k * n + p] = nkp; h[p * n + k] = nkp;
                    h[k * n + r] = nkr; h[r * n + k] = nkr;
                }
                for k in 0..n {
                    let qkp = q[k * n + p];
                    let qkr = q[k * n + r];
                    q[k * n + p] = c * qkp - s * qkr;
                    q[k * n + r] = s * qkp + c * qkr;
                }
            }
        }
    }
    for i in 0..n { evals[i] = h[i * n + i]; }
    for i in 0..n.saturating_sub(1) {
        let mut best = i;
        for j in (i + 1)..n {
            if evals[j] < evals[best] { best = j; }
        }
        if best != i {
            let t = evals[i]; evals[i] = evals[best]; evals[best] = t;
            for k in 0..n {
                let u = q[k * n + i]; q[k * n + i] = q[k * n + best]; q[k * n + best] = u;
            }
        }
    }
}

fn nearest_cell(e: &Engine, x: f32, y: f32, z: f32) -> usize {
    let mut best = 0usize;
    let mut best_d2 = 1e30_f32;
    for i in 0..e.num_cells {
        let dx = e.cell_pos[i * 3] - x;
        let dy = e.cell_pos[i * 3 + 1] - y;
        let dz = e.cell_pos[i * 3 + 2] - z;
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < best_d2 { best_d2 = d2; best = i; }
    }
    best
}

#[no_mangle]
pub extern "C" fn msdf_build_scene(shape_a: i32, shape_b: i32, morph: f32, grid_in: i32, num_modes_in: i32, stiffness_blend: f32) -> i32 {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        let g = clampf(grid_in as f32, 8.0, MAX_GRID as f32) as usize;
        e.grid = g;
        e.stiffness_blend = clampf(stiffness_blend, 0.0, 1.0);
        let h = 2.0 / (g as f32);
        let total = g * g * g;

        for iz in 0..g {
            let wz = -1.0 + (iz as f32 + 0.5) * h;
            for iy in 0..g {
                let wy = -1.0 + (iy as f32 + 0.5) * h;
                for ix in 0..g {
                    let wx = -1.0 + (ix as f32 + 0.5) * h;
                    let idx = (iz * g + iy) * g + ix;
                    e.mask[idx] = if eval_scene_sdf(shape_a, shape_b, morph, wx, wy, wz) <= 0.0 { 1 } else { 0 };
                    e.voxel_to_cell[idx] = -1;
                }
            }
        }

        // Largest 6-connected interior component
        const D6: [[i32; 3]; 6] = [[-1,0,0],[1,0,0],[0,-1,0],[0,1,0],[0,0,-1],[0,0,1]];
        let mut best_count = 0usize;
        let mut best_seed = -1i32;
        for v in 0..total {
            if e.mask[v] != 1 { continue; }
            let mut head = 0usize;
            let mut tail = 0usize;
            e.bfs_q[tail] = v as i16; tail += 1;
            e.mask[v] = 2;
            while head < tail {
                let cur = e.bfs_q[head] as usize; head += 1;
                let ix = (cur % g) as i32;
                let iy = ((cur / g) % g) as i32;
                let iz = (cur / (g * g)) as i32;
                for d in D6.iter() {
                    let nx = ix + d[0]; let ny = iy + d[1]; let nz = iz + d[2];
                    if nx < 0 || nx >= g as i32 || ny < 0 || ny >= g as i32 || nz < 0 || nz >= g as i32 { continue; }
                    let ni = ((nz as usize) * g + (ny as usize)) * g + (nx as usize);
                    if e.mask[ni] == 1 {
                        e.mask[ni] = 2;
                        e.bfs_q[tail] = ni as i16; tail += 1;
                    }
                }
            }
            if tail > best_count { best_count = tail; best_seed = v as i32; }
        }
        if best_count < 8 || best_seed < 0 || best_count > MAX_CELLS { return 0; }

        {
            let mut head = 0usize;
            let mut tail = 0usize;
            e.bfs_q[tail] = best_seed as i16; tail += 1;
            e.mask[best_seed as usize] = 3;
            while head < tail {
                let cur = e.bfs_q[head] as usize; head += 1;
                let ix = (cur % g) as i32;
                let iy = ((cur / g) % g) as i32;
                let iz = (cur / (g * g)) as i32;
                for d in D6.iter() {
                    let nx = ix + d[0]; let ny = iy + d[1]; let nz = iz + d[2];
                    if nx < 0 || nx >= g as i32 || ny < 0 || ny >= g as i32 || nz < 0 || nz >= g as i32 { continue; }
                    let ni = ((nz as usize) * g + (ny as usize)) * g + (nx as usize);
                    if e.mask[ni] == 2 {
                        e.mask[ni] = 3;
                        e.bfs_q[tail] = ni as i16; tail += 1;
                    }
                }
            }
        }

        let mut ci = 0usize;
        for iz in 0..g {
            let wz = -1.0 + (iz as f32 + 0.5) * h;
            for iy in 0..g {
                let wy = -1.0 + (iy as f32 + 0.5) * h;
                for ix in 0..g {
                    let wx = -1.0 + (ix as f32 + 0.5) * h;
                    let idx = (iz * g + iy) * g + ix;
                    if e.mask[idx] == 3 {
                        e.voxel_to_cell[idx] = ci as i16;
                        e.cell_coords[ci * 3] = ix as u8;
                        e.cell_coords[ci * 3 + 1] = iy as u8;
                        e.cell_coords[ci * 3 + 2] = iz as u8;
                        e.cell_pos[ci * 3] = wx;
                        e.cell_pos[ci * 3 + 1] = wy;
                        e.cell_pos[ci * 3 + 2] = wz;
                        ci += 1;
                    }
                }
            }
        }
        e.num_cells = ci;
        let n = ci;

        for i in 0..n {
            let ix = e.cell_coords[i * 3] as i32;
            let iy = e.cell_coords[i * 3 + 1] as i32;
            let iz = e.cell_coords[i * 3 + 2] as i32;
            let mut dg = 0u8;
            for d in 0..6 {
                let nx = ix + D6[d][0]; let ny = iy + D6[d][1]; let nz = iz + D6[d][2];
                let mut nb = -1i16;
                if nx >= 0 && nx < g as i32 && ny >= 0 && ny < g as i32 && nz >= 0 && nz < g as i32 {
                    nb = e.voxel_to_cell[((nz as usize) * g + (ny as usize)) * g + (nx as usize)];
                }
                e.nbr[i * 6 + d] = nb;
                if nb >= 0 { dg += 1; }
            }
            e.deg[i] = dg;
        }

        let mut m = clampf(num_modes_in as f32, 4.0, MAX_MODES as f32) as usize;
        if m > n - 2 { m = n - 2; }
        let mut b = m + 2;
        if b > MAX_B { b = MAX_B; }
        if b > n - 1 { b = n - 1; }
        let s_max = 3 * b;

        let mut rng = 0x9e3779b9u32;
        let mut n_init = 0usize;
        for k in 0..b {
            for i in 0..n {
                let px = e.cell_pos[i * 3];
                let py = e.cell_pos[i * 3 + 1];
                let pz = e.cell_pos[i * 3 + 2];
                rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5;
                let r = ((rng & 0xffff) as f32) / 32768.0 - 1.0;
                let smooth = match k {
                    0 => px, 1 => py, 2 => pz, 3 => px * px - pz * pz,
                    4 => px * pz, 5 => px * py, 6 => py * pz,
                    _ => {
                        let (_, c) = sin_cos((k as f32 + 1.0) * (px + 0.7 * py) * 1.9 + pz * 1.3);
                        c
                    }
                };
                e.tmp1[i] = smooth + 0.15 * r;
            }
            if ortho_col(&mut e.v_mat, n, n_init, &mut e.tmp1) { n_init += 1; }
        }
        b = n_init;
        if m > b { m = b; }

        let inv_h2 = 1.0 / (h * h);
        let mut lam = [0.0_f32; MAX_B];
        for k in 0..b {
            let mut xk = [0.0_f32; MAX_CELLS];
            xk[..n].copy_from_slice(&e.v_mat[k * n..(k + 1) * n]);
            let mut yk = [0.0_f32; MAX_CELLS];
            let mut tp = [0.0_f32; MAX_CELLS];
            apply_k(e, h, &xk[..n], &mut yk[..n], &mut tp[..n]);
            e.kv_mat[k * n..(k + 1) * n].copy_from_slice(&yk[..n]);
            lam[k] = dot(&xk[..n], &yk[..n], n);
        }

        let mut has_p = false;
        for iter in 0..22 {
            let mut ncols = b;
            let mut max_res = 0.0_f32;
            for k in 0..b {
                let lk = lam[k];
                let mut r2 = 0.0_f64;
                for i in 0..n {
                    let ri = e.kv_mat[k * n + i] - lk * e.v_mat[k * n + i];
                    e.tmp1[i] = ri;
                    r2 += (ri as f64) * (ri as f64);
                }
                let rel = sqrtf(r2 as f32) / (absf(lk) + 1e-4);
                if k < m && rel > max_res { max_res = rel; }
                if rel < 2.5e-3 && iter > 3 { continue; }
                let mut w = [0.0_f32; MAX_CELLS];
                precondition(e, inv_h2, &e.tmp1[..n], &mut w[..n]);
                if ncols < s_max && ortho_col(&mut e.v_mat, n, ncols, &mut w[..n]) {
                    let mut xk = [0.0_f32; MAX_CELLS];
                    xk[..n].copy_from_slice(&e.v_mat[ncols * n..(ncols + 1) * n]);
                    let mut yk = [0.0_f32; MAX_CELLS];
                    let mut tp = [0.0_f32; MAX_CELLS];
                    apply_k(e, h, &xk[..n], &mut yk[..n], &mut tp[..n]);
                    e.kv_mat[ncols * n..(ncols + 1) * n].copy_from_slice(&yk[..n]);
                    ncols += 1;
                }
            }
            if max_res < 3e-3 && iter >= 5 { break; }

            if has_p {
                for k in 0..b {
                    let mut p = [0.0_f32; MAX_CELLS];
                    p[..n].copy_from_slice(&e.p_dir[k * n..(k + 1) * n]);
                    if ncols < s_max && ortho_col(&mut e.v_mat, n, ncols, &mut p[..n]) {
                        let mut xk = [0.0_f32; MAX_CELLS];
                        xk[..n].copy_from_slice(&e.v_mat[ncols * n..(ncols + 1) * n]);
                        let mut yk = [0.0_f32; MAX_CELLS];
                        let mut tp = [0.0_f32; MAX_CELLS];
                        apply_k(e, h, &xk[..n], &mut yk[..n], &mut tp[..n]);
                        e.kv_mat[ncols * n..(ncols + 1) * n].copy_from_slice(&yk[..n]);
                        ncols += 1;
                    }
                }
            }

            for i in 0..ncols {
                for j in i..ncols {
                    let hij = dot(&e.v_mat[i * n..(i + 1) * n], &e.kv_mat[j * n..(j + 1) * n], n);
                    e.h_mat[i * ncols + j] = hij;
                    e.h_mat[j * ncols + i] = hij;
                }
            }
            jacobi_sym(&mut e.h_mat, &mut e.q_mat, &mut e.evals, ncols);

            for k in 0..b {
                for i in 0..n { e.x_next[k * n + i] = 0.0; e.p_dir[k * n + i] = 0.0; }
                for c in 0..ncols {
                    let qck = e.q_mat[c * ncols + k];
                    if absf(qck) < 1e-8 { continue; }
                    for i in 0..n {
                        let vci = e.v_mat[c * n + i];
                        e.x_next[k * n + i] += qck * vci;
                        if c >= b { e.p_dir[k * n + i] += qck * vci; }
                    }
                }
                lam[k] = maxf(e.evals[k], 1e-6);
            }
            has_p = true;

            for k in 0..b {
                let mut xk = [0.0_f32; MAX_CELLS];
                xk[..n].copy_from_slice(&e.x_next[k * n..(k + 1) * n]);
                ortho_col(&mut e.v_mat, n, k, &mut xk[..n]);
                xk[..n].copy_from_slice(&e.v_mat[k * n..(k + 1) * n]);
                let mut yk = [0.0_f32; MAX_CELLS];
                let mut tp = [0.0_f32; MAX_CELLS];
                apply_k(e, h, &xk[..n], &mut yk[..n], &mut tp[..n]);
                e.kv_mat[k * n..(k + 1) * n].copy_from_slice(&yk[..n]);
                lam[k] = maxf(dot(&xk[..n], &yk[..n], n), 1e-6);
            }
        }

        e.num_modes = m;
        for k in 0..m {
            e.eigenvalues[k] = maxf(lam[k], 1e-6);
            let mut max_a = 1e-6_f32;
            for i in 0..n { max_a = maxf(max_a, absf(e.v_mat[k * n + i])); }
            let mut sign = 1.0;
            for i in 0..n {
                if absf(e.v_mat[k * n + i]) > 0.25 * max_a {
                    sign = if e.v_mat[k * n + i] >= 0.0 { 1.0 } else { -1.0 };
                    break;
                }
            }
            let sc = sign / max_a;
            for i in 0..n { e.modes[k * n + i] = e.v_mat[k * n + i] * sc; }
        }
        n as i32
    }
}

#[no_mangle]
pub extern "C" fn msdf_set_material(preset: i32, pitch_scale: f32, sample_rate: f32) {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        if e.rng == 0 { e.rng = 0x243f6a88; }
        e.sample_rate = maxf(sample_rate, 8000.0);
        let (ws, da, db, bright) = match preset {
            1 => (2400.0_f32, 0.65_f32, 1.6e-8_f32, 1.45_f32), // Glass
            2 => (2950.0,     0.48,     1.1e-8,     1.60),     // Steel
            3 => (1950.0,     1.60,     5.5e-8,     1.15),     // Ceramic
            4 => (1150.0,     7.20,     4.2e-7,     0.75),     // Hardwood
            _ => (1680.0,     0.52,     2.4e-8,     1.25),     // Bronze
        };
        let ps = maxf(pitch_scale, 0.1);
        let nyq = 0.45 * e.sample_rate;
        let base_norm = 1.0 / sqrtf(e.num_modes as f32 + 1.0);
        for k in 0..e.num_modes {
            let freq = clampf((ws * ps * sqrtf(e.eigenvalues[k])) / (2.0 * PI), 45.0, nyq);
            let w_rad = 2.0 * PI * freq;
            let damp = maxf(da + db * w_rad * w_rad, 0.15);
            let r = expf(-damp / e.sample_rate);
            let (s, c) = sin_cos(w_rad / e.sample_rate);
            e.freqs_hz[k] = freq;
            e.cos_w[k] = r * c;
            e.sin_w[k] = r * s;
            let roll = 1.0 + 0.25 * (bright - 1.0) * (k as f32 / 8.0);
            e.gain[k] = base_norm * maxf(roll, 0.2) / (1.0 + 0.08 * (k as f32));
        }
    }
}

#[no_mangle]
pub extern "C" fn msdf_strike(x: f32, y: f32, z: f32, impulse: f32) {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        if e.num_cells == 0 { return; }
        let cell = nearest_cell(e, x, y, z);
        for k in 0..e.num_modes {
            let phi = e.modes[k * e.num_cells + cell];
            e.im[k] += impulse * phi * e.gain[k];
        }
        e.mallet_amp = 0.22 * absf(impulse);
        e.mallet_phase = 0.0;
        e.mallet_step = PI / (0.0012 * e.sample_rate);
    }
}

#[no_mangle]
pub extern "C" fn msdf_scrape(x: f32, y: f32, z: f32, velocity: f32, pressure: f32) {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        if e.num_cells == 0 { return; }
        let cell = nearest_cell(e, x, y, z);
        e.rng ^= e.rng << 13; e.rng ^= e.rng >> 17; e.rng ^= e.rng << 5;
        let white = ((e.rng & 0xffff) as f32) / 32768.0 - 1.0;
        e.scrape_lp = 0.65 * e.scrape_lp + 0.35 * white;
        let excit = 0.14 * pressure * velocity * (white - 0.5 * e.scrape_lp);
        for k in 0..e.num_modes {
            let phi = e.modes[k * e.num_cells + cell];
            e.im[k] += excit * phi * e.gain[k];
        }
    }
}

#[no_mangle]
pub extern "C" fn msdf_render(num_samples: i32) -> *const f32 {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        let n = clampf(num_samples as f32, 1.0, PCM_BUF_LEN as f32) as usize;
        let m = e.num_modes;
        for i in 0..n {
            let mut acc = 0.0_f32;
            for k in 0..m {
                let re = e.re[k]; let im = e.im[k];
                let c = e.cos_w[k]; let s = e.sin_w[k];
                let nre = c * re - s * im;
                let nim = s * re + c * im;
                e.re[k] = nre; e.im[k] = nim;
                acc += nre;
            }
            if e.mallet_amp > 1e-5 {
                e.rng ^= e.rng << 13; e.rng ^= e.rng >> 17; e.rng ^= e.rng << 5;
                let noise = ((e.rng & 0xffff) as f32) / 32768.0 - 1.0;
                let (env, _) = sin_cos(e.mallet_phase);
                acc += e.mallet_amp * env * (0.65 + 0.35 * noise);
                e.mallet_phase += e.mallet_step;
                if e.mallet_phase >= PI { e.mallet_amp = 0.0; }
            }
            e.pcm[i] = tanhf(acc);
        }
        for k in 0..m {
            e.amps[k] = sqrtf(e.re[k] * e.re[k] + e.im[k] * e.im[k]);
        }
        e.pcm.as_ptr()
    }
}

#[no_mangle]
pub extern "C" fn msdf_fill_mode_volume(mode_idx: i32) -> *const u8 {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        let g = e.grid;
        let total = g * g * g;
        for i in 0..total { e.vol_tex[i] = 128; }
        let k = clampf(mode_idx as f32, 0.0, (e.num_modes.saturating_sub(1)) as f32) as usize;
        if e.num_modes > 0 {
            let n = e.num_cells;
            // Fill active cells, then dilate 1 voxel outward so surface raymarch hits sample cleanly!
            for idx in 0..total {
                let c = e.voxel_to_cell[idx];
                if c >= 0 {
                    let v = e.modes[k * n + (c as usize)];
                    e.vol_tex[idx] = clampf((v * 0.5 + 0.5) * 255.0, 0.0, 255.0) as u8;
                }
            }
            const D6: [[i32; 3]; 6] = [[-1,0,0],[1,0,0],[0,-1,0],[0,1,0],[0,0,-1],[0,0,1]];
            for iz in 0..g {
                for iy in 0..g {
                    for ix in 0..g {
                        let idx = (iz * g + iy) * g + ix;
                        if e.voxel_to_cell[idx] >= 0 { continue; }
                        let mut sum = 0.0_f32;
                        let mut cnt = 0.0_f32;
                        for d in D6.iter() {
                            let nx = ix as i32 + d[0]; let ny = iy as i32 + d[1]; let nz = iz as i32 + d[2];
                            if nx < 0 || nx >= g as i32 || ny < 0 || ny >= g as i32 || nz < 0 || nz >= g as i32 { continue; }
                            let ni = ((nz as usize) * g + (ny as usize)) * g + (nx as usize);
                            let c = e.voxel_to_cell[ni];
                            if c >= 0 {
                                sum += e.modes[k * n + (c as usize)];
                                cnt += 1.0;
                            }
                        }
                        if cnt > 0.0 {
                            let v = sum / cnt;
                            e.vol_tex[idx] = clampf((v * 0.5 + 0.5) * 255.0, 0.0, 255.0) as u8;
                        }
                    }
                }
            }
        }
        e.vol_tex.as_ptr()
    }
}

#[no_mangle]
pub extern "C" fn msdf_get_freqs_ptr() -> *const f32 {
    unsafe { (*core::ptr::addr_of!(ENG)).freqs_hz.as_ptr() }
}

#[no_mangle]
pub extern "C" fn msdf_get_amps_ptr() -> *const f32 {
    unsafe { (*core::ptr::addr_of!(ENG)).amps.as_ptr() }
}

#[no_mangle]
pub extern "C" fn msdf_get_num_modes() -> i32 {
    unsafe { (*core::ptr::addr_of!(ENG)).num_modes as i32 }
}
