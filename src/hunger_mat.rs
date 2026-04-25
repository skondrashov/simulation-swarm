use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::pbr::{Material, MaterialPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct HungerMaterial {
    #[uniform(0)]
    pub time: f32,
    #[uniform(0)]
    pub base_color: LinearRgba,
    /// Per-building seed for variety
    #[uniform(0)]
    pub seed: f32,
}

impl Material for HungerMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hunger_swarm.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
}

/// Beam material connecting Hunger buildings — gradients between endpoints, edge pulse.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct HungerBeamMaterial {
    #[uniform(0)]
    pub time: f32,
    #[uniform(0)]
    pub color_a: LinearRgba,
    #[uniform(0)]
    pub color_b: LinearRgba,
}

impl Material for HungerBeamMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hunger_beam.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
}

pub(crate) struct HungerPlugin;

impl Plugin for HungerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<HungerMaterial>::default())
            .add_plugins(MaterialPlugin::<HungerBeamMaterial>::default())
            .add_systems(Update, (update_hunger_time, update_hunger_beam_time));
    }
}

fn update_hunger_time(
    time: Res<Time>,
    mut materials: ResMut<Assets<HungerMaterial>>,
) {
    let t = time.elapsed_secs();
    for (_, mat) in materials.iter_mut() {
        mat.time = t;
    }
}

fn update_hunger_beam_time(
    time: Res<Time>,
    mut materials: ResMut<Assets<HungerBeamMaterial>>,
) {
    let t = time.elapsed_secs();
    for (_, mat) in materials.iter_mut() {
        mat.time = t;
    }
}
