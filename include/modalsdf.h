/*
 * ModalSDF — Sub-20 KB Procedural Modal Audio Engine Directly from
 * 2D / 3D Signed Distance Fields (SDFs)
 *
 * Single-header C99 library. Zero external dependencies, zero heap allocations
 * (all precomputation runs inside a single caller-supplied scratch arena).
 *
 * Pipeline:
 *   1. Sparse interior voxelization of f(x, y, z) <= 0 + largest connected component
 *   2. Matrix-free Neumann Laplacian L & optional biharmonic thin-shell stiffness K
 *   3. Orthonormalized Preconditioned Block Conjugate Gradient (LOBPCG) solver
 *      extracting the lowest M non-zero vibrational eigenmodes (lambda_k, phi_k)
 *   4. Real-time strike-position-dependent & continuous friction/scrape synthesis
 *      via unconditionally stable coupled-form damped sinusoidal resonators
 *
 * Usage:
 *   #define MODALSDF_IMPLEMENTATION
 *   #include "modalsdf.h"
 *
 * License: MIT
 */
#ifndef MODALSDF_H
#define MODALSDF_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#ifndef MSDF_API
#define MSDF_API
#endif

#define MSDF_MAX_MODES 24
#define MSDF_MAX_CELLS 4096

/* Signed Distance Field callback: returns < 0 inside object, > 0 outside. */
typedef float (*msdf_eval_fn)(float x, float y, float z, void *user_ctx);

typedef struct {
    float wave_speed;      /* Effective elastic wave speed scaling (e.g. 280..1200) */
    float damp_alpha;      /* Mass-proportional Rayleigh damping (low-freq decay) */
    float damp_beta;       /* Stiffness-proportional Rayleigh damping (high-freq decay) */
    float stiffness_blend; /* 0.0 = pure Neumann Laplacian, 0.5..0.85 = stiff shell/bell */
    float brightness;      /* High-mode excitation emphasis (0.5..2.0) */
} msdf_material;

typedef enum {
    MSDF_MAT_BRONZE   = 0,
    MSDF_MAT_GLASS    = 1,
    MSDF_MAT_STEEL    = 2,
    MSDF_MAT_CERAMIC  = 3,
    MSDF_MAT_HARDWOOD = 4
} msdf_material_preset;

typedef struct {
    int   grid_x, grid_y, grid_z; /* Grid resolution (set grid_z=1 for 2D SDF) */
    float min_x, min_y, min_z;    /* Bounding box min */
    float max_x, max_y, max_z;    /* Bounding box max */
    int   num_modes;              /* Desired lowest non-zero modes (1..MSDF_MAX_MODES) */
    int   max_iters;              /* LOBPCG iterations (default 40) */
    float stiffness_blend;        /* 0.0 = scalar wave/membrane, 0.65 = stiff shell/bell */
} msdf_build_config;

typedef struct {
    int   num_cells;
    int   num_modes;
    int   grid_x, grid_y, grid_z;
    float min_x, min_y, min_z;
    float dx, dy, dz;
    float stiffness_blend;
    float eigenvalues[MSDF_MAX_MODES];  /* Lowest non-zero eigenvalues lambda_k */
    /* Pointers into caller-owned persistent model buffer: */
    int16_t *cell_coords; /* [num_cells * 3] = (ix, iy, iz) */
    float   *cell_pos;    /* [num_cells * 3] = world (x, y, z) */
    float   *modes;       /* [num_modes * num_cells] = eigenvectors phi_k[i] */
} msdf_model;

typedef struct {
    int   num_modes;
    float sample_rate;
    float freqs_hz[MSDF_MAX_MODES];
    float decay_rates[MSDF_MAX_MODES];
    float cos_w[MSDF_MAX_MODES];
    float sin_w[MSDF_MAX_MODES];
    float r_decay[MSDF_MAX_MODES];
    float gain[MSDF_MAX_MODES];
    float state_re[MSDF_MAX_MODES];
    float state_im[MSDF_MAX_MODES];
    /* Short mallet impact transient & scrape noise state */
    float mallet_amp;
    float mallet_phase;
    float mallet_step;
    uint32_t rng;
    float scrape_lp;
} msdf_voice;

/* Return built-in physical material preset parameters. */
MSDF_API msdf_material msdf_get_material(msdf_material_preset preset);

/* Compute required bytes for persistent model storage and temporary build scratch arena. */
MSDF_API size_t msdf_model_buffer_bytes(int max_cells, int num_modes);
MSDF_API size_t msdf_scratch_bytes(int grid_x, int grid_y, int grid_z, int max_cells, int num_modes);

/*
 * Build modal model directly from any 2D or 3D SDF callback.
 * Zero heap allocations: uses caller-provided model_buf and scratch_buf.
 * Returns 1 on success, 0 on error (e.g., empty SDF or insufficient buffer).
 */
MSDF_API int msdf_build(const msdf_build_config *cfg,
                        msdf_eval_fn sdf,
                        void *user_ctx,
                        void *model_buf,
                        size_t model_buf_bytes,
                        void *scratch_buf,
                        size_t scratch_buf_bytes,
                        msdf_model *out_model);

/* Find the active interior cell index closest to world point (x, y, z). */
MSDF_API int msdf_nearest_cell(const msdf_model *model, float x, float y, float z);

/* Sample mode k's normalized eigenvector value at world point (x, y, z) (for Chladni visuals). */
MSDF_API float msdf_sample_mode(const msdf_model *model, int mode_idx, float x, float y, float z);

