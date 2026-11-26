/// Generador procedural clean-room del icono Poké-Core dentro de un cuadrado redondeado.
/// Se comparte entre `build.rs` (recurso `.ico` del `.exe`) y `main.rs` (`ViewportBuilder::with_icon`).

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend_rgba(dst: &mut [u8], sr: f32, sg: f32, sb: f32, sa: f32) {
    let a = sa.clamp(0.0, 1.0);
    if a <= 0.001 {
        return;
    }
    let dr = dst[0] as f32;
    let dg = dst[1] as f32;
    let db = dst[2] as f32;
    let da = dst[3] as f32 / 255.0;

    let out_a = a + da * (1.0 - a);
    if out_a <= 0.001 {
        dst[0] = 0;
        dst[1] = 0;
        dst[2] = 0;
        dst[3] = 0;
        return;
    }
    dst[0] = ((sr * a + dr * da * (1.0 - a)) / out_a).clamp(0.0, 255.0) as u8;
    dst[1] = ((sg * a + dg * da * (1.0 - a)) / out_a).clamp(0.0, 255.0) as u8;
    dst[2] = ((sb * a + db * da * (1.0 - a)) / out_a).clamp(0.0, 255.0) as u8;
    dst[3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
}

pub fn generate_rgba(size: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let half = s * 0.5;
    let pad = s * 0.04;
    let box_half = half - pad;
    let radius = s * 0.22;
    let aa = (1.2 / s).max(0.75) * (s / 64.0).max(0.9);
    let ball_r = s * 0.34;
    let band_half = (s * 0.042).max(1.2);
    let core_outer = ball_r * 0.35;
    let core_inner = ball_r * 0.20;

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = px - half;
            let dy = py - half;

            let idx = ((y * size + x) * 4) as usize;
            let pix = &mut buf[idx..idx + 4];

            // 1. SDF de cuadrado redondeado
            let qx = dx.abs() - (box_half - radius);
            let qy = dy.abs() - (box_half - radius);
            let sd_box = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
            let box_alpha = 1.0 - smoothstep(-aa, aa, sd_box);
            if box_alpha <= 0.001 {
                continue;
            }

            // Fondo azul noche con ligero degradado vertical
            let grad_t = (py / s).clamp(0.0, 1.0);
            let mut bg_r = 22.0 - grad_t * 8.0;
            let mut bg_g = 30.0 - grad_t * 12.0;
            let mut bg_b = 48.0 - grad_t * 16.0;

            // Borde luminoso sutil del cuadrado redondeado (dorado arriba, azul abajo)
            let rim_band = smoothstep(-aa * 2.4, -aa * 0.6, sd_box);
            if rim_band > 0.0 {
                let rim_t = 1.0 - grad_t;
                bg_r += rim_band * (40.0 + rim_t * 145.0);
                bg_g += rim_band * (58.0 + rim_t * 115.0);
                bg_b += rim_band * (95.0 - rim_t * 50.0);
            }
            blend_rgba(pix, bg_r, bg_g, bg_b, box_alpha);

            // 2. Esfera Poké-Core centrada
            let dist = dx.hypot(dy);
            let ball_alpha = 1.0 - smoothstep(ball_r - aa, ball_r + aa, dist);
            if ball_alpha > 0.001 {
                // Hemisferio superior carmesí vs inferior hueso/slate claro
                let top_mix = 1.0 - smoothstep(-aa, aa, dy);
                let hi = (1.0 - ((dx + ball_r * 0.28).hypot(dy + ball_r * 0.32) / (ball_r * 1.1))).clamp(0.0, 1.0);
                let top_r = 212.0 + hi * 35.0;
                let top_g = 26.0 + hi * 34.0;
                let top_b = 58.0 + hi * 28.0;

                let shade = (dy / ball_r).clamp(0.0, 1.0);
                let bot_r = 242.0 - shade * 28.0;
                let bot_g = 246.0 - shade * 24.0;
                let bot_b = 252.0 - shade * 18.0;

                let mut br = bot_r + (top_r - bot_r) * top_mix;
                let mut bg = bot_g + (top_g - bot_g) * top_mix;
                let mut bb = bot_b + (top_b - bot_b) * top_mix;

                // Banda horizontal oscura
                let band_alpha = 1.0 - smoothstep(band_half - aa, band_half + aa, dy.abs());
                br = br * (1.0 - band_alpha) + 12.0 * band_alpha;
                bg = bg * (1.0 - band_alpha) + 15.0 * band_alpha;
                bb = bb * (1.0 - band_alpha) + 22.0 * band_alpha;

                // Aro exterior oscuro de la esfera
                let outer_ring = smoothstep(ball_r - aa * 2.4, ball_r - aa * 0.8, dist);
                br = br * (1.0 - outer_ring * 0.85) + 10.0 * (outer_ring * 0.85);
                bg = bg * (1.0 - outer_ring * 0.85) + 13.0 * (outer_ring * 0.85);
                bb = bb * (1.0 - outer_ring * 0.85) + 20.0 * (outer_ring * 0.85);

                blend_rgba(pix, br, bg, bb, ball_alpha);
            }

            // 3. Núcleo central oscuro + botón luminoso dorado/blanco
            let core_outer_alpha = 1.0 - smoothstep(core_outer - aa, core_outer + aa, dist);
            if core_outer_alpha > 0.001 {
                blend_rgba(pix, 12.0, 15.0, 22.0, core_outer_alpha);
            }
            let core_inner_alpha = 1.0 - smoothstep(core_inner - aa, core_inner + aa, dist);
            if core_inner_alpha > 0.001 {
                let ring_gold = smoothstep(core_inner * 0.55, core_inner * 0.95, dist);
                let cr = 248.0 + ring_gold * 7.0;
                let cg = 250.0 - ring_gold * 47.0;
                let cb = 252.0 - ring_gold * 247.0;
                blend_rgba(pix, cr, cg, cb, core_inner_alpha);
            }
        }
    }

    buf
}
