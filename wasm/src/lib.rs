#![no_std]

use core::f32::consts::{LN_2, LOG2_E, PI};

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

const MAX_GRID: usize = 16;
const MAX_VOX: usize = MAX_GRID * MAX_GRID * MAX_GRID;
const MAX_CELLS: usize = 2048;
const MAX_MODES: usize = 16;
const MAX_B: usize = 18;
const MAX_S: usize = 54;
const PCM_BUF_LEN: usize = 2048;
const D6: [[i32; 3]; 6] = [
    [-1, 0, 0],
    [1, 0, 0],
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
];

#[inline]
fn absf(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn maxf(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn minf(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn clampf(x: f32, lo: f32, hi: f32) -> f32 {
    maxf(lo, minf(hi, x))
}

#[inline]
fn sqrtf(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

#[inline]
fn expf(x: f32) -> f32 {
    let xc = clampf(x, -20.0, 20.0);
    let k = (xc * LOG2_E + if xc >= 0.0 { 0.5 } else { -0.5 }) as i32;
    let r = xc - (k as f32) * LN_2;
    let p = 1.0
        + r * (1.0 + r * (0.5 + r * (0.16666667 + r * (0.04166667 + r * 0.00833333))));
    let bits = ((k + 127) as u32) << 23;
    p * f32::from_bits(bits)
}

#[inline]
fn sin_cos(mut x: f32) -> (f32, f32) {
    let two_pi = 2.0 * PI;
    let k = (x / two_pi) as i32;
    x -= (k as f32) * two_pi;
    if x > PI {
        x -= two_pi;
    }
    if x < -PI {
        x += two_pi;
    }
    let mut sign_c = 1.0;
    if x > 0.5 * PI {
        x = PI - x;
        sign_c = -1.0;
    } else if x < -0.5 * PI {
        x = -PI - x;
        sign_c = -1.0;
    }
    let x2 = x * x;
    let s = x * (1.0 + x2 * (-0.16666667 + x2 * (0.008333333 - x2 * 0.0001984127)));
    let c = sign_c * (1.0 + x2 * (-0.5 + x2 * (0.041666668 - x2 * 0.0013888889)));
    (s, c)
}

#[inline]
fn tanhf(x: f32) -> f32 {
    if x > 5.0 {
        return 1.0;
    }
    if x < -5.0 {
        return -1.0;
    }
    let e2 = expf(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

fn sd_box(x: f32, y: f32, z: f32, bx: f32, by: f32, bz: f32) -> f32 {
    let qx = absf(x) - bx;
    let qy = absf(y) - by;
    let qz = absf(z) - bz;
    let out = sqrtf(
        maxf(qx, 0.0) * maxf(qx, 0.0)
            + maxf(qy, 0.0) * maxf(qy, 0.0)
            + maxf(qz, 0.0) * maxf(qz, 0.0),
    );
    out + minf(maxf(qx, maxf(qy, qz)), 0.0)
}

fn eval_shape(shape: i32, x: f32, y: f32, z: f32) -> f32 {
    match shape {
        0 => {
            let rxz = sqrtf(x * x + z * z);
            let t = clampf((y + 0.72) / 1.44, 0.0, 1.0);
            let target_r = 0.78 - 0.44 * t * t;
            let d_shell = absf(rxz - target_r) - 0.14;
            let d_body = maxf(d_shell, absf(y) - 0.70);
            let d_crown = sqrtf(rxz * rxz + (y - 0.54) * (y - 0.54)) - 0.44;
            minf(d_body, d_crown)
        }
        1 => {
            let r = sqrtf(x * x + (y - 0.12) * (y - 0.12) + z * z);
            maxf(absf(r - 0.76) - 0.14, y - 0.22)
        }
        2 => {
            let p1 = sd_box(x + 0.36, y - 0.22, z, 0.14, 0.58, 0.14);
            let p2 = sd_box(x - 0.36, y - 0.22, z, 0.14, 0.58, 0.14);
            let br = sd_box(x, y + 0.26, z, 0.50, 0.14, 0.14);
            let st = sd_box(x, y + 0.58, z, 0.14, 0.32, 0.14);
            minf(minf(p1, p2), minf(br, st))
        }
        3 => {
            let plate = sd_box(x, y, z, 0.82, 0.15, 0.82);
            let s1 = sd_box(x - 0.35, y, z, 0.10, 0.40, 0.42);
            let s2 = sd_box(x + 0.35, y, z, 0.10, 0.40, 0.42);
            maxf(plate, -minf(s1, s2))
        }
        _ => sqrtf(x * x + y * y + z * z) - 0.76,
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
    // LOBPCG + work buffers (all inside .bss -> 0 bytes in .wasm binary!)
    v_mat: [f32; MAX_S * MAX_CELLS],
    kv_mat: [f32; MAX_S * MAX_CELLS],
    x_next: [f32; MAX_B * MAX_CELLS],
    p_dir: [f32; MAX_B * MAX_CELLS],
    work_a: [f32; MAX_CELLS],
    work_b: [f32; MAX_CELLS],
    work_c: [f32; MAX_CELLS],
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
    pick_out: [f32; 4], // [x, y, z, hit]
}

static mut ENG: Engine = Engine {
    grid: 0,
    num_cells: 0,
    num_modes: 0,
    stiffness_blend: 0.0,
    sample_rate: 0.0,
    voxel_to_cell: [0; MAX_VOX],
    mask: [0; MAX_VOX],
    bfs_q: [0; MAX_VOX],
    cell_coords: [0; MAX_CELLS * 3],
    cell_pos: [0.0; MAX_CELLS * 3],
    nbr: [0; MAX_CELLS * 6],
    deg: [0; MAX_CELLS],
    eigenvalues: [0.0; MAX_MODES],
    modes: [0.0; MAX_MODES * MAX_CELLS],
    v_mat: [0.0; MAX_S * MAX_CELLS],
    kv_mat: [0.0; MAX_S * MAX_CELLS],
    x_next: [0.0; MAX_B * MAX_CELLS],
    p_dir: [0.0; MAX_B * MAX_CELLS],
    work_a: [0.0; MAX_CELLS],
    work_b: [0.0; MAX_CELLS],
    work_c: [0.0; MAX_CELLS],
    h_mat: [0.0; MAX_S * MAX_S],
    q_mat: [0.0; MAX_S * MAX_S],
    evals: [0.0; MAX_S],
    freqs_hz: [0.0; MAX_MODES],
    amps: [0.0; MAX_MODES],
    cos_w: [0.0; MAX_MODES],
    sin_w: [0.0; MAX_MODES],
    gain: [0.0; MAX_MODES],
    re: [0.0; MAX_MODES],
    im: [0.0; MAX_MODES],
    mallet_amp: 0.0,
    mallet_phase: 0.0,
    mallet_step: 0.0,
    rng: 0,
    scrape_lp: 0.0,
    pcm: [0.0; PCM_BUF_LEN],
    vol_tex: [0; MAX_VOX],
    pick_out: [0.0; 4],
};

fn apply_lap(nbr: &[i16], deg: &[u8], n: usize, inv_h2: f32, x: &[f32], y: &mut [f32]) {
    for i in 0..n {
        let mut acc = (deg[i] as f32) * x[i];
        let base = i * 6;
        for &j in &nbr[base..base + 6] {
            if j >= 0 {
                acc -= x[j as usize];
            }
        }
        y[i] = acc * inv_h2;
    }
}

fn apply_k_col(e: &mut Engine, h: f32, col: usize) {
    let n = e.num_cells;
    let inv_h2 = 1.0 / (h * h);
    let src = &e.v_mat[col * n..(col + 1) * n];
    let dst = &mut e.kv_mat[col * n..(col + 1) * n];
    if e.stiffness_blend <= 1e-5 {
        apply_lap(&e.nbr, &e.deg, n, inv_h2, src, dst);
        return;
    }
    apply_lap(&e.nbr, &e.deg, n, inv_h2, src, &mut e.work_c);
    apply_lap(&e.nbr, &e.deg, n, inv_h2, &e.work_c, dst);
    let c1 = 1.0 - e.stiffness_blend;
    let c2 = e.stiffness_blend * h * h;
    for (di, &wi) in dst.iter_mut().zip(e.work_c.iter()).take(n) {
        *di = c1 * wi + c2 * *di;
    }
}

fn precondition(nbr: &[i16], deg: &[u8], n: usize, inv_h2: f32, r: &[f32], w: &mut [f32]) {
    for i in 0..n {
        let d = (deg[i] as f32) * inv_h2 + 0.08 * inv_h2;
        w[i] = r[i] / d;
    }
    let omega = 1.25;
    for _ in 0..2 {
        for i in 0..n {
            let d = (deg[i] as f32) * inv_h2 + 0.08 * inv_h2;
            let mut sum = 0.0;
            for &j in &nbr[i * 6..i * 6 + 6] {
                if j >= 0 {
                    sum += w[j as usize];
                }
            }
            w[i] = (1.0 - omega) * w[i] + omega * ((r[i] + inv_h2 * sum) / d);
        }
        for i in (0..n).rev() {
            let d = (deg[i] as f32) * inv_h2 + 0.08 * inv_h2;
            let mut sum = 0.0;
            for &j in &nbr[i * 6..i * 6 + 6] {
                if j >= 0 {
                    sum += w[j as usize];
                }
            }
            w[i] = (1.0 - omega) * w[i] + omega * ((r[i] + inv_h2 * sum) / d);
        }
    }
}

fn zero_mean(v: &mut [f32]) {
    let mut s = 0.0_f64;
    for &x in v.iter() {
        s += x as f64;
    }
    let m = (s / (v.len() as f64)) as f32;
    for x in v.iter_mut() {
        *x -= m;
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = 0.0_f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        s += (x as f64) * (y as f64);
    }
    s as f32
}

fn ortho_col(v_mat: &mut [f32], n: usize, k: usize, v: &mut [f32]) -> bool {
    let v = &mut v[..n];
    zero_mean(v);
    for _ in 0..2 {
        for j in 0..k {
            let vj = &v_mat[j * n..(j + 1) * n];
            let d = dot(vj, v);
            for (vi, &vji) in v.iter_mut().zip(vj.iter()) {
                *vi -= d * vji;
            }
        }
        zero_mean(v);
    }
    let nrm = sqrtf(dot(v, v));
    if nrm < 1e-6 {
        return false;
    }
    let inv = 1.0 / nrm;
    let dst = &mut v_mat[k * n..(k + 1) * n];
    for (di, &vi) in dst.iter_mut().zip(v.iter()) {
        *di = vi * inv;
    }
    true
}

fn jacobi_sym(h: &mut [f32], q: &mut [f32], evals: &mut [f32], n: usize) {
    q[..n * n].fill(0.0);
    for i in 0..n {
        q[i * n + i] = 1.0;
    }
    for _ in 0..24 {
        let mut off = 0.0;
        for p in 0..n {
            for r in (p + 1)..n {
                let v = h[p * n + r];
                off += v * v;
            }
        }
        if off < 1e-10 {
            break;
        }
        for p in 0..n {
            for r in (p + 1)..n {
                let hpq = h[p * n + r];
                if absf(hpq) < 1e-9 {
                    continue;
                }
                let hpp = h[p * n + p];
                let hqq = h[r * n + r];
                let tau = (hqq - hpp) / (2.0 * hpq);
                let t = if tau >= 0.0 {
                    1.0 / (tau + sqrtf(1.0 + tau * tau))
                } else {
                    -1.0 / (-tau + sqrtf(1.0 + tau * tau))
                };
                let c = 1.0 / sqrtf(1.0 + t * t);
                let s = t * c;
                h[p * n + p] = hpp - t * hpq;
                h[r * n + r] = hqq + t * hpq;
                h[p * n + r] = 0.0;
                h[r * n + p] = 0.0;
                for k in 0..n {
                    if k == p || k == r {
                        continue;
                    }
                    let hkp = h[k * n + p];
                    let hkr = h[k * n + r];
                    let nkp = c * hkp - s * hkr;
                    let nkr = s * hkp + c * hkr;
                    h[k * n + p] = nkp;
                    h[p * n + k] = nkp;
                    h[k * n + r] = nkr;
                    h[r * n + k] = nkr;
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
    for i in 0..n {
        evals[i] = h[i * n + i];
    }
    for i in 0..n.saturating_sub(1) {
        let mut best = i;
        for j in (i + 1)..n {
            if evals[j] < evals[best] {
                best = j;
            }
        }
        if best != i {
            evals.swap(i, best);
            for k in 0..n {
                q.swap(k * n + i, k * n + best);
            }
        }
    }
}

fn bfs_flood(e: &mut Engine, g: usize, seed: usize, from_val: u8, to_val: u8) -> usize {
    let mut head = 0usize;
    let mut tail = 0usize;
    e.bfs_q[tail] = seed as i16;
    tail += 1;
    e.mask[seed] = to_val;
    let gi = g as i32;
    while head < tail {
        let cur = e.bfs_q[head] as usize;
        head += 1;
        let ix = (cur % g) as i32;
        let iy = ((cur / g) % g) as i32;
        let iz = (cur / (g * g)) as i32;
        for d in &D6 {
            let nx = ix + d[0];
            let ny = iy + d[1];
            let nz = iz + d[2];
            if nx < 0 || nx >= gi || ny < 0 || ny >= gi || nz < 0 || nz >= gi {
                continue;
            }
            let ni = ((nz as usize) * g + (ny as usize)) * g + (nx as usize);
            if e.mask[ni] == from_val {
                e.mask[ni] = to_val;
                e.bfs_q[tail] = ni as i16;
                tail += 1;
            }
        }
    }
    tail
}

fn voxelize_and_link(e: &mut Engine, shape_a: i32, shape_b: i32, morph: f32, g: usize) -> usize {
    let h = 2.0 / (g as f32);
    let total = g * g * g;
    for iz in 0..g {
        let wz = -1.0 + (iz as f32 + 0.5) * h;
        for iy in 0..g {
            let wy = -1.0 + (iy as f32 + 0.5) * h;
            for ix in 0..g {
                let wx = -1.0 + (ix as f32 + 0.5) * h;
                let idx = (iz * g + iy) * g + ix;
                let d = eval_scene_sdf(shape_a, shape_b, morph, wx, wy, wz);
                e.mask[idx] = u8::from(d <= 0.0);
                e.voxel_to_cell[idx] = -1;
            }
        }
    }

    let mut best_count = 0usize;
    let mut best_seed = -1i32;
    for v in 0..total {
        if e.mask[v] != 1 {
            continue;
        }
        let cnt = bfs_flood(e, g, v, 1, 2);
        if cnt > best_count {
            best_count = cnt;
            best_seed = v as i32;
        }
    }
    if best_count < 8 || best_seed < 0 || best_count > MAX_CELLS {
        return 0;
    }
    bfs_flood(e, g, best_seed as usize, 2, 3);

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

    let gi = g as i32;
    for i in 0..ci {
        let ix = e.cell_coords[i * 3] as i32;
        let iy = e.cell_coords[i * 3 + 1] as i32;
        let iz = e.cell_coords[i * 3 + 2] as i32;
        let mut dg = 0u8;
        for (d_idx, d) in D6.iter().enumerate() {
            let nx = ix + d[0];
            let ny = iy + d[1];
            let nz = iz + d[2];
            let nb = if nx >= 0 && nx < gi && ny >= 0 && ny < gi && nz >= 0 && nz < gi {
                e.voxel_to_cell[((nz as usize) * g + (ny as usize)) * g + (nx as usize)]
            } else {
                -1
            };
            e.nbr[i * 6 + d_idx] = nb;
            if nb >= 0 {
                dg += 1;
            }
        }
        e.deg[i] = dg;
    }
    ci
}

fn init_basis(e: &mut Engine, b_target: usize) -> usize {
    let n = e.num_cells;
    let mut rng = 0x9e3779b9u32;
    let mut n_init = 0usize;
    for k in 0..b_target {
        for i in 0..n {
            let px = e.cell_pos[i * 3];
            let py = e.cell_pos[i * 3 + 1];
            let pz = e.cell_pos[i * 3 + 2];
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            let r = ((rng & 0xffff) as f32) / 32768.0 - 1.0;
            let smooth = match k {
                0 => px,
                1 => py,
                2 => pz,
                3 => px * px - pz * pz,
                4 => px * pz,
                5 => px * py,
                6 => py * pz,
                _ => sin_cos((k as f32 + 1.0) * (px + 0.7 * py) * 1.9 + pz * 1.3).1,
            };
            e.work_a[i] = smooth + 0.15 * r;
        }
        if ortho_col(&mut e.v_mat, n, n_init, &mut e.work_a) {
            n_init += 1;
        }
    }
    n_init
}

fn run_lobpcg(e: &mut Engine, h: f32, m: usize, b: usize, lam: &mut [f32]) {
    let n = e.num_cells;
    let inv_h2 = 1.0 / (h * h);
    let s_max = 3 * b;
    for (k, lk) in lam.iter_mut().enumerate().take(b) {
        apply_k_col(e, h, k);
        *lk = dot(&e.v_mat[k * n..(k + 1) * n], &e.kv_mat[k * n..(k + 1) * n]);
    }
    let mut has_p = false;
    for iter in 0..22 {
        let mut ncols = b;
        let mut max_res = 0.0_f32;
        for (k, &lk) in lam.iter().enumerate().take(b) {
            let mut r2 = 0.0_f64;
            for i in 0..n {
                let ri = e.kv_mat[k * n + i] - lk * e.v_mat[k * n + i];
                e.work_a[i] = ri;
                r2 += (ri as f64) * (ri as f64);
            }
            let rel = sqrtf(r2 as f32) / (absf(lk) + 1e-4);
            if k < m && rel > max_res {
                max_res = rel;
            }
            if rel < 2.5e-3 && iter > 3 {
                continue;
            }
            precondition(&e.nbr, &e.deg, n, inv_h2, &e.work_a, &mut e.work_b);
            if ncols < s_max && ortho_col(&mut e.v_mat, n, ncols, &mut e.work_b) {
                apply_k_col(e, h, ncols);
                ncols += 1;
            }
        }
        if max_res < 3e-3 && iter >= 5 {
            break;
        }
        if has_p {
            for k in 0..b {
                e.work_a[..n].copy_from_slice(&e.p_dir[k * n..(k + 1) * n]);
                if ncols < s_max && ortho_col(&mut e.v_mat, n, ncols, &mut e.work_a) {
                    apply_k_col(e, h, ncols);
                    ncols += 1;
                }
            }
        }
        for i in 0..ncols {
            for j in i..ncols {
                let hij = dot(
                    &e.v_mat[i * n..(i + 1) * n],
                    &e.kv_mat[j * n..(j + 1) * n],
                );
                e.h_mat[i * ncols + j] = hij;
                e.h_mat[j * ncols + i] = hij;
            }
        }
        jacobi_sym(&mut e.h_mat, &mut e.q_mat, &mut e.evals, ncols);
        for k in 0..b {
            e.x_next[k * n..(k + 1) * n].fill(0.0);
            e.p_dir[k * n..(k + 1) * n].fill(0.0);
            for c in 0..ncols {
                let qck = e.q_mat[c * ncols + k];
                if absf(qck) < 1e-8 {
                    continue;
                }
                for i in 0..n {
                    let vci = e.v_mat[c * n + i];
                    e.x_next[k * n + i] += qck * vci;
                    if c >= b {
                        e.p_dir[k * n + i] += qck * vci;
                    }
                }
            }
        }
        has_p = true;
        for (k, lk) in lam.iter_mut().enumerate().take(b) {
            e.work_a[..n].copy_from_slice(&e.x_next[k * n..(k + 1) * n]);
            ortho_col(&mut e.v_mat, n, k, &mut e.work_a);
            apply_k_col(e, h, k);
            *lk = maxf(
                dot(&e.v_mat[k * n..(k + 1) * n], &e.kv_mat[k * n..(k + 1) * n]),
                1e-6,
            );
        }
    }
}

fn finalize_modes(e: &mut Engine, m: usize, lam: &[f32]) {
    let n = e.num_cells;
    e.num_modes = m;
    for (k, &lk) in lam.iter().enumerate().take(m) {
        e.eigenvalues[k] = maxf(lk, 1e-6);
        let mut max_a = 1e-6_f32;
        for i in 0..n {
            max_a = maxf(max_a, absf(e.v_mat[k * n + i]));
        }
        let mut sign = 1.0;
        for i in 0..n {
            let v = e.v_mat[k * n + i];
            if absf(v) > 0.25 * max_a {
                sign = if v >= 0.0 { 1.0 } else { -1.0 };
                break;
            }
        }
        let sc = sign / max_a;
        for i in 0..n {
            e.modes[k * n + i] = e.v_mat[k * n + i] * sc;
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
        if d2 < best_d2 {
            best_d2 = d2;
            best = i;
        }
    }
    best
}

#[no_mangle]
pub extern "C" fn msdf_build_scene(
    shape_a: i32,
    shape_b: i32,
    morph: f32,
    grid_in: i32,
    num_modes_in: i32,
    stiffness_blend: f32,
) -> i32 {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        let g = clampf(grid_in as f32, 8.0, MAX_GRID as f32) as usize;
        e.grid = g;
        e.stiffness_blend = clampf(stiffness_blend, 0.0, 1.0);
        let n = voxelize_and_link(e, shape_a, shape_b, morph, g);
        if n < 8 {
            return 0;
        }
        let mut m = clampf(num_modes_in as f32, 4.0, MAX_MODES as f32) as usize;
        if m > n - 2 {
            m = n - 2;
        }
        let b_target = (m + 2).min(MAX_B).min(n - 1);
        let b = init_basis(e, b_target);
        if m > b {
            m = b;
        }
        let mut lam = [0.0_f32; MAX_B];
        run_lobpcg(e, 2.0 / (g as f32), m, b, &mut lam);
        finalize_modes(e, m, &lam);
        n as i32
    }
}

#[no_mangle]
pub extern "C" fn msdf_raymarch_pick(
    shape_a: i32,
    shape_b: i32,
    morph: f32,
    ro_x: f32,
    ro_y: f32,
    ro_z: f32,
    rd_x: f32,
    rd_y: f32,
    rd_z: f32,
) -> i32 {
    let mut t = 0.0_f32;
    for _ in 0..96 {
        let px = ro_x + rd_x * t;
        let py = ro_y + rd_y * t;
        let pz = ro_z + rd_z * t;
        let d = eval_scene_sdf(shape_a, shape_b, morph, px, py, pz);
        if d < 0.004 {
            unsafe {
                let p = core::ptr::addr_of_mut!(ENG.pick_out) as *mut f32;
                *p.add(0) = px;
                *p.add(1) = py;
                *p.add(2) = pz;
                *p.add(3) = 1.0;
            }
            return 1;
        }
        t += d;
        if t > 8.0 {
            break;
        }
    }
    unsafe {
        *(core::ptr::addr_of_mut!(ENG.pick_out) as *mut f32).add(3) = 0.0;
    }
    0
}

#[no_mangle]
pub extern "C" fn msdf_pick_out_ptr() -> *const f32 {
    unsafe { core::ptr::addr_of!(ENG.pick_out) as *const f32 }
}

#[no_mangle]
pub extern "C" fn msdf_set_material(preset: i32, pitch_scale: f32, sample_rate: f32) {
    unsafe {
        let e = &mut *core::ptr::addr_of_mut!(ENG);
        if e.rng == 0 {
            e.rng = 0x243f6a88;
        }
        e.sample_rate = maxf(sample_rate, 8000.0);
        let (ws, da, db, bright) = match preset {
            1 => (2400.0_f32, 0.65_f32, 1.6e-8_f32, 1.45_f32),
            2 => (2950.0, 0.48, 1.1e-8, 1.60),
            3 => (1950.0, 1.60, 5.5e-8, 1.15),
            4 => (1150.0, 7.20, 4.2e-7, 0.75),
            _ => (1680.0, 0.52, 2.4e-8, 1.25),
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
        if e.num_cells == 0 {
            return;
        }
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
        if e.num_cells == 0 {
            return;
        }
        let cell = nearest_cell(e, x, y, z);
        e.rng ^= e.rng << 13;
        e.rng ^= e.rng >> 17;
        e.rng ^= e.rng << 5;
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
        for out in e.pcm.iter_mut().take(n) {
            let mut acc = 0.0_f32;
            for k in 0..m {
                let re = e.re[k];
                let im = e.im[k];
                let c = e.cos_w[k];
                let s = e.sin_w[k];
                let nre = c * re - s * im;
                let nim = s * re + c * im;
                e.re[k] = nre;
                e.im[k] = nim;
                acc += nre;
            }
            if e.mallet_amp > 1e-5 {
                e.rng ^= e.rng << 13;
                e.rng ^= e.rng >> 17;
                e.rng ^= e.rng << 5;
                let noise = ((e.rng & 0xffff) as f32) / 32768.0 - 1.0;
                let (env, _) = sin_cos(e.mallet_phase);
                acc += e.mallet_amp * env * (0.65 + 0.35 * noise);
                e.mallet_phase += e.mallet_step;
                if e.mallet_phase >= PI {
                    e.mallet_amp = 0.0;
                }
            }
            *out = tanhf(acc);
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
        e.vol_tex[..total].fill(128);
        let k = clampf(mode_idx as f32, 0.0, e.num_modes.saturating_sub(1) as f32) as usize;
        if e.num_modes > 0 {
            let n = e.num_cells;
            for idx in 0..total {
                let c = e.voxel_to_cell[idx];
                if c >= 0 {
                    let v = e.modes[k * n + (c as usize)];
                    e.vol_tex[idx] = clampf((v * 0.5 + 0.5) * 255.0, 0.0, 255.0) as u8;
                }
            }
            let gi = g as i32;
            for iz in 0..g {
                for iy in 0..g {
                    for ix in 0..g {
                        let idx = (iz * g + iy) * g + ix;
                        if e.voxel_to_cell[idx] >= 0 {
                            continue;
                        }
                        let mut sum = 0.0_f32;
                        let mut cnt = 0.0_f32;
                        for d in &D6 {
                            let nx = ix as i32 + d[0];
                            let ny = iy as i32 + d[1];
                            let nz = iz as i32 + d[2];
                            if nx < 0 || nx >= gi || ny < 0 || ny >= gi || nz < 0 || nz >= gi {
                                continue;
                            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bell_builds_and_synthesizes_clean_audio() {
        let cells = msdf_build_scene(0, 0, 0.0, 14, 14, 0.65);
        assert!(cells > 200);
        msdf_set_material(0, 1.0, 48000.0);
        msdf_strike(0.7, -0.55, 0.0, 1.0);
        let ptr = msdf_render(512);
        let pcm = unsafe { core::slice::from_raw_parts(ptr, 512) };
        let peak = pcm.iter().fold(0.0_f32, |acc, &x| maxf(acc, absf(x)));
        assert!(peak > 0.05 && peak <= 1.0);
    }

    #[test]
    fn raymarch_pick_hits_bell_from_front() {
        let hit = msdf_raymarch_pick(0, 0, 0.0, 0.0, 0.0, 2.75, 0.0, 0.0, -1.0);
        assert_eq!(hit, 1);
    }
}