/* Initialize or re-tune an audio voice for a given model, material, and sample rate. */
MSDF_API void msdf_voice_init(msdf_voice *voice,
                              const msdf_model *model,
                              const msdf_material *mat,
                              float sample_rate,
                              float pitch_scale);

/* Excite a voice by striking the object at world point (x, y, z) with impulse strength J. */
MSDF_API void msdf_voice_strike(msdf_voice *voice,
                                const msdf_model *model,
                                float x, float y, float z,
                                float impulse);

/* Continuously excite a voice by scraping across (x, y, z) with speed & pressure. */
MSDF_API void msdf_voice_scrape(msdf_voice *voice,
                                const msdf_model *model,
                                float x, float y, float z,
                                float velocity,
                                float pressure);

/* Render num_samples mono float32 audio frames into out_pcm. */
MSDF_API void msdf_voice_render(msdf_voice *voice, float *out_pcm, int num_samples);

/* Reset all oscillator energy to silence. */
MSDF_API void msdf_voice_reset(msdf_voice *voice);

#ifdef __cplusplus
}
#endif

#ifdef MODALSDF_IMPLEMENTATION

#include <math.h>
#include <string.h>

#ifndef MSDF_PI
#define MSDF_PI 3.14159265358979323846f
#endif

static size_t msdf_align16(size_t n) {
    return (n + 15u) & ~(size_t)15u;
}

MSDF_API msdf_material msdf_get_material(msdf_material_preset preset) {
    msdf_material m;
    switch (preset) {
        case MSDF_MAT_GLASS:
            m.wave_speed = 2400.0f; m.damp_alpha = 0.65f; m.damp_beta = 1.6e-8f;
            m.stiffness_blend = 0.72f; m.brightness = 1.45f;
            break;
        case MSDF_MAT_STEEL:
            m.wave_speed = 2950.0f; m.damp_alpha = 0.48f; m.damp_beta = 1.1e-8f;
            m.stiffness_blend = 0.78f; m.brightness = 1.60f;
            break;
        case MSDF_MAT_CERAMIC:
            m.wave_speed = 1950.0f; m.damp_alpha = 1.60f; m.damp_beta = 5.5e-8f;
            m.stiffness_blend = 0.65f; m.brightness = 1.15f;
            break;
        case MSDF_MAT_HARDWOOD:
            m.wave_speed = 1150.0f; m.damp_alpha = 7.20f; m.damp_beta = 4.2e-7f;
            m.stiffness_blend = 0.45f; m.brightness = 0.75f;
            break;
        case MSDF_MAT_BRONZE:
        default:
            m.wave_speed = 1680.0f; m.damp_alpha = 0.52f; m.damp_beta = 2.4e-8f;
            m.stiffness_blend = 0.68f; m.brightness = 1.25f;
            break;
    }
    return m;
}

MSDF_API size_t msdf_model_buffer_bytes(int max_cells, int num_modes) {
    if (max_cells < 1) max_cells = 1;
    if (num_modes < 1) num_modes = 1;
    size_t sz = 0;
    sz += msdf_align16((size_t)max_cells * 3u * sizeof(int16_t));
    sz += msdf_align16((size_t)max_cells * 3u * sizeof(float));
    sz += msdf_align16((size_t)max_cells * (size_t)num_modes * sizeof(float));
    return sz;
}

MSDF_API size_t msdf_scratch_bytes(int gx, int gy, int gz, int max_cells, int num_modes) {
    int total_voxels = gx * gy * gz;
    int B = num_modes + 2;
    if (B > MSDF_MAX_MODES + 2) B = MSDF_MAX_MODES + 2;
    int S = 3 * B;
    size_t sz = 0;
    sz += msdf_align16((size_t)total_voxels * sizeof(int16_t));       /* voxel_to_cell */
    sz += msdf_align16((size_t)total_voxels * sizeof(int32_t));       /* bfs_queue */
    sz += msdf_align16((size_t)total_voxels * sizeof(uint8_t));       /* mask/visited */
    sz += msdf_align16((size_t)max_cells * 6u * sizeof(int16_t));     /* nbr[6] */
    sz += msdf_align16((size_t)max_cells * sizeof(uint8_t));          /* deg */
    sz += msdf_align16((size_t)max_cells * (size_t)S * sizeof(float));/* basis V[S][N] */
    sz += msdf_align16((size_t)max_cells * (size_t)S * sizeof(float));/* KV[S][N] */
    sz += msdf_align16((size_t)max_cells * (size_t)B * sizeof(float));/* X_next[B][N] */
    sz += msdf_align16((size_t)max_cells * (size_t)B * sizeof(float));/* P_dir[B][N] */
    sz += msdf_align16((size_t)max_cells * 2u * sizeof(float));       /* tmp1, tmp2 */
    sz += msdf_align16((size_t)S * (size_t)S * 2u * sizeof(float));   /* H, Q small dense */
    sz += msdf_align16((size_t)S * sizeof(float));                    /* ritz vals */
    return sz;
}

typedef struct {
    uint8_t *base;
    size_t   cap;
    size_t   off;
} msdf_arena;

static void *msdf_arena_alloc(msdf_arena *a, size_t bytes) {
    size_t aligned = msdf_align16(bytes);
    if (a->off + aligned > a->cap) return NULL;
    void *p = a->base + a->off;
    a->off += aligned;
    return p;
}

