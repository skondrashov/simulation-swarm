#import bevy_pbr::{
    forward_io::VertexOutput,
}

struct HungerMaterial {
    time: f32,
    base_color: vec4<f32>,
    seed: f32,
};

@group(2) @binding(0) var<uniform> material: HungerMaterial;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = material.time;
    let base = material.base_color.rgb;
    let normal = normalize(in.world_normal);
    let wp = in.world_position.xyz;

    // View direction (approximate — camera is usually above and back)
    let view_dir = normalize(wp);

    // Fresnel: bright rim glow
    let fresnel = pow(1.0 - abs(dot(normal, -view_dir)), 3.0);

    // Soft top/bottom lighting
    let up_dot = dot(normal, vec3<f32>(0.0, 1.0, 0.0)) * 0.5 + 0.5;

    // Subtle surface variation from world position
    let wp_hash = fract(sin(dot(wp * 0.5, vec3(12.9898, 78.233, 45.164))) * 43758.5453);
    let surface_var = 0.9 + wp_hash * 0.2;

    // Subsurface glow pulse
    let pulse = 0.05 * sin(t * 0.4 + wp.x * 2.0 + wp.z * 3.0);

    // Combine: dark base + lighting + fresnel rim
    let lit = base * (0.15 + up_dot * 0.35) * surface_var;
    let rim_color = base * 1.5 + vec3(0.1, 0.05, 0.02);
    let color = lit + rim_color * fresnel * 0.6 + base * pulse;

    return vec4<f32>(color, 1.0);
}
