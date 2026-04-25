use bevy::prelude::*;

use super::MenuBackdrop;
use crate::polyhedra;
use crate::proof_edge::ProofEdgeMaterial;
use crate::hunger_mat::HungerMaterial;
use crate::space_bg::SpaceMaterial;

/// Spawn the 3D backdrop behind the menu: space sphere, faction emblems, lighting.
pub(crate) fn spawn_backdrop(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut space_materials: ResMut<Assets<SpaceMaterial>>,
    mut edge_materials: ResMut<Assets<ProofEdgeMaterial>>,
    mut hunger_materials: ResMut<Assets<HungerMaterial>>,
    mut camera_q: Query<&mut Transform, With<Camera3d>>,
) {
    // Reposition camera for dramatic menu angle
    for mut t in camera_q.iter_mut() {
        *t = Transform::from_xyz(0.0, 8.0, 20.0).looking_at(Vec3::new(0.0, 2.0, 0.0), Vec3::Y);
    }

    // Space background sphere
    let sky_mesh = meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(1500.0)));
    let sky_mat = space_materials.add(SpaceMaterial { time: 0.0 });
    commands.spawn((
        Mesh3d(sky_mesh),
        MeshMaterial3d(sky_mat),
        Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(-1.0)),
        bevy::render::view::NoFrustumCulling,
        MenuBackdrop,
    ));

    // Directional light
    commands.spawn((
        DirectionalLight {
            illuminance: 500.0,
            shadows_enabled: false,
            color: Color::linear_rgb(0.5, 0.55, 0.7),
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, 0.3, 0.0)),
        MenuBackdrop,
    ));
    commands.insert_resource(AmbientLight {
        color: Color::linear_rgb(0.1, 0.1, 0.2),
        brightness: 40.0,
    });

    // Proof emblem — octahedron, left side
    let proof_poly = polyhedra::octahedron();
    let proof_mesh = meshes.add(proof_poly.to_mesh(2.0));
    let proof_mat = edge_materials.add(ProofEdgeMaterial {
        time: 0.0,
        base_color: LinearRgba::new(0.0, 0.8, 1.0, 1.0),
    });
    commands.spawn((
        Mesh3d(proof_mesh),
        MeshMaterial3d(proof_mat),
        Transform::from_xyz(-6.0, 3.0, -2.0),
        MenuBackdrop,
    ));

    // Hunger emblem — irregular mesh with emissive standard material (fallback)
    let hunger_poly = polyhedra::irregular();
    let hunger_mesh = meshes.add(hunger_poly.to_mesh(1.8));
    let hunger_mat = hunger_materials.add(HungerMaterial {
        time: 0.0,
        base_color: LinearRgba::new(1.0, 0.4, 0.1, 1.0),
        seed: 42.0,
    });
    commands.spawn((
        Mesh3d(hunger_mesh),
        MeshMaterial3d(hunger_mat),
        Transform::from_xyz(6.0, 3.0, -2.0),
        MenuBackdrop,
    ));

    // Whisper emblem — icosahedron with emissive standard material (BubbleMaterial needs
    // many uniforms and a mesh handle resource; use simple emissive fallback)
    let whisper_poly = polyhedra::icosahedron();
    let whisper_mesh = meshes.add(whisper_poly.to_mesh(1.6));
    let whisper_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.15, 0.08, 0.25, 0.7),
        emissive: LinearRgba::new(0.7, 0.4, 1.0, 1.0) * 3.0,
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.3,
        metallic: 0.5,
        ..default()
    });
    commands.spawn((
        Mesh3d(whisper_mesh),
        MeshMaterial3d(whisper_mat),
        Transform::from_xyz(0.0, 5.5, -4.0),
        MenuBackdrop,
    ));
}

/// Despawn all backdrop entities and reset camera.
pub(crate) fn despawn_backdrop(
    mut commands: Commands,
    backdrop_q: Query<Entity, With<MenuBackdrop>>,
) {
    for e in backdrop_q.iter() {
        commands.entity(e).despawn_recursive();
    }
}

/// Slowly rotate the faction emblems.
pub(crate) fn animate_backdrop(
    time: Res<Time>,
    mut query: Query<&mut Transform, With<MenuBackdrop>>,
) {
    let dt = time.delta_secs();
    for mut transform in query.iter_mut() {
        // Only rotate meshes that are at plausible emblem positions (not the sky sphere or light)
        let pos = transform.translation;
        if pos.y > 1.0 && pos.length() < 50.0 {
            transform.rotate_y(0.15 * dt);
            transform.rotate_x(0.05 * dt);
        }
    }
}