/* Matrix-free Neumann Laplacian: (L x)_i = inv_h2 * sum_{j in N(i)} (x_i - x_j) */
static void msdf_apply_laplacian(const int16_t *nbr, const uint8_t *deg, int N,
                                 float inv_h2, const float *x, float *y) {
    for (int i = 0; i < N; ++i) {
        float xi = x[i];
        float acc = (float)deg[i] * xi;
        const int16_t *nb = nbr + (size_t)i * 6u;
        for (int k = 0; k < 6; ++k) {
            int j = nb[k];
            if (j >= 0) acc -= x[j];
        }
        y[i] = acc * inv_h2;
    }
}

/* Matrix-free combined operator: K = (1 - g) * L + g * h^2 * L^2 */
static void msdf_apply_K(const int16_t *nbr, const uint8_t *deg, int N,
                         float h, float blend, const float *x, float *y, float *tmp) {
    float inv_h2 = 1.0f / (h * h);
    if (blend <= 1e-5f) {
        msdf_apply_laplacian(nbr, deg, N, inv_h2, x, y);
        return;
    }
    msdf_apply_laplacian(nbr, deg, N, inv_h2, x, tmp);
    msdf_apply_laplacian(nbr, deg, N, inv_h2, tmp, y);
    float c1 = 1.0f - blend;
    float c2 = blend * h * h;
    for (int i = 0; i < N; ++i) {
        y[i] = c1 * tmp[i] + c2 * y[i];
    }
}

/* Lightweight 4-sweep Symmetric Gauss-Seidel (SSOR) preconditioner on L */
static void msdf_precondition(const int16_t *nbr, const uint8_t *deg, int N,
                              float inv_h2, const float *r, float *w) {
    for (int i = 0; i < N; ++i) {
        float d = (float)deg[i] * inv_h2 + 0.08f * inv_h2;
        w[i] = r[i] / d;
    }
    const float omega = 1.25f;
    for (int sweep = 0; sweep < 2; ++sweep) {
        for (int i = 0; i < N; ++i) {
            float d = (float)deg[i] * inv_h2 + 0.08f * inv_h2;
            float sum = 0.0f;
            const int16_t *nb = nbr + (size_t)i * 6u;
            for (int k = 0; k < 6; ++k) {
                int j = nb[k];
                if (j >= 0) sum += w[j];
            }
            float gs = (r[i] + inv_h2 * sum) / d;
            w[i] = (1.0f - omega) * w[i] + omega * gs;
        }
        for (int i = N - 1; i >= 0; --i) {
            float d = (float)deg[i] * inv_h2 + 0.08f * inv_h2;
            float sum = 0.0f;
            const int16_t *nb = nbr + (size_t)i * 6u;
            for (int k = 0; k < 6; ++k) {
                int j = nb[k];
                if (j >= 0) sum += w[j];
            }
            float gs = (r[i] + inv_h2 * sum) / d;
            w[i] = (1.0f - omega) * w[i] + omega * gs;
        }
    }
}

static void msdf_project_zero_mean(float *v, int N) {
    double sum = 0.0;
    for (int i = 0; i < N; ++i) sum += (double)v[i];
    float mean = (float)(sum / (double)N);
    for (int i = 0; i < N; ++i) v[i] -= mean;
}

static float msdf_dot(const float *a, const float *b, int N) {
    double s = 0.0;
    for (int i = 0; i < N; ++i) s += (double)a[i] * (double)b[i];
    return (float)s;
}

/* Orthonormalize candidate vector v against cols 0..k-1 (2-pass MGS). Returns 1 if kept. */
static int msdf_orthonormalize_col(float *V, int N, int k, float *v) {
    msdf_project_zero_mean(v, N);
    for (int pass = 0; pass < 2; ++pass) {
        for (int j = 0; j < k; ++j) {
            const float *vj = V + (size_t)j * (size_t)N;
            float d = msdf_dot(vj, v, N);
            for (int i = 0; i < N; ++i) v[i] -= d * vj[i];
        }
        msdf_project_zero_mean(v, N);
    }
    float nrm = sqrtf(msdf_dot(v, v, N));
    if (nrm < 1e-6f) return 0;
    float inv = 1.0f / nrm;
    float *dst = V + (size_t)k * (size_t)N;
    for (int i = 0; i < N; ++i) dst[i] = v[i] * inv;
    return 1;
}

