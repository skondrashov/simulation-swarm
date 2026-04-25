#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
}

struct BubbleMaterial {
    time: f32,
    tint_strength: f32,
    ripple_pattern: f32, // 0=none, 1=breathe, 2=pond, 3=chaos, 4=pulse, 5=spiral, 6=heartbeat
    ripple_strength: f32,
    base_color: vec4<f32>,
    edge_color: vec4<f32>,
};

@group(2) @binding(0) var<uniform> material: BubbleMaterial;

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn stars(pos: vec2<f32>, t: f32, scale: f32) -> f32 {
    let grid = pos * scale;
    let cell = floor(grid);
    let local = fract(grid) - 0.5;

    let star_offset = vec2<f32>(
        hash21(cell) - 0.5,
        hash21(cell + vec2<f32>(17.0, 31.0)) - 0.5
    ) * 0.7;

    let dist = length(local - star_offset);

    let twinkle_phase = hash21(cell + vec2<f32>(7.0, 13.0)) * 6.28;
    let twinkle_speed = 1.5 + hash21(cell + vec2<f32>(23.0, 41.0)) * 3.0;
    let twinkle = 0.3 + 0.7 * pow(max(sin(t * twinkle_speed + twinkle_phase), 0.0), 3.0);

    let star_size = 0.04 + hash21(cell + vec2<f32>(53.0, 67.0)) * 0.06;
    let brightness = smoothstep(star_size, star_size * 0.3, dist) * twinkle;

    let magnitude = hash21(cell + vec2<f32>(89.0, 97.0));
    return brightness * step(0.6, magnitude);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = material.time;
    let tint = material.tint_strength;
    let base = material.base_color.rgb;
    let edge = material.edge_color.rgb;

    // UV.x ~= 2.0 = interior fog ground plane (not tendril which is 3.0)
    if in.uv.x > 1.5 && in.uv.x < 2.5 {
        let opacity_scale = in.uv.y;

        let ground_pos = vec2<f32>(in.world_position.x, in.world_position.z);
        let star1 = stars(ground_pos, t, 2.0);
        let star2 = stars(ground_pos, t, 5.0);
        let star_brightness = max(star1, star2 * 0.5);

        let fog_color = base * 0.4;
        let star_color = mix(
            vec3<f32>(0.85, 0.75, 1.0),
            edge.rgb,
            tint
        ) * star_brightness * 2.0;
        let color = fog_color + star_color;

        let alpha = (0.04 + star_brightness * 0.3) * opacity_scale;

        return vec4<f32>(color * 3.0, alpha);
    }

    // === Wall membrane / building rendering ===

    // Tendril: solid in the middle, fade only the very ends.
    // Membrane: fade at top only, solid at bottom for continuous bubble.
    let is_tendril = in.uv.x > 2.5;
    let top_fade = select(1.0 - in.uv.y, smoothstep(1.0, 0.85, in.uv.y), is_tendril);
    let bottom_fade = select(1.0, smoothstep(0.0, 0.3, in.uv.y), is_tendril);
    let height_fade = top_fade * bottom_fade;

    if height_fade < 0.01 {
        discard;
    }

    // Base normal and view
    let view_dir = normalize(in.world_position.xyz - view.world_position.xyz);
    let base_normal = normalize(in.world_normal);

    // Per-node-type ripple — perturbs the normal to distort fresnel (apparent shape)
    var ripple = 0.0;        // scalar ripple value
    var normal_offset = vec3<f32>(0.0); // normal perturbation
    let pat = i32(material.ripple_pattern + 0.5);
    let str = material.ripple_strength;

    if pat == 1 && str > 0.0 {
        // BREATHE: slow swell, normal shifts outward/inward uniformly
        let wp = in.world_position.xyz;
        let breath = sin(t * 1.2) * 0.7 + sin(t * 0.5 + 1.0) * 0.3;
        let height_wave = sin(wp.y * 1.5 + t * 0.8) * 0.4;
        ripple = (breath + height_wave) * str;
        normal_offset = base_normal * ripple * 0.3;

    } else if pat == 2 && str > 0.0 {
        // POND: concentric rings expanding outward from the object's own center
        // Use the surface normal to derive local radial distance:
        // On a sphere, normal.xz length = sin(angle from pole) = radial on surface
        let n = base_normal;
        let radial = length(n.xz); // 0 at top, 1 at equator — local to each object

        // Rings expanding outward from center (top of dome)
        let ring1 = sin(radial * 8.0 - t * 4.0);
        let ring2 = sin(radial * 12.0 - t * 3.5 + 1.5) * 0.7;
        let ring3 = sin(radial * 6.0 - t * 5.5 + 3.0) * 0.5;

        ripple = (ring1 + ring2 + ring3) * str;

        // Normal perturbation: push outward radially on the surface
        let radial_dir = vec3<f32>(n.x, 0.0, n.z) / max(radial, 0.01);
        let dring = cos(radial * 8.0 - t * 4.0) * 8.0
                  + cos(radial * 12.0 - t * 3.5 + 1.5) * 12.0 * 0.7
                  + cos(radial * 6.0 - t * 5.5 + 3.0) * 6.0 * 0.5;
        normal_offset = radial_dir * dring * str * 0.06;

    } else if pat == 3 && str > 0.0 {
        // CHAOS: competing wave fronts — heavy normal distortion in random directions
        let wp = in.world_position.xyz;
        let r1 = sin(wp.x * 5.0 + wp.y * 3.0 - t * 12.0);
        let r2 = sin(wp.z * 6.0 - wp.y * 4.0 + t * 10.0);
        let r3 = sin((wp.x + wp.z) * 4.0 + wp.y * 2.0 - t * 15.0);
        let r4 = sin((wp.x - wp.z) * 7.0 - t * 18.0) * 0.7;
        let r5 = sin(length(wp.xz) * 8.0 + wp.y * 5.0 + t * 8.0) * 0.5;
        let r6 = sin(wp.y * 9.0 - wp.x * 3.0 + t * 13.0) * 0.4;
        ripple = (r1 + r2 + r3 + r4 + r5 + r6) * str * 0.2;
        // Each wave pushes the normal in its own direction
        normal_offset = vec3<f32>(
            cos(wp.x * 5.0 + wp.y * 3.0 - t * 12.0) + cos((wp.x - wp.z) * 7.0 - t * 18.0),
            cos(wp.y * 9.0 - wp.x * 3.0 + t * 13.0),
            cos(wp.z * 6.0 - wp.y * 4.0 + t * 10.0) + cos((wp.x + wp.z) * 4.0 + wp.y * 2.0 - t * 15.0)
        ) * str * 0.15;

    } else if pat == 4 && str > 0.0 {
        // PULSE: expanding rings — normal ripples radially
        let wp = in.world_position.xyz;
        let dist = length(wp);
        let dir = normalize(wp);
        ripple = sin(dist * 4.0 - t * 6.0) * str;
        normal_offset = dir * cos(dist * 4.0 - t * 6.0) * str * 0.3;

    } else if pat == 5 && str > 0.0 {
        // SPIRAL: slow twisting wave — normal swirls around the surface
        let wp = in.world_position.xyz;
        let angle = atan2(wp.z, wp.x);
        let dist = length(wp.xz);
        let spiral = sin(angle * 3.0 + dist * 2.0 - t * 0.8);
        ripple = (spiral + sin(wp.y * 3.0 - t * 0.4) * 0.5) * str;
        let tangent = vec3<f32>(-wp.z, 0.0, wp.x) / max(dist, 0.1);
        normal_offset = tangent * cos(angle * 3.0 + dist * 2.0 - t * 0.8) * str * 0.3;

    } else if pat == 6 && str > 0.0 {
        // HEARTBEAT: sudden throb pushes normal outward
        let wp = in.world_position.xyz;
        let beat_phase = fract(t * 0.8);
        let beat = pow(max(sin(beat_phase * 3.14159), 0.0), 8.0);
        let double_beat = beat + pow(max(sin((beat_phase - 0.15) * 3.14159), 0.0), 12.0) * 0.6;
        let dist = length(wp);
        ripple = sin(dist * 3.0 - double_beat * 5.0) * double_beat * str;
        normal_offset = base_normal * double_beat * str * 0.5;
    }

    // Field strength: UV.x encodes local HP ratio (0=weak, 1=strong) for membrane.
    // Tendril (UV.x=3.0) is always full strength.
    let field_strength = select(clamp(in.uv.x, 0.0, 1.0), 1.0, is_tendril);

    // Apply normal perturbation — changes fresnel refraction pattern
    let perturbed_normal = normalize(base_normal + normal_offset);
    let ndotv = abs(dot(perturbed_normal, -view_dir));
    let fresnel = pow(1.0 - ndotv, 2.5);

    // Iridescent color shift — scaled down by field strength (weak = less colorful)
    let iri_amount = 0.3 + field_strength * 0.7; // 30% iridescence at min, 100% at full
    let phase = ndotv * 6.28 + in.world_position.x * 0.5 + in.world_position.z * 0.3 + t * 0.5;
    let iri_r = 0.5 + 0.5 * sin(phase);
    let iri_g = 0.5 + 0.5 * sin(phase + 2.09);
    let iri_b = 0.5 + 0.5 * sin(phase + 4.19);
    let iridescence = vec3<f32>(iri_r, iri_g, iri_b) * iri_amount;

    let edge_effect = mix(iridescence, edge.rgb / max(max(edge.r, edge.g), edge.b), tint);

    // Stars
    let star_pos = vec2<f32>(in.world_position.x, in.world_position.y + in.world_position.z);
    let star1 = stars(star_pos, t, 3.0);
    let star2 = stars(star_pos, t, 7.0);
    let star_brightness = max(star1, star2 * 0.6);

    // Combine
    let membrane = mix(base.rgb * 0.5, edge.rgb * edge_effect * 2.5, fresnel);
    let star_color = mix(
        vec3<f32>(0.9, 0.8, 1.0),
        edge.rgb,
        tint
    ) * star_brightness * 3.0;
    let color = membrane + star_color;

    // Alpha: weaker field = more transparent
    let strength_alpha = 0.4 + field_strength * 0.6; // 40% opacity at weakest, 100% at full
    let base_alpha = 0.08 + fresnel * 0.5;
    let star_alpha = star_brightness * 0.6;
    let alpha = (base_alpha + star_alpha) * height_fade * strength_alpha;

    return vec4<f32>(color * 4.0, alpha);
}
