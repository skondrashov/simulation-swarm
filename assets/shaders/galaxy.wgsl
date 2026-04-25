#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
}

struct GalaxyMaterial {
    time: f32,
    core_color: vec4<f32>,
    arm_color: vec4<f32>,
    galaxy_seed: f32,
    galaxy_type: f32,
    integration: f32, // 0=natural, 1=fully integrated by the Whisper
};

@group(2) @binding(0) var<uniform> material: GalaxyMaterial;

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x),
               mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn star_layer(uv: vec2<f32>, scale: f32, seed: f32) -> f32 {
    let pos = uv * scale + vec2<f32>(seed * 100.0, seed * 200.0);
    let cell = floor(pos);
    let local = fract(pos) - 0.5;
    let offset = vec2<f32>(hash21(cell) - 0.5, hash21(cell + vec2(17.0, 31.0)) - 0.5) * 0.6;
    let d = length(local - offset);
    let size = 0.015 + hash21(cell + vec2(53.0, 67.0)) * 0.04;
    return smoothstep(size, size * 0.1, d) * step(0.4, hash21(cell + vec2(89.0, 97.0)));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = material.time;
    let seed = material.galaxy_seed;

    let uv = in.uv * 2.0 - 1.0;
    let dist = length(uv);
    if dist > 1.0 { discard; }

    // === Continuous parameters derived from seed — every galaxy unique ===

    // Rotation
    let rot_period = 50000.0 + fract(seed * 31.1) * 100000.0;
    let rot = t * 6.28318 / rot_period + seed * 6.28;
    let cr = cos(rot); let sr = sin(rot);
    var uv_r = vec2<f32>(uv.x * cr - uv.y * sr, uv.x * sr + uv.y * cr);

    // Shape
    let squash = 0.5 + fract(seed * 19.1) * 1.0;           // 0.5 - 1.5
    uv_r.y *= squash;
    let radial = length(uv_r);
    let angle = atan2(uv_r.y, uv_r.x);

    // Inner twist
    let twist = fract(seed * 23.7) * 0.4 * exp(-radial * radial * 3.0);
    let ct = cos(twist * 6.28); let st = sin(twist * 6.28);
    let uv_tw = vec2<f32>(uv_r.x * ct - uv_r.y * st, uv_r.x * st + uv_r.y * ct);
    let ang_tw = atan2(uv_tw.y, uv_tw.x);
    let rad_tw = length(uv_tw);

    // === Continuous feature strengths (0-1 each, all coexist) ===

    // Spiral arms — prefer even counts (2, 4), occasionally 1, 3, 5, 6
    // Roll decides: 0-0.4 → 2 arms, 0.4-0.75 → 4 arms, 0.75-0.85 → 6, 0.85-0.92 → 3, 0.92-0.97 → 1, 0.97-1.0 → 5
    let arm_roll = fract(seed * 7.3);
    let arm_count = select(2.0,
                    select(4.0,
                    select(6.0,
                    select(3.0,
                    select(1.0, 5.0, arm_roll > 0.97),
                    arm_roll > 0.92),
                    arm_roll > 0.85),
                    arm_roll > 0.75),
                    arm_roll > 0.4);
    // Tightness: lower = thicker, straighter arms; higher = thin, wispy, curved
    let tight_roll = fract(seed * 3.7);
    let arm_tight_mag = 0.8 + tight_roll * tight_roll * 4.0;  // quadratic: biased toward lower (straighter)
    let arm_tight = select(arm_tight_mag, -arm_tight_mag, fract(seed * 13.9) > 0.5); // 50% chance to wind the other way
    let arm_sharpness = 0.8 + fract(seed * 9.1) * 1.5;       // lower = thicker arms
    let arm_raw = pow(max(cos((ang_tw - rad_tw * arm_tight) * arm_count), 0.0), arm_sharpness);
    // Per-arm brightness variation via angle
    let arm_var = 0.4 + 0.6 * (0.5 + 0.5 * sin(ang_tw * arm_count * 0.5 + seed * 17.0));
    // Spirals are polarizing: ~60% have clear arms, ~40% are smooth (elliptical/lenticular)
    let spiral_roll = fract(seed * 41.3);
    let spiral_strength = select(fract(seed * 44.7) * 0.08, 0.5 + fract(seed * 44.7) * 0.5, spiral_roll > 0.4);

    // Central bar
    let bar_raw = exp(-radial * radial * (4.0 + fract(seed * 5.5) * 8.0))
                * pow(max(cos(angle + fract(seed * 47.0) * 3.14), 0.0), 2.0 + fract(seed * 51.0) * 4.0);
    // Bars are a continuous spectrum — some hint of bar in most spirals
    let bar_strength = fract(seed * 29.3) * spiral_strength;

    // Ring
    let ring_radius = 0.35 + fract(seed * 8.7) * 0.35;
    let ring_width = 0.04 + fract(seed * 12.3) * 0.12;
    let ring_raw = exp(-pow(radial - ring_radius, 2.0) / (ring_width * ring_width));
    // Second ring for some galaxies
    let ring2_r = ring_radius * (0.5 + fract(seed * 33.0) * 0.3);
    let ring2_w = ring_width * (0.6 + fract(seed * 37.0) * 0.8);
    let ring2 = exp(-pow(radial - ring2_r, 2.0) / (ring2_w * ring2_w)) * fract(seed * 43.0);
    // Rings: resonance rings in barred spirals, standalone rings in armless galaxies, rare collisions
    let resonance_ring = bar_strength * fract(seed * 53.7) * 0.8;
    let collision_ring = select(0.0, 0.7 + fract(seed * 57.1) * 0.3, fract(seed * 59.3) > 0.85); // 15% chance
    // Armless galaxies get an independent ring chance (~30% of ellipticals have rings)
    let elliptical_ring = select(0.0, 0.5 + fract(seed * 55.3) * 0.5, spiral_strength < 0.15 && fract(seed * 63.1) > 0.7);
    let ring_strength = max(max(resonance_ring, collision_ring), elliptical_ring);

    // Smooth elliptical envelope
    let ellip_falloff = 2.0 + fract(seed * 6.3) * 6.0;
    let ellip_raw = exp(-radial * radial * ellip_falloff);
    let ellip_strength = 1.0 - spiral_strength * 0.7;         // less spiral = more smooth

    // Irregularity (chaotic clumps)
    let n1 = noise2(uv_tw * (2.0 + fract(seed * 61.0) * 4.0) + vec2(seed * 50.0, 0.0));
    let n2 = noise2(uv_tw * (4.0 + fract(seed * 67.0) * 6.0) + vec2(0.0, seed * 70.0));
    let irreg_raw = pow(n1 * n2, 0.4) * smoothstep(0.95, 0.25, radial);
    let irreg_strength = fract(seed * 71.3) * fract(seed * 71.3) * fract(seed * 71.3); // cubed = rare

    // Clump detail in arms
    let clump = noise2(vec2(ang_tw * arm_count * 1.5 + seed * 80.0, rad_tw * 4.0));

    // === Combine all features ===
    let spiral = arm_raw * arm_var * (0.5 + clump * 0.5) * spiral_strength;
    let bar = bar_raw * bar_strength;
    let ring = (ring_raw + ring2) * ring_strength;
    let ellip = ellip_raw * ellip_strength * 0.6;
    let irreg = irreg_raw * irreg_strength;

    let density = 0.03 + spiral * 1.0 + bar * 0.7 + ring * 0.9 + ellip * 0.7 + irreg * 0.8;
    let glow = spiral * 0.4 + bar * 0.3 + ring * 0.35 + ellip * 0.06 + irreg * 0.1;
    let glow_faded = glow * smoothstep(1.0, 0.1, radial);

    // Core: armless galaxies get larger cores; spirals stay tight
    let base_core = 0.02 + pow(fract(seed * 11.3), 2.0) * 0.15;
    let core_size = base_core + (1.0 - spiral_strength) * 0.08; // ellipticals get up to 0.08 extra
    let core = exp(-radial * radial / (core_size * core_size));
    let halo_size = core_size * (1.2 + fract(seed * 14.7) * 1.5);
    let halo = exp(-radial * radial / (halo_size * halo_size)) * (0.03 + fract(seed * 16.3) * 0.07);

    // === Stars ===
    let s1 = star_layer(uv_tw, 25.0, seed) * density;
    let s2 = star_layer(uv_tw, 50.0, seed + 1.0) * density;
    let s3 = star_layer(uv_tw, 100.0, seed + 2.0) * density * 0.5;
    let s4 = star_layer(uv_tw, 200.0, seed + 3.0) * density * 0.25;
    let twinkle = 0.8 + 0.2 * sin(t * 1.5 + uv.x * 8.0 + uv.y * 6.0);
    let total_stars = (s1 + s2 * 0.7 + s3 * 0.4 + s4 * 0.2) * twinkle;

    // === Color — rich multicolor variation ===
    let core_col = material.core_color.rgb;
    let arm_col = material.arm_color.rgb;

    // Radial color gradient
    let color_mix = smoothstep(0.1 + fract(seed * 83.0) * 0.3, 0.4 + fract(seed * 87.0) * 0.4, radial);
    let base_tint = mix(core_col, arm_col, color_mix);

    // Star-forming regions: bright blue-white knots scattered in arms
    let sf_noise = noise2(uv_tw * (6.0 + fract(seed * 91.0) * 4.0) + vec2(seed * 30.0, seed * 40.0));
    let star_forming = smoothstep(0.6, 0.85, sf_noise) * spiral * 0.7;
    let sf_color = vec3<f32>(0.4, 0.6, 1.0); // blue-white

    // Dust lanes: dark reddish streaks between arms
    let dust_noise = noise2(uv_tw * (3.0 + fract(seed * 93.0) * 3.0) + vec2(seed * 55.0, 0.0));
    let dust = smoothstep(0.45, 0.55, dust_noise) * (1.0 - spiral) * smoothstep(0.8, 0.2, radial) * 0.3;
    let dust_color = vec3<f32>(0.4, 0.15, 0.05); // warm brown-red

    // Per-arm hue shift: each arm gets a slightly different color
    let arm_angle_color = sin(ang_tw * arm_count * 0.5 + seed * 23.0) * 0.5 + 0.5;
    let arm_shift = mix(arm_col, arm_col.zxy * 0.8 + vec3(0.1, 0.05, 0.15), arm_angle_color * 0.4);
    let arm_hue = mix(arm_shift, core_col * 0.7 + arm_shift * 0.3, spiral * 0.3);

    // Combine: base + star forming regions + dust
    let star_tint = mix(core_col, arm_hue, color_mix)
                  + sf_color * star_forming
                  - dust_color * dust;

    let edge_fade = smoothstep(1.0, 0.7, dist);

    var color = star_tint * total_stars * 2.0
              + arm_col * glow_faded
              + core_col * (core * 3.0 + halo);

    var alpha = (total_stars * 0.9 + glow_faded * 0.5 + core + halo * 0.5) * edge_fade;

    // === Whisper Integration — membrane shader effects ===
    let integ = material.integration;
    if integ > 0.001 {
        // Radial gradient: strongest at center, fades to zero at edges
        let iri_fade = smoothstep(0.9, 0.05, radial);
        let local_integ = integ * iri_fade;

        if local_integ > 0.001 {
            let wp = in.world_position.xyz;
            let normal = normalize(in.world_normal);
            let view_dir = normalize(wp - view.world_position.xyz);

            // Spiral ripple normal perturbation (same as bubble membrane pat==5)
            let w_angle = atan2(wp.z, wp.x);
            let w_dist = length(wp.xz);
            let spiral_ripple = sin(w_angle * 3.0 + w_dist * 2.0 - t * 0.8);
            let tangent = vec3<f32>(-wp.z, 0.0, wp.x) / max(w_dist, 0.1);
            let normal_offset = tangent * cos(w_angle * 3.0 + w_dist * 2.0 - t * 0.8) * 0.3;
            let perturbed_normal = normalize(normal + normal_offset * local_integ);

            // Fresnel from view angle (same formula as bubble membrane)
            let ndotv = abs(dot(perturbed_normal, -view_dir));
            let fresnel = pow(1.0 - ndotv, 2.5);

            // Iridescent color shift from perturbed normal (same as membrane)
            let iri_phase = ndotv * 6.28 + wp.x * 0.5 + wp.z * 0.3 + t * 0.5;
            let iri_r = 0.5 + 0.5 * sin(iri_phase);
            let iri_g = 0.5 + 0.5 * sin(iri_phase + 2.09);
            let iri_b = 0.5 + 0.5 * sin(iri_phase + 4.19);
            let iridescence = vec3<f32>(iri_r, iri_g, iri_b);

            // Membrane-style color: base tint blended with iridescent fresnel edge
            let whisper_base = vec3<f32>(0.5, 0.2, 0.8) * 0.5;
            let whisper_edge = vec3<f32>(1.0, 0.6, 1.0);
            let edge_effect = mix(iridescence, whisper_edge, 0.15);
            let membrane_color = mix(whisper_base, whisper_edge * edge_effect * 2.5, fresnel);

            // Stars within the integration (same as membrane interior)
            let star_pos_i = vec2<f32>(wp.x, wp.y + wp.z);
            let star_grid = star_pos_i * 3.0;
            let star_cell = floor(star_grid);
            let star_local = fract(star_grid) - 0.5;
            let star_off = vec2<f32>(hash21(star_cell) - 0.5, hash21(star_cell + vec2(17.0, 31.0)) - 0.5) * 0.6;
            let star_d = length(star_local - star_off);
            let star_size = 0.02 + hash21(star_cell + vec2(53.0, 67.0)) * 0.04;
            let star_bright = smoothstep(star_size, star_size * 0.1, star_d)
                            * step(0.5, hash21(star_cell + vec2(89.0, 97.0)));

            let star_color_i = mix(vec3(0.9, 0.8, 1.0), whisper_edge, 0.5) * star_bright * 3.0;

            // Blend natural galaxy → membrane look, shaped by galaxy density
            let shape_mask = density + core * 2.0 + 0.05;
            let integrated_color = (membrane_color + star_color_i) * shape_mask;
            color = mix(color, integrated_color * 3.0, local_integ * 0.7);

            // Fresnel adds alpha at edges
            let membrane_alpha = (0.08 + fresnel * 0.5 + star_bright * 0.4) * shape_mask;
            alpha = mix(alpha, membrane_alpha, local_integ * 0.6);
        }
    }

    if alpha < 0.005 { discard; }

    return vec4<f32>(color, alpha);
}