/* Cyclic Jacobi eigensolver for small n x n symmetric matrix H (H overwritten; cols of Q = eigvecs). */
static void msdf_jacobi_sym(float *H, float *Q, float *evals, int n) {
    for (int i = 0; i < n * n; ++i) Q[i] = 0.0f;
    for (int i = 0; i < n; ++i) Q[i * n + i] = 1.0f;

    for (int sweep = 0; sweep < 30; ++sweep) {
        float off = 0.0f;
        for (int p = 0; p < n; ++p) {
            for (int q = p + 1; q < n; ++q) {
                float hpq = H[p * n + q];
                off += hpq * hpq;
            }
        }
        if (off < 1e-12f) break;

        for (int p = 0; p < n; ++p) {
            for (int q = p + 1; q < n; ++q) {
                float hpq = H[p * n + q];
                if (fabsf(hpq) < 1e-10f) continue;
                float hpp = H[p * n + p];
                float hqq = H[q * n + q];
                float tau = (hqq - hpp) / (2.0f * hpq);
                float t = (tau >= 0.0f)
                    ? (1.0f / (tau + sqrtf(1.0f + tau * tau)))
                    : (-1.0f / (-tau + sqrtf(1.0f + tau * tau)));
                float c = 1.0f / sqrtf(1.0f + t * t);
                float s = t * c;

                H[p * n + p] = hpp - t * hpq;
                H[q * n + q] = hqq + t * hpq;
                H[p * n + q] = 0.0f;
                H[q * n + p] = 0.0f;

                for (int r = 0; r < n; ++r) {
                    if (r == p || r == q) continue;
                    float hrp = H[r * n + p];
                    float hrq = H[r * n + q];
                    float nrp = c * hrp - s * hrq;
                    float nrq = s * hrp + c * hrq;
                    H[r * n + p] = nrp; H[p * n + r] = nrp;
                    H[r * n + q] = nrq; H[q * n + r] = nrq;
                }
                for (int r = 0; r < n; ++r) {
                    float qrp = Q[r * n + p];
                    float qrq = Q[r * n + q];
                    Q[r * n + p] = c * qrp - s * qrq;
                    Q[r * n + q] = s * qrp + c * qrq;
                }
            }
        }
    }
    for (int i = 0; i < n; ++i) evals[i] = H[i * n + i];
    /* Sort ascending by eigenvalue */
    for (int i = 0; i < n - 1; ++i) {
        int best = i;
        for (int j = i + 1; j < n; ++j) {
            if (evals[j] < evals[best]) best = j;
        }
        if (best != i) {
            float tmp = evals[i]; evals[i] = evals[best]; evals[best] = tmp;
            for (int r = 0; r < n; ++r) {
                float t = Q[r * n + i]; Q[r * n + i] = Q[r * n + best]; Q[r * n + best] = t;
            }
        }
    }
}

static const int MSDF_D6[6][3] = {
    {-1, 0, 0}, {1, 0, 0}, {0, -1, 0}, {0, 1, 0}, {0, 0, -1}, {0, 0, 1}
};

static void msdf_voxelize(const msdf_build_config *cfg, msdf_eval_fn sdf,
                          void *user_ctx, float dx, float dy, float dz,
                          uint8_t *mask, int16_t *voxel_to_cell) {
    int gx = cfg->grid_x, gy = cfg->grid_y, gz = cfg->grid_z;
    for (int iz = 0; iz < gz; ++iz) {
        float wz = (gz > 1) ? (cfg->min_z + ((float)iz + 0.5f) * dz)
                            : 0.5f * (cfg->min_z + cfg->max_z);
        for (int iy = 0; iy < gy; ++iy) {
            float wy = cfg->min_y + ((float)iy + 0.5f) * dy;
            for (int ix = 0; ix < gx; ++ix) {
                float wx = cfg->min_x + ((float)ix + 0.5f) * dx;
                int vidx = (iz * gy + iy) * gx + ix;
                mask[vidx] = (sdf(wx, wy, wz, user_ctx) <= 0.0f) ? 1u : 0u;
                voxel_to_cell[vidx] = -1;
            }
        }
    }
}

static int msdf_bfs_flood(int gx, int gy, int gz, int seed,
                          uint8_t from_val, uint8_t to_val,
                          uint8_t *mask, int32_t *bfs_q) {
    int head = 0, tail = 0;
    bfs_q[tail++] = seed;
    mask[seed] = to_val;
    while (head < tail) {
        int cur = bfs_q[head++];
        int ix = cur % gx;
        int iy = (cur / gx) % gy;
        int iz = cur / (gx * gy);
        for (int d = 0; d < 6; ++d) {
            int nx = ix + MSDF_D6[d][0];
            int ny = iy + MSDF_D6[d][1];
            int nz = iz + MSDF_D6[d][2];
            if (nx < 0 || nx >= gx || ny < 0 || ny >= gy || nz < 0 || nz >= gz) continue;
            int ni = (nz * gy + ny) * gx + nx;
            if (mask[ni] == from_val) {
                mask[ni] = to_val;
                bfs_q[tail++] = ni;
            }
        }
    }
    return tail;
}

static int msdf_extract_largest_cc(int gx, int gy, int gz,
                                   uint8_t *mask, int32_t *bfs_q) {
    int total = gx * gy * gz;
    int best_count = 0, best_seed = -1;
    for (int v = 0; v < total; ++v) {
        if (mask[v] != 1u) continue;
        int cnt = msdf_bfs_flood(gx, gy, gz, v, 1u, 2u, mask, bfs_q);
        if (cnt > best_count) { best_count = cnt; best_seed = v; }
    }
    if (best_count < 4 || best_seed < 0) return 0;
    return msdf_bfs_flood(gx, gy, gz, best_seed, 2u, 3u, mask, bfs_q);
}

