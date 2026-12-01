#define MODALSDF_IMPLEMENTATION
#include "../include/modalsdf.h"

#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <math.h>
#include <time.h>

/* ---- Test SDFs ---- */
static float sdf_unit_square_2d(float x, float y, float z, void *ctx) {
    (void)z; (void)ctx;
    float dx = fabsf(x - 0.5f) - 0.5f;
    float dy = fabsf(y - 0.5f) - 0.5f;
    return (dx > dy) ? dx : dy;
}

static float sdf_hollow_bell_3d(float x, float y, float z, void *ctx) {
    (void)ctx;
    /* Flared bell centered around y in [-0.7, 0.7] */
    float r_xz = sqrtf(x * x + z * z);
    float t = (y + 0.7f) / 1.4f; /* 0 = rim (bottom), 1 = crown (top) */
    if (t < 0.0f) t = 0.0f;
    if (t > 1.0f) t = 1.0f;
    float target_r = 0.78f - 0.42f * t * t;
    float wall = 0.14f;
    float d_shell = fabsf(r_xz - target_r) - wall;
    /* Close the crown at top (y > 0.45) */
    float d_crown = sqrtf(r_xz * r_xz + (y - 0.52f) * (y - 0.52f)) - 0.44f;
    float d_y = fabsf(y) - 0.68f;
    float d_body = (d_shell > d_y) ? d_shell : d_y;
    return (d_body < d_crown) ? d_body : d_crown;
}

static float sdf_box3(float x, float y, float z, float bx, float by, float bz) {
    float qx = fabsf(x) - bx, qy = fabsf(y) - by, qz = fabsf(z) - bz;
    float mx = qx > 0.0f ? qx : 0.0f;
    float my = qy > 0.0f ? qy : 0.0f;
    float mz = qz > 0.0f ? qz : 0.0f;
    float out = sqrtf(mx * mx + my * my + mz * mz);
    float in_d = (qx > qy ? (qx > qz ? qx : qz) : (qy > qz ? qy : qz));
    return out + (in_d < 0.0f ? in_d : 0.0f);
}

static float sdf_tuning_fork_3d(float x, float y, float z, void *ctx) {
    (void)ctx;
    float left_prong  = sdf_box3(x + 0.36f, y - 0.25f, z, 0.14f, 0.58f, 0.14f);
    float right_prong = sdf_box3(x - 0.36f, y - 0.25f, z, 0.14f, 0.58f, 0.14f);
    float bridge      = sdf_box3(x,         y + 0.26f, z, 0.50f, 0.14f, 0.14f);
    float handle      = sdf_box3(x,         y + 0.58f, z, 0.14f, 0.32f, 0.14f);
    float d = left_prong < right_prong ? left_prong : right_prong;
    if (bridge < d) d = bridge;
    if (handle < d) d = handle;
    return d;
}

static void write_wav_mono(const char *path, const float *samples, int n, int sr) {
    FILE *f = fopen(path, "wb");
    if (!f) return;
    uint32_t data_bytes = (uint32_t)n * 2u;
    uint32_t chunk_size = 36u + data_bytes;
    uint16_t audio_fmt = 1, channels = 1, bits = 16;
    uint32_t byte_rate = (uint32_t)sr * 2u;
    uint16_t block_align = 2;
    uint32_t fmt_size = 16;
    fwrite("RIFF", 1, 4, f); fwrite(&chunk_size, 4, 1, f); fwrite("WAVE", 1, 4, f);
    fwrite("fmt ", 1, 4, f); fwrite(&fmt_size, 4, 1, f); fwrite(&audio_fmt, 2, 1, f);
    fwrite(&channels, 2, 1, f); fwrite(&sr, 4, 1, f); fwrite(&byte_rate, 4, 1, f);
    fwrite(&block_align, 2, 1, f); fwrite(&bits, 2, 1, f);
    fwrite("data", 1, 4, f); fwrite(&data_bytes, 4, 1, f);
    for (int i = 0; i < n; ++i) {
        float s = samples[i];
        if (s > 1.0f) s = 1.0f;
        if (s < -1.0f) s = -1.0f;
        int16_t v = (int16_t)(s * 32767.0f);
        fwrite(&v, 2, 1, f);
    }
    fclose(f);
}

