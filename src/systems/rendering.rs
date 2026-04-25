use bevy::prelude::*;

use crate::constants::*;
use crate::types::*;

pub(crate) fn debris_simulate_system(mut debris: ResMut<DebrisBuffer>) {
    let dt = 1.0 / SIM_HZ as f32;

    let mut i = 0;
    while i < debris.particles.len() {
        let p = &mut debris.particles[i];
        p.vel.y -= DEBRIS_GRAVITY * dt;
        p.pos += p.vel * dt;
        p.lifetime -= dt;

        if p.pos.y < 0.1 && p.vel.y < 0.0 {
            p.vel.y = -p.vel.y * 0.3;
            p.vel.x *= 0.7;
            p.vel.z *= 0.7;
            p.pos.y = LAYER_DRONES;
        }

        if p.lifetime <= 0.0 {
            debris.particles.swap_remove(i);
        } else {
            i += 1;
        }
    }
}

pub(crate) fn flash_simulate_system(mut flashes: ResMut<FlashBuffer>) {
    let dt = 1.0 / SIM_HZ as f32;

    let mut i = 0;
    while i < flashes.particles.len() {
        flashes.particles[i].lifetime -= dt;
        if flashes.particles[i].lifetime <= 0.0 {
            flashes.particles.swap_remove(i);
        } else {
            i += 1;
        }
    }
}

pub(crate) fn sync_render_pool(
    buf: Res<SwarmBuffer>,
    time: Res<Time>,
    mut render_entities: Query<(&SwarmRenderEntity, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    let half_pool = RENDER_POOL_SIZE / 2;

    let mut p0_data: Vec<(Vec3, Option<(i32, i32)>)> = Vec::new();
    let mut p1_positions: Vec<Vec3> = Vec::new();

    for p in &buf.particles {
        match p.owner {
            0 => p0_data.push((p.pos, p.grid_node)),
            1 => p1_positions.push(p.pos),
            _ => {}
        }
    }

    for (sre, mut transform, mut vis) in render_entities.iter_mut() {
        if sre.index < half_pool {
            let local = sre.index;
            if local < p0_data.len() {
                let (pos, grid_node) = p0_data[local];
                transform.translation = pos;
                if grid_node.is_some() {
                    transform.rotation = Quat::from_rotation_y(t * 0.3 + pos.x + pos.z);
                    transform.scale = Vec3::splat(0.5);
                } else {
                    transform.rotation = Quat::IDENTITY;
                    transform.scale = Vec3::ONE;
                }
                *vis = Visibility::Visible;
            } else {
                *vis = Visibility::Hidden;
                transform.translation.y = -100.0;
            }
        } else {
            let local = sre.index - half_pool;
            if local < p1_positions.len() {
                transform.translation = p1_positions[local];
                transform.rotation = Quat::IDENTITY;
                transform.scale = Vec3::ONE;
                *vis = Visibility::Visible;
            } else {
                *vis = Visibility::Hidden;
                transform.translation.y = -100.0;
            }
        }
    }
}

pub(crate) fn sync_flash_pool(
    buf: Res<FlashBuffer>,
    mut render_entities: Query<(&FlashRenderEntity, &mut Transform, &mut Visibility)>,
) {
    let count = buf.particles.len();

    for (fre, mut transform, mut vis) in render_entities.iter_mut() {
        if fre.index < count {
            transform.translation = buf.particles[fre.index].pos;
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
            transform.translation.y = -100.0;
        }
    }
}

pub(crate) fn sync_debris_pool(
    buf: Res<DebrisBuffer>,
    mut render_entities: Query<(&DebrisRenderEntity, &mut Transform, &mut Visibility)>,
) {
    let third_pool = DEBRIS_POOL_SIZE / 3;
    let mut p0_positions: Vec<Vec3> = Vec::new();
    let mut p1_positions: Vec<Vec3> = Vec::new();
    let mut p2_positions: Vec<Vec3> = Vec::new();

    for p in &buf.particles {
        match p.owner {
            0 => p0_positions.push(p.pos),
            1 => p1_positions.push(p.pos),
            _ => p2_positions.push(p.pos),
        }
    }

    for (dre, mut transform, mut vis) in render_entities.iter_mut() {
        let (pool_start, positions) = if dre.index < third_pool {
            (0, &p0_positions)
        } else if dre.index < third_pool * 2 {
            (third_pool, &p1_positions)
        } else {
            (third_pool * 2, &p2_positions)
        };
        let local = dre.index - pool_start;
        if local < positions.len() {
            transform.translation = positions[local];
            let t = positions[local].x + positions[local].z;
            transform.rotation = Quat::from_euler(EulerRot::XYZ, t * 3.0, t * 2.0, t);
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
            transform.translation.y = -100.0;
        }
    }
}

pub(crate) fn sync_whisper_beams(
    mut commands: Commands,
    net_state: Res<NetworkState>,
    existing: Query<Entity, With<WhisperBeamEntity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bubble_mats: ResMut<Assets<crate::bubble::BubbleMaterial>>,
) {
    for e in existing.iter() {
        commands.entity(e).despawn();
    }

    for &(a, b, owner, flags_a, flags_b) in &net_state.beam_pairs {
        if owner != 2 { continue; }

        let (base_a, edge_a, _, _) = whisper_node_style(flags_a);
        let (base_b, edge_b, _, _) = whisper_node_style(flags_b);
        let base_col = LinearRgba::new(
            (base_a.red + base_b.red) * 0.5,
            (base_a.green + base_b.green) * 0.5,
            (base_a.blue + base_b.blue) * 0.5,
            1.0,
        );
        let edge_col = LinearRgba::new(
            (edge_a.red + edge_b.red) * 0.5,
            (edge_a.green + edge_b.green) * 0.5,
            (edge_a.blue + edge_b.blue) * 0.5,
            1.0,
        );

        let mat = bubble_mats.add(crate::bubble::BubbleMaterial {
            time: 0.0,
            tint_strength: 0.7,
            ripple_pattern: 0.0,
            ripple_strength: 0.0,
            base_color: base_col,
            edge_color: edge_col,
        });

        let diff = b - a;
        let dir = diff.normalize();
        let radius_a = if flags_a == NET_BUILD { 6.0 } else { 3.0 };
        let radius_b = if flags_b == NET_BUILD { 6.0 } else { 3.0 };
        let a_surface = a + dir * radius_a;
        let b_surface = b - dir * radius_b;
        let tube_length = (b_surface - a_surface).length().max(0.1);
        let tube_mid = (a_surface + b_surface) * 0.5;

        let mesh = meshes.add(Mesh::from(bevy::math::primitives::Cylinder::new(0.4, tube_length)));

        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(tube_mid)
                .looking_to(dir, Vec3::Y)
                .with_rotation(
                    Quat::from_rotation_arc(Vec3::Y, dir)
                ),
            WhisperBeamEntity,
        ));
    }
}