static void msdf_compact_and_link(const msdf_build_config *cfg, float dx, float dy, float dz,
                                  const uint8_t *mask, int16_t *voxel_to_cell,
                                  int16_t *cell_coords, float *cell_pos,
                                  int16_t *nbr, uint8_t *deg, int N) {
    int gx = cfg->grid_x, gy = cfg->grid_y, gz = cfg->grid_z;
    int ci = 0;
    for (int iz = 0; iz < gz; ++iz) {
        float wz = (gz > 1) ? (cfg->min_z + ((float)iz + 0.5f) * dz)
                            : 0.5f * (cfg->min_z + cfg->max_z);
        for (int iy = 0; iy < gy; ++iy) {
            float wy = cfg->min_y + ((float)iy + 0.5f) * dy;
            for (int ix = 0; ix < gx; ++ix) {
                int vidx = (iz * gy + iy) * gx + ix;
                if (mask[vidx] != 3u) continue;
                voxel_to_cell[vidx] = (int16_t)ci;
                cell_coords[ci * 3 + 0] = (int16_t)ix;
                cell_coords[ci * 3 + 1] = (int16_t)iy;
                cell_coords[ci * 3 + 2] = (int16_t)iz;
                cell_pos[ci * 3 + 0] = cfg->min_x + ((float)ix + 0.5f) * dx;
                cell_pos[ci * 3 + 1] = wy;
                cell_pos[ci * 3 + 2] = wz;
                ci++;
            }
        }
    }
    for (int i = 0; i < N; ++i) {
        int ix = cell_coords[i * 3 + 0];
        int iy = cell_coords[i * 3 + 1];
        int iz = cell_coords[i * 3 + 2];
        uint8_t dg = 0;
        for (int d = 0; d < 6; ++d) {
            int nx = ix + MSDF_D6[d][0];
            int ny = iy + MSDF_D6[d][1];
            int nz = iz + MSDF_D6[d][2];
            int16_t nb = -1;
            if (nx >= 0 && nx < gx && ny >= 0 && ny < gy && nz >= 0 && nz < gz) {
                nb = voxel_to_cell[(nz * gy + ny) * gx + nx];
            }
            nbr[i * 6 + d] = nb;
            if (nb >= 0) dg++;
        }
        deg[i] = dg;
    }
}

static int msdf_init_basis(int N, int B, int gz, const float *cell_pos,
                           float *V, float *tmp1) {
    uint32_t rng = 0x9e3779b9u;
    int n_init = 0;
    for (int k = 0; k < B; ++k) {
        for (int i = 0; i < N; ++i) {
            float px = cell_pos[i * 3 + 0];
            float py = cell_pos[i * 3 + 1];
            float pz = cell_pos[i * 3 + 2];
            rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5;
            float r = ((float)(rng & 0xffffu) / 32768.0f) - 1.0f;
            float smooth = 0.0f;
            if (k == 0) smooth = px;
            else if (k == 1) smooth = py;
            else if (k == 2) smooth = (gz > 1) ? pz : (px * py);
            else if (k == 3) smooth = px * px - py * py;
            else if (k == 4) smooth = px * py;
            else if (k == 5) smooth = (gz > 1) ? (px * pz) : sinf(3.0f * px);
            else smooth = cosf((float)(k % 5 + 1) * px * 2.3f + (float)(k / 5) * py * 2.1f);
            tmp1[i] = smooth + 0.15f * r;
        }
        if (msdf_orthonormalize_col(V, N, n_init, tmp1)) n_init++;
    }
    return n_init;
}

typedef struct {
    const int16_t *nbr;
    const uint8_t *deg;
    int N, M, B, S, max_iters;
    float h, blend;
    float *V, *KV, *X_next, *P_dir, *tmp1, *tmp2, *H, *Q, *evals;
} msdf_lobpcg_ctx;

static void msdf_lobpcg_step(msdf_lobpcg_ctx *c, float *lam, int *has_P, int iter, float *out_res) {
    int N = c->N, B = c->B, S = c->S, ncols = B;
    float inv_h2 = 1.0f / (c->h * c->h), max_res = 0.0f;
    for (int k = 0; k < B; ++k) {
        const float *xk = c->V + (size_t)k * (size_t)N;
        const float *kxk = c->KV + (size_t)k * (size_t)N;
        double r2 = 0.0;
        for (int i = 0; i < N; ++i) {
            float ri = kxk[i] - lam[k] * xk[i];
            c->tmp1[i] = ri;
            r2 += (double)ri * (double)ri;
        }
        float rel_r = sqrtf((float)r2) / (fabsf(lam[k]) + 1e-4f);
        if (k < c->M && rel_r > max_res) max_res = rel_r;
        if (rel_r < 2e-3f && iter > 3) continue;
        msdf_precondition(c->nbr, c->deg, N, inv_h2, c->tmp1, c->tmp2);
        if (ncols < S && msdf_orthonormalize_col(c->V, N, ncols, c->tmp2)) {
            msdf_apply_K(c->nbr, c->deg, N, c->h, c->blend,
                         c->V + (size_t)ncols * (size_t)N,
                         c->KV + (size_t)ncols * (size_t)N, c->tmp1);
            ncols++;
        }
    }
    *out_res = max_res;
    if (max_res < 1e-3f && iter >= 6) return;
    if (*has_P) {
        for (int k = 0; k < B; ++k) {
            memcpy(c->tmp1, c->P_dir + (size_t)k * (size_t)N, (size_t)N * sizeof(float));
            if (ncols < S && msdf_orthonormalize_col(c->V, N, ncols, c->tmp1)) {
                msdf_apply_K(c->nbr, c->deg, N, c->h, c->blend,
                             c->V + (size_t)ncols * (size_t)N,
                             c->KV + (size_t)ncols * (size_t)N, c->tmp2);
                ncols++;
            }
        }
    }
    for (int i = 0; i < ncols; ++i) {
        const float *vi = c->V + (size_t)i * (size_t)N;
        for (int j = i; j < ncols; ++j) {
            float hij = msdf_dot(vi, c->KV + (size_t)j * (size_t)N, N);
            c->H[i * ncols + j] = hij;
            c->H[j * ncols + i] = hij;
        }
    }
    msdf_jacobi_sym(c->H, c->Q, c->evals, ncols);
    for (int k = 0; k < B; ++k) {
        float *xn = c->X_next + (size_t)k * (size_t)N;
        float *pd = c->P_dir + (size_t)k * (size_t)N;
        memset(xn, 0, (size_t)N * sizeof(float));
        memset(pd, 0, (size_t)N * sizeof(float));
        for (int col = 0; col < ncols; ++col) {
            float qck = c->Q[col * ncols + k];
            if (fabsf(qck) < 1e-9f) continue;
            const float *vc = c->V + (size_t)col * (size_t)N;
            for (int i = 0; i < N; ++i) xn[i] += qck * vc[i];
            if (col >= B) {
                for (int i = 0; i < N; ++i) pd[i] += qck * vc[i];
            }
        }
    }
    *has_P = 1;
    for (int k = 0; k < B; ++k) {
        memcpy(c->tmp1, c->X_next + (size_t)k * (size_t)N, (size_t)N * sizeof(float));
        msdf_orthonormalize_col(c->V, N, k, c->tmp1);
        msdf_apply_K(c->nbr, c->deg, N, c->h, c->blend,
                     c->V + (size_t)k * (size_t)N,
                     c->KV + (size_t)k * (size_t)N, c->tmp2);
        lam[k] = msdf_dot(c->V + (size_t)k * (size_t)N, c->KV + (size_t)k * (size_t)N, N);
    }
}