static int test_2d_plate_analytical(void) {
    /* Analytical Neumann eigenvalues of [0,1]^2: pi^2 * (m^2 + n^2) */
    const float pi2 = MSDF_PI * MSDF_PI;
    const float expected[7] = {
        1.0f * pi2, 1.0f * pi2, 2.0f * pi2,
        4.0f * pi2, 4.0f * pi2, 5.0f * pi2, 5.0f * pi2
    };

    msdf_build_config cfg = {
        24, 24, 1,
        0.0f, 0.0f, 0.0f,
        1.0f, 1.0f, 1.0f,
        10, 45, 0.0f /* pure Neumann Laplacian */
    };
    int max_cells = 24 * 24;
    size_t mbytes = msdf_model_buffer_bytes(max_cells, cfg.num_modes);
    size_t sbytes = msdf_scratch_bytes(24, 24, 1, max_cells, cfg.num_modes);
    void *mbuf = malloc(mbytes);
    void *sbuf = malloc(sbytes);
    msdf_model model;

    clock_t t0 = clock();
    int ok = msdf_build(&cfg, sdf_unit_square_2d, NULL, mbuf, mbytes, sbuf, sbytes, &model);
    double ms = 1000.0 * (double)(clock() - t0) / (double)CLOCKS_PER_SEC;
    if (!ok) {
        fprintf(stderr, "FAIL: 2D plate build failed\n");
        free(mbuf); free(sbuf);
        return 0;
    }

    float max_rel_err = 0.0f;
    for (int k = 0; k < 7; ++k) {
        float err = fabsf(model.eigenvalues[k] - expected[k]) / expected[k];
        if (err > max_rel_err) max_rel_err = err;
        if (err > 0.03f) {
            fprintf(stderr, "FAIL: mode %d got %.4f, expected %.4f (err=%.2f%%)\n",
                    k, model.eigenvalues[k], expected[k], err * 100.0f);
            free(mbuf); free(sbuf);
            return 0;
        }
    }
    printf("[PASS] 2D [0,1]^2 analytical Neumann modes (N=%d, max_err=%.2f%%, build=%.1f ms)\n",
           model.num_cells, max_rel_err * 100.0f, ms);

    free(mbuf); free(sbuf);
    return 1;
}

