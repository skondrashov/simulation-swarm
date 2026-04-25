use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::pbr::{Material, MaterialPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct ProofEdgeMaterial {
    #[uniform(0)]
    pub time: f32,
    #[uniform(0)]
    pub base_color: LinearRgba,
}

impl Material for ProofEdgeMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/proof_edge.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
}

pub(crate) struct ProofEdgePlugin;

impl Plugin for ProofEdgePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<ProofEdgeMaterial>::default())
            .add_systems(Update, update_proof_edge_time);
    }
}

fn update_proof_edge_time(
    time: Res<Time>,
    mut materials: ResMut<Assets<ProofEdgeMaterial>>,
) {
    let t = time.elapsed_secs();
    for (_, mat) in materials.iter_mut() {
        mat.time = t;
    }
}