static void msdf_finalize_modes(int N, int M, const float *V, const float *lam,
                                float *eigenvalues, float *modes_out) {
    for (int k = 0; k < M; ++k) {
        eigenvalues[k] = (lam[k] > 1e-6f) ? lam[k] : 1e-6f;
        const float *src = V + (size_t)k * (size_t)N;
        float *dst = modes_out + (size_t)k * (size_t)N;
        float max_abs = 1e-6f;
        for (int i = 0; i < N; ++i) {
            float a = fabsf(src[i]);
            if (a > max_abs) max_abs = a;
        }
        float sign = 1.0f;
        for (int i = 0; i < N; ++i) {
            if (fabsf(src[i]) > 0.25f * max_abs) {
                sign = (src[i] >= 0.0f) ? 1.0f : -1.0f;
                break;
            }
        }
        float scale = sign / max_abs;
        for (int i = 0; i < N; ++i) dst[i] = src[i] * scale;
    }
}

MSDF_API int msdf_build(const msdf_build_config *cfg,
                        msdf_eval_fn sdf,
                        void *user_ctx,
                        void *model_buf,
                        size_t model_buf_bytes,
                        void *scratch_buf,
                        size_t scratch_buf_bytes,
                        msdf_model *out_model) {
    if (out_model) memset(out_model, 0, sizeof(*out_model));
    if (!cfg || !sdf || !model_buf || !scratch_buf || !out_model) return 0;
    int gx = cfg->grid_x, gy = cfg->grid_y, gz = cfg->grid_z;
    if (gx < 2 || gy < 2 || gz < 1) return 0;
    int M = cfg->num_modes < 1 ? 1 : (cfg->num_modes > MSDF_MAX_MODES ? MSDF_MAX_MODES : cfg->num_modes);
    int max_iters = (cfg->max_iters > 0) ? cfg->max_iters : 40;

    float dx = (cfg->max_x - cfg->min_x) / (float)gx;
    float dy = (cfg->max_y - cfg->min_y) / (float)gy;
    float dz = (gz > 1) ? ((cfg->max_z - cfg->min_z) / (float)gz) : dx;
    float h = (gz > 1) ? ((dx + dy + dz) / 3.0f) : (0.5f * (dx + dy));
    if (h <= 1e-7f) return 0;

    int total_voxels = gx * gy * gz;
    msdf_arena sa = { (uint8_t *)scratch_buf, scratch_buf_bytes, 0 };
    int16_t *voxel_to_cell = (int16_t *)msdf_arena_alloc(&sa, (size_t)total_voxels * sizeof(int16_t));
    int32_t *bfs_q         = (int32_t *)msdf_arena_alloc(&sa, (size_t)total_voxels * sizeof(int32_t));
    uint8_t *mask          = (uint8_t *)msdf_arena_alloc(&sa, (size_t)total_voxels * sizeof(uint8_t));
    if (!voxel_to_cell || !bfs_q || !mask) return 0;

    msdf_voxelize(cfg, sdf, user_ctx, dx, dy, dz, mask, voxel_to_cell);
    int N = msdf_extract_largest_cc(gx, gy, gz, mask, bfs_q);
    if (N < 4 || N > MSDF_MAX_CELLS) return 0;
    if (M > N - 2) M = N - 2;
    if (M < 1) return 0;

    msdf_arena ma = { (uint8_t *)model_buf, model_buf_bytes, 0 };
    int16_t *cell_coords = (int16_t *)msdf_arena_alloc(&ma, (size_t)N * 3u * sizeof(int16_t));
    float   *cell_pos    = (float   *)msdf_arena_alloc(&ma, (size_t)N * 3u * sizeof(float));
    float   *modes_out   = (float   *)msdf_arena_alloc(&ma, (size_t)N * (size_t)M * sizeof(float));
    int16_t *nbr         = (int16_t *)msdf_arena_alloc(&sa, (size_t)N * 6u * sizeof(int16_t));
    uint8_t *deg         = (uint8_t *)msdf_arena_alloc(&sa, (size_t)N * sizeof(uint8_t));
    if (!cell_coords || !cell_pos || !modes_out || !nbr || !deg) return 0;

    msdf_compact_and_link(cfg, dx, dy, dz, mask, voxel_to_cell, cell_coords, cell_pos, nbr, deg, N);

    int B = M + 2;
    if (B > MSDF_MAX_MODES + 2) B = MSDF_MAX_MODES + 2;
    if (B > N - 1) B = N - 1;
    int S = 3 * B;

    msdf_lobpcg_ctx ctx;
    ctx.nbr = nbr; ctx.deg = deg; ctx.N = N; ctx.S = S;
    ctx.max_iters = max_iters; ctx.h = h; ctx.blend = cfg->stiffness_blend;
    ctx.V      = (float *)msdf_arena_alloc(&sa, (size_t)N * (size_t)S * sizeof(float));
    ctx.KV     = (float *)msdf_arena_alloc(&sa, (size_t)N * (size_t)S * sizeof(float));
    ctx.X_next = (float *)msdf_arena_alloc(&sa, (size_t)N * (size_t)B * sizeof(float));
    ctx.P_dir  = (float *)msdf_arena_alloc(&sa, (size_t)N * (size_t)B * sizeof(float));
    ctx.tmp1   = (float *)msdf_arena_alloc(&sa, (size_t)N * sizeof(float));
    ctx.tmp2   = (float *)msdf_arena_alloc(&sa, (size_t)N * sizeof(float));
    ctx.H      = (float *)msdf_arena_alloc(&sa, (size_t)S * (size_t)S * sizeof(float));
    ctx.Q      = (float *)msdf_arena_alloc(&sa, (size_t)S * (size_t)S * sizeof(float));
    ctx.evals  = (float *)msdf_arena_alloc(&sa, (size_t)S * sizeof(float));
    if (!ctx.V || !ctx.KV || !ctx.X_next || !ctx.P_dir || !ctx.tmp1 || !ctx.tmp2 || !ctx.H || !ctx.Q || !ctx.evals) {
        return 0;
    }

    ctx.B = msdf_init_basis(N, B, gz, cell_pos, ctx.V, ctx.tmp1);
    if (M > ctx.B) M = ctx.B;
    ctx.M = M;

    float lam[MSDF_MAX_MODES + 4];
    memset(lam, 0, sizeof(lam));
    for (int k = 0; k < ctx.B; ++k) {
        msdf_apply_K(nbr, deg, N, h, cfg->stiffness_blend,
                     ctx.V + (size_t)k * (size_t)N, ctx.KV + (size_t)k * (size_t)N, ctx.tmp2);
        lam[k] = msdf_dot(ctx.V + (size_t)k * (size_t)N, ctx.KV + (size_t)k * (size_t)N, N);
    }

    int has_P = 0;
    for (int iter = 0; iter < max_iters; ++iter) {
        float max_res = 0.0f;
        msdf_lobpcg_step(&ctx, lam, &has_P, iter, &max_res);
        if (max_res < 1e-3f && iter >= 6) break;
    }

    out_model->num_cells = N; out_model->num_modes = M;
    out_model->grid_x = gx; out_model->grid_y = gy; out_model->grid_z = gz;
    out_model->min_x = cfg->min_x; out_model->min_y = cfg->min_y; out_model->min_z = cfg->min_z;
    out_model->dx = dx; out_model->dy = dy; out_model->dz = dz;
    out_model->stiffness_blend = cfg->stiffness_blend;
    out_model->cell_coords = cell_coords; out_model->cell_pos = cell_pos; out_model->modes = modes_out;
    msdf_finalize_modes(N, M, ctx.V, lam, out_model->eigenvalues, modes_out);
    return 1;
}