static int test_3d_bell_and_strike_position(void) {
    msdf_build_config cfg = {
        18, 18, 18,
        -1.0f, -1.0f, -1.0f,
         1.0f,  1.0f,  1.0f,
        16, 35, 0.65f /* stiff bell shell */
    };
    int max_cells = 3500;
    size_t mbytes = msdf_model_buffer_bytes(max_cells, cfg.num_modes);
    size_t sbytes = msdf_scratch_bytes(18, 18, 18, max_cells, cfg.num_modes);
    void *mbuf = malloc(mbytes);
    void *sbuf = malloc(sbytes);
    msdf_model model;

    clock_t t0 = clock();
    int ok = msdf_build(&cfg, sdf_hollow_bell_3d, NULL, mbuf, mbytes, sbuf, sbytes, &model);
    double build_ms = 1000.0 * (double)(clock() - t0) / (double)CLOCKS_PER_SEC;
    if (!ok || model.num_cells < 200) {
        fprintf(stderr, "FAIL: 3D bell build failed (ok=%d, cells=%d)\n", ok, model.num_cells);
        free(mbuf); free(sbuf);
        return 0;
    }

    /* Check strike-position dependence: rim (0.72, -0.55, 0) vs crown (0.0, 0.62, 0) */
    int c_rim   = msdf_nearest_cell(&model, 0.72f, -0.55f, 0.0f);
    int c_crown = msdf_nearest_cell(&model, 0.0f,   0.62f, 0.0f);
    float diff_l2 = 0.0f;
    for (int k = 0; k < model.num_modes; ++k) {
        float a = model.modes[(size_t)k * (size_t)model.num_cells + (size_t)c_rim];
        float b = model.modes[(size_t)k * (size_t)model.num_cells + (size_t)c_crown];
        diff_l2 += (a - b) * (a - b);
    }
    if (diff_l2 < 0.5f) {
        fprintf(stderr, "FAIL: strike positions did not differentiate modes (diff_l2=%.3f)\n", diff_l2);
        free(mbuf); free(sbuf);
        return 0;
    }

    msdf_material bronze = msdf_get_material(MSDF_MAT_BRONZE);
    msdf_voice voice;
    msdf_voice_init(&voice, &model, &bronze, 48000.0f, 1.0f);
    msdf_voice_strike(&voice, &model, 0.72f, -0.55f, 0.0f, 1.0f);

    const int N_SAMPLES = 48000; /* 1 second */
    float *pcm = (float *)malloc((size_t)N_SAMPLES * sizeof(float));
    if (!pcm) {
        fprintf(stderr, "FAIL: out of memory allocating PCM\n");
        free(mbuf); free(sbuf);
        return 0;
    }
    clock_t r0 = clock();
    msdf_voice_render(&voice, pcm, N_SAMPLES);
    double render_ms = 1000.0 * (double)(clock() - r0) / (double)CLOCKS_PER_SEC;

    /* Verify non-silent, finite, and decaying audio */
    double e_start = 0.0, e_end = 0.0;
    for (int i = 0; i < 4800; ++i) {
        if (!isfinite(pcm[i])) { fprintf(stderr, "FAIL: NaN/Inf in PCM\n"); return 0; }
        e_start += (double)pcm[i] * (double)pcm[i];
    }
    for (int i = N_SAMPLES - 4800; i < N_SAMPLES; ++i) {
        e_end += (double)pcm[i] * (double)pcm[i];
    }
    if (e_start < 1.0 || e_end >= e_start) {
        fprintf(stderr, "FAIL: unexpected audio envelope (e_start=%.2f, e_end=%.2f)\n", e_start, e_end);
        return 0;
    }

    write_wav_mono("tests/out/bell_rim.wav", pcm, N_SAMPLES, 48000);
    printf("[PASS] 3D Bronze Bell (N=%d cells, %d modes, build=%.1f ms, 1s audio=%.2f ms = %.2f%% core)\n",
           model.num_cells, model.num_modes, build_ms, render_ms, render_ms / 10.0);
    printf("       Fundamental freqs (Hz): %.1f, %.1f, %.1f, %.1f, %.1f, %.1f\n",
           voice.freqs_hz[0], voice.freqs_hz[1], voice.freqs_hz[2],
           voice.freqs_hz[3], voice.freqs_hz[4], voice.freqs_hz[5]);

    /* Also test Tuning Fork + Scrape synthesis */
    ok = msdf_build(&cfg, sdf_tuning_fork_3d, NULL, mbuf, mbytes, sbuf, sbytes, &model);
    if (!ok) { fprintf(stderr, "FAIL: tuning fork build failed\n"); return 0; }
    msdf_material steel = msdf_get_material(MSDF_MAT_STEEL);
    msdf_voice_init(&voice, &model, &steel, 48000.0f, 1.0f);
    for (int block = 0; block < 300; ++block) {
        float y = -0.3f + 0.003f * (float)block;
        msdf_voice_scrape(&voice, &model, 0.36f, y, 0.0f, 0.8f, 1.0f);
        msdf_voice_render(&voice, pcm + block * 160, 160);
    }
    double e_scrape = 0.0;
    for (int i = 0; i < N_SAMPLES; ++i) e_scrape += (double)pcm[i] * (double)pcm[i];
    if (e_scrape < 0.01) {
        fprintf(stderr, "FAIL: scrape synthesis silent\n");
        return 0;
    }
    printf("[PASS] 3D Steel Tuning Fork + scrape synthesis (N=%d cells, f0=%.1f Hz, scratch=%zu KB)\n",
           model.num_cells, voice.freqs_hz[0], sbytes / 1024u);

    free(pcm); free(mbuf); free(sbuf);
    return 1;
}

int main(void) {
    printf("=== ModalSDF C99 Test Suite ===\n");
    if (!test_2d_plate_analytical()) return 1;
    if (!test_3d_bell_and_strike_position()) return 1;
    printf("ALL MODALSDF C99 TESTS PASSED!\n");
    return 0;
}