fn hunger_node_color(flag: u8) -> (f32, f32, f32) {
    match flag {
        NET_BUILD    => (0.1, 0.6, 1.0),
        NET_RESEARCH => (0.2, 0.3, 1.0),
        NET_SWARM    => (0.0, 0.9, 1.0),
        NET_MINING   => (0.1, 0.85, 0.7),
        NET_MILITARY => (0.9, 0.2, 0.2),
        NET_DEFENSE  => (0.1, 0.6, 1.0),
        NET_FACTORY  => (0.0, 0.7, 0.9),
        _ => (0.5, 0.5, 0.5),
    }
}

pub(crate) fn sync_hunger_beams(
    mut commands: Commands,
    net_state: Res<NetworkState>,
    existing: Query<Entity, With<HungerBeamEntity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut beam_mats: ResMut<Assets<crate::hunger_mat::HungerBeamMaterial>>,
) {
    for e in existing.iter() {
        commands.entity(e).despawn();
    }

    for &(a, b_pos, owner, flags_a, flags_b) in &net_state.beam_pairs {
        if owner != 1 { continue; }

        let (ra, ga, ba) = hunger_node_color(flags_a);
        let (rb, gb, bb) = hunger_node_color(flags_b);

        let mat = beam_mats.add(crate::hunger_mat::HungerBeamMaterial {
            time: 0.0,
            color_a: LinearRgba::new(ra, ga, ba, 1.0),
            color_b: LinearRgba::new(rb, gb, bb, 1.0),
        });

        let diff = b_pos - a;
        let dir = diff.normalize();
        let radius_a = if flags_a == NET_BUILD { 4.5 } else { 1.8 };
        let radius_b = if flags_b == NET_BUILD { 4.5 } else { 1.8 };
        let a_surface = a + dir * (radius_a * 0.7);
        let b_surface = b_pos - dir * (radius_b * 0.7);
        let tube_length = (b_surface - a_surface).length().max(0.1);
        let tube_mid = (a_surface + b_surface) * 0.5;

        let mesh = meshes.add(Mesh::from(bevy::math::primitives::Cylinder::new(0.8, tube_length)));

        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(tube_mid)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir)),
            HungerBeamEntity,
        ));
    }
}

pub(crate) fn sync_network_beam_pool(
    net_state: Res<NetworkState>,
    mut beams: Query<(&NetworkBeamRenderEntity, &mut Transform, &mut Visibility)>,
    proof_grid: Res<ProofGridTransform>,
) {
    let mut segments: Vec<(Vec3, Vec3)> = Vec::new();
    for &(a, b, owner, _flags_a, _flags_b) in &net_state.beam_pairs {
        if owner == 2 || owner == 1 {
            continue;
        }
        if owner == 0 {
            for seg in proof_grid.grid_l_path(a, b) {
                segments.push(seg);
            }
        } else {
            segments.push((a, b));
        }
    }

    for (beam_re, mut transform, mut vis) in beams.iter_mut() {
        if beam_re.index < segments.len() {
            let (a, b) = segments[beam_re.index];
            let mid = (a + b) * 0.5;
            let diff = b - a;
            let length = diff.length().max(0.1);
            let dir = diff.normalize();
            *transform = Transform::from_translation(mid)
                .looking_to(dir, Vec3::Y)
                .with_scale(Vec3::new(1.0, 1.0, length));
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
            transform.translation.y = -100.0;
        }
    }
}

pub(crate) fn sync_gather_pool(
    buf: Res<GatherBuffer>,
    mut render_entities: Query<(&GatherRenderEntity, &mut Transform, &mut Visibility)>,
) {
    let third_pool = GATHER_POOL_SIZE / 3;
    let mut p0_positions: Vec<Vec3> = Vec::new();
    let mut p1_positions: Vec<Vec3> = Vec::new();
    let mut p2_positions: Vec<Vec3> = Vec::new();

    for p in &buf.particles {
        match p.owner {
            0 => p0_positions.push(p.pos),
            1 => p1_positions.push(p.pos),
            _ => p2_positions.push(p.pos),
        }
    }

    for (gre, mut transform, mut vis) in render_entities.iter_mut() {
        let (pool_start, positions) = if gre.index < third_pool {
            (0, &p0_positions)
        } else if gre.index < third_pool * 2 {
            (third_pool, &p1_positions)
        } else {
            (third_pool * 2, &p2_positions)
        };
        let local = gre.index - pool_start;
        if local < positions.len() {
            transform.translation = positions[local];
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
            transform.translation.y = -100.0;
        }
    }
}