MSDF_API int msdf_nearest_cell(const msdf_model *model, float x, float y, float z) {
    if (!model || model->num_cells <= 0) return -1;
    int best = 0;
    float best_d2 = 1e30f;
    const float *pos = model->cell_pos;
    for (int i = 0; i < model->num_cells; ++i) {
        float dx = pos[i * 3 + 0] - x;
        float dy = pos[i * 3 + 1] - y;
        float dz = pos[i * 3 + 2] - z;
        float d2 = dx * dx + dy * dy + dz * dz;
        if (d2 < best_d2) {
            best_d2 = d2;
            best = i;
        }
    }
    return best;
}

MSDF_API float msdf_sample_mode(const msdf_model *model, int mode_idx, float x, float y, float z) {
    if (!model || mode_idx < 0 || mode_idx >= model->num_modes) return 0.0f;
    int c = msdf_nearest_cell(model, x, y, z);
    if (c < 0) return 0.0f;
    return model->modes[(size_t)mode_idx * (size_t)model->num_cells + (size_t)c];
}

MSDF_API void msdf_voice_reset(msdf_voice *voice) {
    if (!voice) return;
    for (int k = 0; k < MSDF_MAX_MODES; ++k) {
        voice->state_re[k] = 0.0f;
        voice->state_im[k] = 0.0f;
    }
    voice->mallet_amp = 0.0f;
    voice->mallet_phase = 0.0f;
    voice->scrape_lp = 0.0f;
}

