use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::pbr::{Material, MaterialPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct GalaxyMaterial {
    #[uniform(0)]
    pub time: f32,
    #[uniform(0)]
    pub core_color: LinearRgba,
    #[uniform(0)]
    pub arm_color: LinearRgba,
    #[uniform(0)]
    pub galaxy_seed: f32,
    #[uniform(0)]
    pub galaxy_type: f32,
    #[uniform(0)]
    pub integration: f32, // 0.0 = natural, 1.0 = fully integrated by the Whisper
}

impl Material for GalaxyMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/galaxy.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(
        _pipeline: &bevy::pbr::MaterialPipeline<Self>,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::render::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        // Double-sided: render both front and back faces
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) struct GalaxyPlugin;

impl Plugin for GalaxyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<GalaxyMaterial>::default())
            .add_systems(Update, (update_galaxy_time, update_galaxy_integration));
    }
}

fn update_galaxy_time(
    time: Res<Time>,
    mut materials: ResMut<Assets<GalaxyMaterial>>,
) {
    let t = time.elapsed_secs();
    for (_, mat) in materials.iter_mut() {
        mat.time = t;
    }
}

/// Detect Whisper integration (Mining-slot) nodes near galaxies and
/// progressively increase the integration visual on those galaxies.
fn update_galaxy_integration(
    time: Res<Time>,
    mut materials: ResMut<Assets<GalaxyMaterial>>,
    galaxies: Query<(&crate::types::GalaxyVisual, &MeshMaterial3d<GalaxyMaterial>)>,
    buildings: Query<(&Transform, &crate::types::Owner, &crate::types::NetworkNode, &crate::types::Health), With<crate::types::Building>>,
) {
    use crate::constants::NET_MINING; // Integration uses the Mining flag slot

    let dt = time.delta_secs();

    // Find all Whisper integration nodes (owner=2, flag=NET_MINING)
    let integration_positions: Vec<Vec3> = buildings.iter()
        .filter(|(_, o, nn, h)| o.0 == 2 && nn.network_flags & NET_MINING != 0 && h.current > 0)
        .map(|(tf, _, _, _)| tf.translation)
        .collect();

    for (gv, mat_handle) in galaxies.iter() {
        let Some(mat) = materials.get_mut(&mat_handle.0) else { continue };

        // Check if any integration node is near this galaxy
        let near = integration_positions.iter().any(|pos| {
            (pos.xz() - gv.patch_center.xz()).length_squared() < 15.0 * 15.0
        });

        if near {
            // Ramp up very slowly (~5 minutes to fully integrate)
            mat.integration = (mat.integration + dt / 300.0).min(1.0);
        } else {
            // Fade out over ~2 minutes if node is destroyed
            mat.integration = (mat.integration - dt / 120.0).max(0.0);
        }
    }
}
