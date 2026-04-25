#import bevy_pbr::{
    forward_io::VertexOutput,
}

struct HungerBeamMaterial {
    time: f32,
    color_a: vec4<f32>,
    color_b: vec4<f32>,
};

@group(2) @binding(0) var<uniform> material: HungerBeamMaterial;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = material.time;
    let normal = normalize(in.world_normal);
    let wp = in.world_position.xyz;

    // UV.y runs 0→1 along the beam length (from A to B)
    let along = in.uv.y;

    // Gradient color between the two endpoints
    let base = mix(material.color_a.rgb, material.color_b.rgb, along);

    // View direction
    let view_dir = normalize(wp);

    // Fresnel edge glow — stronger on beam edges
    let fresnel = pow(1.0 - abs(dot(normal, -view_dir)), 2.5);

    // Traveling pulse along the beam edges
    let pulse_phase = along * 8.0 - t * 1.2;
    let edge_pulse = pow(max(sin(pulse_phase), 0.0), 4.0) * fresnel * 0.8;

    // Second pulse going the other way
    let pulse2_phase = along * 6.0 + t * 0.8;
    let edge_pulse2 = pow(max(sin(pulse2_phase), 0.0), 6.0) * fresnel * 0.4;

    // Soft lighting
    let up_dot = dot(normal, vec3<f32>(0.0, 1.0, 0.0)) * 0.5 + 0.5;

    // Combine
    let lit = base * (0.15 + up_dot * 0.3);
    let rim = base * 1.5 * fresnel * 0.5;
    let pulses = base * 2.0 * (edge_pulse + edge_pulse2);

    let color = lit + rim + pulses;

    return vec4<f32>(color, 1.0);
}