MSDF_API void msdf_voice_init(msdf_voice *voice,
                              const msdf_model *model,
                              const msdf_material *mat,
                              float sample_rate,
                              float pitch_scale) {
    if (!voice || !model || !mat || sample_rate < 8000.0f) return;
    memset(voice, 0, sizeof(*voice));
    voice->num_modes = model->num_modes;
    voice->sample_rate = sample_rate;
    voice->rng = 0x243f6a88u;
    if (pitch_scale <= 0.01f) pitch_scale = 1.0f;

    float nyquist = 0.45f * sample_rate;
    float base_norm = 1.0f / sqrtf((float)model->num_modes + 1.0f);

    for (int k = 0; k < model->num_modes; ++k) {
        float lam = model->eigenvalues[k];
        float omega = mat->wave_speed * pitch_scale * sqrtf(lam > 1e-6f ? lam : 1e-6f);
        float freq = omega / (2.0f * MSDF_PI);
        if (freq < 45.0f) freq = 45.0f;
        if (freq > nyquist) freq = nyquist;

        float w_rad = 2.0f * MSDF_PI * freq;
        float damp = mat->damp_alpha + mat->damp_beta * w_rad * w_rad;
        if (damp < 0.15f) damp = 0.15f;

        float r = expf(-damp / sample_rate);
        float dtheta = w_rad / sample_rate;

        voice->freqs_hz[k] = freq;
        voice->decay_rates[k] = damp;
        voice->r_decay[k] = r;
        voice->cos_w[k] = r * cosf(dtheta);
        voice->sin_w[k] = r * sinf(dtheta);
        /* Frequency-dependent acoustic radiation rolloff */
        float roll = powf((freq / 440.0f) + 0.5f, 0.35f * (mat->brightness - 1.0f));
        voice->gain[k] = base_norm * roll / (1.0f + 0.08f * (float)k);
    }
}

MSDF_API void msdf_voice_strike(msdf_voice *voice,
                                const msdf_model *model,
                                float x, float y, float z,
                                float impulse) {
    if (!voice || !model || model->num_cells <= 0) return;
    int cell = msdf_nearest_cell(model, x, y, z);
    if (cell < 0) return;

    for (int k = 0; k < voice->num_modes && k < model->num_modes; ++k) {
        float phi = model->modes[(size_t)k * (size_t)model->num_cells + (size_t)cell];
        /* Excite imaginary component so waveform starts at 0 (zero click) with velocity = J * phi */
        voice->state_im[k] += impulse * phi * voice->gain[k];
    }
    /* Crisp ~1.2 ms contact transient */
    voice->mallet_amp = 0.22f * fabsf(impulse);
    voice->mallet_phase = 0.0f;
    voice->mallet_step = MSDF_PI / (0.0012f * voice->sample_rate);
}

MSDF_API void msdf_voice_scrape(msdf_voice *voice,
                                const msdf_model *model,
                                float x, float y, float z,
                                float velocity,
                                float pressure) {
    if (!voice || !model || model->num_cells <= 0) return;
    int cell = msdf_nearest_cell(model, x, y, z);
    if (cell < 0) return;

    /* Stochastic stick-slip micro-impulses scaled by surface speed & contact pressure */
    voice->rng ^= voice->rng << 13;
    voice->rng ^= voice->rng >> 17;
    voice->rng ^= voice->rng << 5;
    float white = ((float)(voice->rng & 0xffffu) / 32768.0f) - 1.0f;
    voice->scrape_lp = 0.65f * voice->scrape_lp + 0.35f * white;
    float excit = 0.14f * pressure * velocity * (white - 0.5f * voice->scrape_lp);

    for (int k = 0; k < voice->num_modes && k < model->num_modes; ++k) {
        float phi = model->modes[(size_t)k * (size_t)model->num_cells + (size_t)cell];
        voice->state_im[k] += excit * phi * voice->gain[k];
    }
}

MSDF_API void msdf_voice_render(msdf_voice *voice, float *out_pcm, int num_samples) {
    if (!voice || !out_pcm || num_samples <= 0) return;
    int M = voice->num_modes;
    for (int n = 0; n < num_samples; ++n) {
        float acc = 0.0f;
        for (int k = 0; k < M; ++k) {
            float re = voice->state_re[k];
            float im = voice->state_im[k];
            float c = voice->cos_w[k];
            float s = voice->sin_w[k];
            float nre = c * re - s * im;
            float nim = s * re + c * im;
            voice->state_re[k] = nre;
            voice->state_im[k] = nim;
            acc += nre;
        }
        if (voice->mallet_amp > 1e-5f) {
            voice->rng ^= voice->rng << 13;
            voice->rng ^= voice->rng >> 17;
            voice->rng ^= voice->rng << 5;
            float noise = ((float)(voice->rng & 0xffffu) / 32768.0f) - 1.0f;
            float env = sinf(voice->mallet_phase);
            acc += voice->mallet_amp * env * (0.65f + 0.35f * noise);
            voice->mallet_phase += voice->mallet_step;
            if (voice->mallet_phase >= MSDF_PI) {
                voice->mallet_amp = 0.0f;
            }
        }
        /* Gentle soft-clipping limiter to protect ears on rapid strikes */
        out_pcm[n] = tanhf(acc);
    }
}

#endif /* MODALSDF_IMPLEMENTATION */
#endif /* MODALSDF_H */
