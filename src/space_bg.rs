use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::pbr::{Material, MaterialPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct SpaceMaterial {
    #[uniform(0)]
    pub time: f32,
}

impl Material for SpaceMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/space_bg.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
}

pub(crate) struct SpaceBgPlugin;


impl Plugin for SpaceBgPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SpaceMaterial>::default())
            .add_systems(Update, update_space_time);
    }
}

fn update_space_time(
    time: Res<Time>,
    mut materials: ResMut<Assets<SpaceMaterial>>,
) {
    let t = time.elapsed_secs();
    for (_, mat) in materials.iter_mut() {
        mat.time = t;
    }
}
