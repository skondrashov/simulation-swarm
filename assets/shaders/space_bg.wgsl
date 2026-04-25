#import bevy_pbr::{
    forward_io::VertexOutput,
}

struct SpaceMaterial {
    time: f32,
};

@group(2) @binding(0) var<uniform> material: SpaceMaterial;

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash31(p: vec3<f32>) -> f32 {
    var p3 = fract(p * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Value noise in 3D for nebula clouds
fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);

    let n000 = hash31(i);
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));

    let x0 = mix(n000, n100, u.x);
    let x1 = mix(n010, n110, u.x);
    let x2 = mix(n001, n101, u.x);
    let x3 = mix(n011, n111, u.x);

    return mix(mix(x0, x1, u.y), mix(x2, x3, u.y), u.z);
}

// Fractal brownian motion for nebula clouds
fn fbm(p: vec3<f32>) -> f32 {
    var val = 0.0;
    var amp = 0.5;
    var pos = p;
    for (var i = 0; i < 5; i++) {
        val += noise3(pos) * amp;
        pos *= 2.0;
        amp *= 0.5;
    }
    return val;
}

// Star field at a given scale
fn stars(dir: vec3<f32>, scale: f32) -> f32 {
    let grid = dir * scale;
    let cell = floor(grid);
    let local = fract(grid) - 0.5;

    let star_offset = vec3<f32>(
        hash31(cell) - 0.5,
        hash31(cell + vec3<f32>(17.0, 31.0, 43.0)) - 0.5,
        hash31(cell + vec3<f32>(59.0, 71.0, 83.0)) - 0.5,
    ) * 0.7;

    let dist = length(local - star_offset);
    let star_size = 0.02 + hash31(cell + vec3<f32>(97.0, 13.0, 29.0)) * 0.04;
    let brightness = smoothstep(star_size, star_size * 0.2, dist);

    // Only some cells have stars
    let has_star = step(0.7, hash31(cell + vec3<f32>(41.0, 67.0, 89.0)));

    // Slight twinkle
    let twinkle = 0.7 + 0.3 * sin(material.time * (1.0 + hash31(cell) * 2.0) + hash31(cell + vec3<f32>(7.0, 0.0, 0.0)) * 6.28);

    return brightness * has_star * twinkle;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Direction from center of the sky sphere
    let dir = normalize(in.world_position.xyz);

    // === Deep space base ===
    let base = vec3<f32>(0.002, 0.002, 0.008); // near-black with hint of blue

    // === Nebula clouds ===
    // Mostly empty space — nebulae are rare and localized
    let nebula_pos = dir * 3.0;

    // Main nebula: purple/magenta — one bright patch, high threshold
    let n1 = fbm(nebula_pos + vec3<f32>(10.0, 20.0, 30.0));
    let nebula1_mask = smoothstep(0.6, 0.85, n1); // very selective — only the densest regions
    let nebula1_col = vec3<f32>(0.05, 0.008, 0.07) * nebula1_mask;

    // Faint blue wisp — barely visible, spread thin
    let n2 = fbm(nebula_pos * 1.5 + vec3<f32>(50.0, 10.0, 80.0));
    let nebula2_mask = smoothstep(0.65, 0.9, n2);
    let nebula2_col = vec3<f32>(0.005, 0.012, 0.025) * nebula2_mask;

    // Very faint warm dust — subtle hint of color in patches
    let n3 = fbm(nebula_pos * 0.8 + vec3<f32>(100.0, 200.0, 50.0));
    let nebula3_mask = smoothstep(0.7, 0.95, n3);
    let nebula3_col = vec3<f32>(0.015, 0.003, 0.002) * nebula3_mask;

    // Bright core only where the main nebula is densest
    let core = nebula1_mask * smoothstep(0.75, 0.9, n1);
    let core_col = vec3<f32>(0.03, 0.01, 0.05) * core;

    let nebula = nebula1_col + nebula2_col + nebula3_col + core_col;

    // === Stars ===
    // Multiple layers at different scales for depth
    let s1 = stars(dir, 30.0);   // large bright stars (sparse)
    let s2 = stars(dir, 80.0);   // medium stars
    let s3 = stars(dir, 200.0);  // tiny dense stars (milky way feel)

    // Star colors: mostly white, some warm, some blue
    let star_hue = hash31(floor(dir * 80.0));
    let star_col_base = mix(
        vec3<f32>(1.0, 1.0, 1.0),
        mix(
            vec3<f32>(1.0, 0.8, 0.6), // warm
            vec3<f32>(0.7, 0.8, 1.0), // cool
            step(0.5, star_hue)
        ),
        0.3
    );

    let star_brightness = s1 * 1.0 + s2 * 0.5 + s3 * 0.15;

    // Dim stars inside nebula (they're behind the gas)
    let nebula_density = nebula1_mask + nebula2_mask + nebula3_mask;
    let star_dimming = 1.0 - nebula_density * 0.5;

    let star_col = star_col_base * star_brightness * star_dimming;

    // === Combine ===
    let color = base + nebula + star_col;

    return vec4<f32>(color, 1.0);
}
