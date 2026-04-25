#import bevy_pbr::{
    forward_io::VertexOutput,
}

struct ProofEdgeMaterial {
    time: f32,
    base_color: vec4<f32>,
};

@group(2) @binding(0) var<uniform> material: ProofEdgeMaterial;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = material.time;
    let base = material.base_color.rgb;

    // World position along the beam — use as the phase for traveling pulse
    // The beam is stretched along its local Z axis via scale, so world position
    // naturally varies along its length
    let wp = in.world_position.xyz;
    let phase = wp.x * 0.5 + wp.y * 0.7 + wp.z * 0.5; // position along the edge

    // Visible dark edge line
    let dark = base * 0.4;

    // Bright pulse traveling along the edge
    let pulse = pow(max(sin(phase * 0.8 - t * 4.0), 0.0), 12.0);

    // Second pulse going the other way
    let pulse2 = pow(max(sin(phase * 0.6 + t * 2.5), 0.0), 15.0) * 0.4;

    let total = pulse + pulse2;

    let color = dark + base * total * 5.0;

    return vec4<f32>(color, 1.0);
}
