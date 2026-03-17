use bevy::prelude::*;
use bevy::core_pipeline::bloom::Bloom;
use rand::Rng;

use crate::constants::*;
use crate::scenarios;
use crate::types::*;

pub(crate) fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Camera { hdr: true, ..default() },
        Transform::from_xyz(0.0, 55.0, 45.0).looking_at(Vec3::ZERO, Vec3::Y),
        Bloom {
            intensity: 0.15,
            low_frequency_boost: 0.6,
            low_frequency_boost_curvature: 0.4,
            high_pass_frequency: 0.8,
            ..default()
        },
    ));
}

pub(crate) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    selected: Res<SelectedScenario>,
    mut active_player: ResMut<ActivePlayer>,
) {
    // Load scenario config
    let all = scenarios::all_scenarios();
    let scenario = &all[selected.index.min(all.len() - 1)];
    info!("Loading scenario: {} — {}", scenario.name, scenario.description);
    active_player.team = scenario.player_faction;
    let emissive = |r: f32, g: f32, b: f32, i: f32| -> StandardMaterial {
        StandardMaterial {
            base_color: Color::linear_rgb(r * 0.3, g * 0.3, b * 0.3),
            emissive: LinearRgba::new(r, g, b, 1.0) * i,
            perceptual_roughness: 0.6,
            metallic: 0.3,
            ..default()
        }
    };

    // Light
    commands.spawn((
        DirectionalLight {
            illuminance: 600.0,
            shadows_enabled: false,
            color: Color::linear_rgb(0.5, 0.55, 0.7),
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, 0.3, 0.0)),
    ));
    commands.insert_resource(AmbientLight {
        color: Color::linear_rgb(0.1, 0.1, 0.2),
        brightness: 40.0,
    });

    // Ground
    let half = MAP_SIZE * 0.5;
    let ground_mesh = meshes.add(Mesh::from(bevy::math::primitives::Plane3d::new(
        Vec3::Y,
        Vec2::new(half, half),
    )));
    let ground_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(0.02, 0.02, 0.06),
        perceptual_roughness: 0.95,
        ..default()
    });
    commands.spawn((
        Mesh3d(ground_mesh),
        MeshMaterial3d(ground_mat),
        Transform::from_xyz(0.0, -0.01, 0.0),
        GroundPlane,
    ));

    // --- Health bar meshes/materials ---
    let bar_width = 2.0_f32;
    let bar_height = 0.15_f32;
    let bg_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(
        bar_width, bar_height, 0.05,
    )));
    let fill_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(
        bar_width, bar_height, 0.05,
    )));
    let bg_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(0.15, 0.0, 0.0),
        emissive: LinearRgba::new(0.3, 0.0, 0.0, 1.0) * 2.0,
        unlit: true,
        ..default()
    });
    let fill_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(0.0, 0.8, 0.0),
        emissive: LinearRgba::new(0.0, 1.0, 0.0, 1.0) * 5.0,
        unlit: true,
        ..default()
    });
    commands.insert_resource(HealthBarMeshes {
        bg_mesh: bg_mesh.clone(),
        fill_mesh: fill_mesh.clone(),
        bg_mat: bg_mat.clone(),
        fill_mat: fill_mat.clone(),
    });

    // --- Shared positions (from scenario) ---
    let player_base = scenario.player_base_pos;
    let enemy_base = scenario.enemies.first().map(|e| e.base_pos).unwrap_or(Vec3::ZERO);

    // --- Home Bases ---
    // Faction mesh: 0=Proof (cube), 1=Hunger (cylinder), 2=Whisper (cube for now)
    let faction_mesh = |faction: u8, meshes: &mut ResMut<Assets<Mesh>>| -> Handle<Mesh> {
        match faction {
            1 => meshes.add(Mesh::from(bevy::math::primitives::Cylinder::new(5.5, 0.8))),
            _ => meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(8.0, 1.5, 8.0))),
        }
    };
    let faction_color = |faction: u8| -> (f32, f32, f32) {
        match faction {
            0 => (0.0, 0.8, 1.0),   // Proof: cyan
            1 => (1.0, 0.2, 0.1),   // Hunger: orange-red
            _ => (0.7, 0.4, 1.0),   // Whisper: purple
        }
    };

    // Faction material: Whisper gets translucent, others opaque
    let faction_material = |r: f32, g: f32, b: f32, intensity: f32, faction: u8,
        materials: &mut ResMut<Assets<StandardMaterial>>| -> Handle<StandardMaterial>
    {
        if faction == 2 {
            // Whisper: highly translucent ghost
            materials.add(StandardMaterial {
                base_color: Color::linear_rgba(r * 0.1, g * 0.1, b * 0.1, 0.15),
                emissive: LinearRgba::new(r, g, b, 1.0) * intensity * 2.0,
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.3,
                metallic: 0.1,
                ..default()
            })
        } else {
            materials.add(emissive(r, g, b, intensity))
        }
    };

    // Player home base
    let player_mesh = faction_mesh(scenario.player_faction, &mut meshes);
    let (pr, pg, pb_c) = faction_color(scenario.player_faction);
    let pb = commands.spawn((
        Mesh3d(player_mesh),
        MeshMaterial3d(faction_material(pr, pg, pb_c, 12.0, scenario.player_faction, &mut materials)),
        Transform::from_translation(player_base + Vec3::Y * 0.75),
        Building, Owner(scenario.player_faction),
        Health { current: 2000, max: 2000 },
        HomeBase {
            unlocked_networks: scenario.player_start_networks,
            resources: scenario.player_start_resources,
            research_progress: 0.0,
        },
    )).id();
    spawn_health_bar(&mut commands, pb, &bg_mesh, &fill_mesh, &bg_mat, &fill_mat, 2.5);
    if scenario.player_start_networks & NET_SWARM != 0 {
        commands.entity(pb).insert(SwarmSpawner { target: enemy_base, rate: 3 });
    }

    // Enemy home bases + colossi (from scenario)
    let colossus_mesh_for_faction = |faction: u8, meshes: &mut ResMut<Assets<Mesh>>| -> Handle<Mesh> {
        match faction {
            0 => meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(3.0, 1.0, 3.0))),
            1 => meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(2.5))),
            _ => meshes.add(Mesh::from(bevy::math::primitives::Cylinder::new(3.0, 0.5))),
        }
    };

    for enemy in &scenario.enemies {
        let emesh = faction_mesh(enemy.faction, &mut meshes);
        let (er, eg, eb) = faction_color(enemy.faction);
        let eb_entity = commands.spawn((
            Mesh3d(emesh),
            MeshMaterial3d(faction_material(er, eg, eb, 12.0, enemy.faction, &mut materials)),
            Transform::from_translation(enemy.base_pos + Vec3::Y * 0.75),
            Building, Owner(enemy.faction),
            Health { current: enemy.hp, max: enemy.hp },
            HomeBase {
                unlocked_networks: enemy.start_networks,
                resources: enemy.start_resources,
                research_progress: 0.0,
            },
        )).id();
        spawn_health_bar(&mut commands, eb_entity, &bg_mesh, &fill_mesh, &bg_mat, &fill_mat, 2.5);
        if enemy.start_networks & NET_SWARM != 0 {
            commands.entity(eb_entity).insert(SwarmSpawner { target: player_base, rate: 3 });
        }

        for &(pos, network_flags, level) in &enemy.colossi {
            let col_mesh = colossus_mesh_for_faction(enemy.faction, &mut meshes);
            let (cr, cg, cb) = faction_color(enemy.faction);
            let col_transform = if enemy.faction == 1 {
                Transform::from_translation(pos + Vec3::Y * 0.5).with_scale(Vec3::new(1.0, 0.4, 1.0))
            } else {
                Transform::from_translation(pos + Vec3::Y * 0.5)
            };
            let c = commands.spawn((
                Mesh3d(col_mesh),
                MeshMaterial3d(faction_material(cr, cg, cb, 10.0, enemy.faction, &mut materials)),
                col_transform,
                Building, Owner(enemy.faction),
                Colossus { network_flags, level },
                Health { current: 800, max: 800 },
            )).id();
            spawn_health_bar(&mut commands, c, &bg_mesh, &fill_mesh, &bg_mat, &fill_mat, 1.5);
        }
    }

    // --- Resource Patches (from scenario) ---
    let patch_tile_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(1.0, 0.05, 1.0)));
    let patch_tile_mat = materials.add(emissive(0.0, 0.8, 0.6, 8.0));
    let mut rng = rand::thread_rng();

    for &(center, remaining, richness, tile_count) in &scenario.resource_patches {
        commands.spawn((
            Transform::from_translation(center),
            ResourcePatch { remaining, richness },
        ));
        for _ in 0..tile_count {
            let offset = Vec3::new(
                rng.gen_range(-4.0..4.0),
                0.025,
                rng.gen_range(-4.0..4.0),
            );
            commands.spawn((
                Mesh3d(patch_tile_mesh.clone()),
                MeshMaterial3d(patch_tile_mat.clone()),
                Transform::from_translation(center + offset),
                ResourceTile,
            ));
        }
    }

    // --- Units disabled for swarm-only testing ---
    // (spawner, sweeper, striker, line sweeper units commented out)

    // Beam material for attack visuals (resource still needed by systems)
    let beam_mesh_handle = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.06, 0.06, 1.0)));
    let proof_beam_mat = materials.add(emissive(0.0, 0.8, 1.0, 25.0));
    let hunger_beam_mat = materials.add(emissive(1.0, 0.3, 0.1, 25.0));
    let whisper_beam_mat = materials.add(emissive(0.7, 0.4, 1.0, 25.0));
    commands.insert_resource(BeamAssets {
        mesh: beam_mesh_handle,
        player_mat: proof_beam_mat,
        enemy_mat: hunger_beam_mat,
        whisper_mat: whisper_beam_mat,
    });

    commands.insert_resource(FactoryAssets {
        spawner_mesh: meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(0.6))),
        sweeper_mesh: meshes.add(Mesh::from(bevy::math::primitives::Torus::new(0.3, 0.6))),
        striker_mesh: meshes.add(Mesh::from(bevy::math::primitives::Cone { radius: 0.4, height: 1.2 })),
        linesweeper_mesh: meshes.add(Mesh::from(bevy::math::primitives::Capsule3d::new(0.3, 1.0))),
        player_mat: materials.add(emissive(0.0, 0.7, 0.9, 12.0)),
        enemy_mat: materials.add(emissive(0.9, 0.2, 0.1, 12.0)),
        whisper_mat: materials.add(emissive(0.7, 0.3, 0.9, 12.0)),
    });

    // --- Player starting units (from scenario) ---
    let unit_meshes = [
        meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(0.6))),      // 0: Spawner
        meshes.add(Mesh::from(bevy::math::primitives::Torus::new(0.3, 0.6))),  // 1: Sweeper
        meshes.add(Mesh::from(bevy::math::primitives::Cone { radius: 0.4, height: 1.2 })), // 2: Striker
        meshes.add(Mesh::from(bevy::math::primitives::Capsule3d::new(0.3, 1.0))), // 3: LineSweeper
    ];
    let unit_mat = faction_material(pr, pg, pb_c, 12.0, scenario.player_faction, &mut materials);
    for &(pos, kind) in &scenario.player_start_units {
        let mesh = unit_meshes[kind as usize % 4].clone();
        let e = match kind {
            0 => {
                // Spawner
                let e = commands.spawn((
                    Mesh3d(mesh), MeshMaterial3d(unit_mat.clone()),
                    Transform::from_translation(pos),
                    MobileUnit { speed: 5.0, move_target: None },
                    Owner(scenario.player_faction), Health { current: 80, max: 80 },
                    SwarmSpawner { target: enemy_base, rate: SPAWNS_PER_TICK },
                )).id();
                e
            }
            1 => {
                // Sweeper
                let e = commands.spawn((
                    Mesh3d(mesh), MeshMaterial3d(unit_mat.clone()),
                    Transform::from_translation(pos),
                    MobileUnit { speed: 6.0, move_target: None },
                    Owner(scenario.player_faction), Health { current: 150, max: 150 },
                    SwarmClearer { cooldown_timer: 0, windup_timer: 0, firing: false },
                )).id();
                e
            }
            2 => {
                // Striker
                let e = commands.spawn((
                    Mesh3d(mesh), MeshMaterial3d(unit_mat.clone()),
                    Transform::from_translation(pos),
                    MobileUnit { speed: 7.0, move_target: None },
                    Owner(scenario.player_faction), Health { current: 120, max: 120 },
                    UnitAttacker {
                        range: STRIKER_RANGE, damage: STRIKER_DAMAGE, cooldown: STRIKER_COOLDOWN,
                        timer: 0, target: None,
                    },
                )).id();
                e
            }
            _ => {
                // LineSweeper
                let e = commands.spawn((
                    Mesh3d(mesh), MeshMaterial3d(unit_mat.clone()),
                    Transform::from_translation(pos),
                    MobileUnit { speed: 4.0, move_target: None },
                    Owner(scenario.player_faction), Health { current: 200, max: 200 },
                    LineSweeper,
                    Shield { active: true, cooldown: 0 },
                )).id();
                e
            }
        };
        spawn_health_bar(&mut commands, e, &bg_mesh, &fill_mesh, &bg_mat, &fill_mat, 1.5);
    }

    // --- Pre-allocate render pool: 3 factions with distinct meshes ---
    // Team 0 (Proof): sharp cubes, cyan
    let proof_particle_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.15, 0.15, 0.15)));
    let proof_particle_mat = materials.add(emissive(0.0, 0.8, 1.0, 15.0));
    // Team 1 (Hunger): spheres, orange-green
    let hunger_particle_mesh = meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(0.1)));
    let hunger_particle_mat = materials.add(emissive(0.8, 0.5, 0.1, 15.0));
    // Team 2 (Whisper): faint body with intense glow — ghostly wisps
    let whisper_particle_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.1, 0.1, 0.1)));
    let whisper_particle_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.3, 0.15, 0.5, 0.2),
        emissive: LinearRgba::new(0.7, 0.4, 1.0, 1.0) * 40.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    let third_swarm = RENDER_POOL_SIZE / 3;
    for i in 0..RENDER_POOL_SIZE {
        let (mesh, mat) = if i < third_swarm {
            (proof_particle_mesh.clone(), proof_particle_mat.clone())
        } else if i < third_swarm * 2 {
            (hunger_particle_mesh.clone(), hunger_particle_mat.clone())
        } else {
            (whisper_particle_mesh.clone(), whisper_particle_mat.clone())
        };

        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, -100.0, 0.0),
            Visibility::Hidden,
            SwarmRenderEntity { index: i },
        ));
    }

    // --- Flash render pool (bright white/yellow burst) ---
    let flash_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(
        0.3, 0.3, 0.3,
    )));
    let flash_mat = materials.add(emissive(1.0, 1.0, 0.8, 30.0));

    for i in 0..FLASH_POOL_SIZE {
        commands.spawn((
            Mesh3d(flash_mesh.clone()),
            MeshMaterial3d(flash_mat.clone()),
            Transform::from_xyz(0.0, -100.0, 0.0),
            Visibility::Hidden,
            FlashRenderEntity { index: i },
        ));
    }

    // --- Debris render pool (shattering polygons) ---
    let debris_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(
        0.25, 0.25, 0.08,
    )));
    let proof_debris_mat = materials.add(emissive(0.1, 0.5, 1.0, 12.0));
    let hunger_debris_mat = materials.add(emissive(1.0, 0.3, 0.1, 12.0));
    let whisper_debris_mat = materials.add(emissive(0.6, 0.3, 1.0, 12.0));

    let third_debris = DEBRIS_POOL_SIZE / 3;
    for i in 0..DEBRIS_POOL_SIZE {
        let mat = if i < third_debris {
            proof_debris_mat.clone()
        } else if i < third_debris * 2 {
            hunger_debris_mat.clone()
        } else {
            whisper_debris_mat.clone()
        };
        commands.spawn((
            Mesh3d(debris_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, -100.0, 0.0),
            Visibility::Hidden,
            DebrisRenderEntity { index: i },
        ));
    }

    // --- Network beam render pool ---
    let net_beam_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.15, 0.15, 1.0)));
    let net_beam_mat = materials.add(emissive(0.5, 0.8, 1.0, 15.0));
    for i in 0..NETWORK_BEAM_POOL_SIZE {
        commands.spawn((
            Mesh3d(net_beam_mesh.clone()),
            MeshMaterial3d(net_beam_mat.clone()),
            Transform::from_xyz(0.0, -100.0, 0.0),
            Visibility::Hidden,
            NetworkBeamRenderEntity { index: i },
        ));
    }

    // --- Gathering swarm render pool ---
    let gather_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.06, 0.06, 0.06)));
    let proof_gather_mat = materials.add(emissive(0.8, 1.0, 0.2, 18.0));
    let hunger_gather_mat = materials.add(emissive(1.0, 0.7, 0.1, 18.0));
    let whisper_gather_mat = materials.add(emissive(0.7, 0.5, 1.0, 18.0));
    let third_gather = GATHER_POOL_SIZE / 3;
    for i in 0..GATHER_POOL_SIZE {
        let mat = if i < third_gather {
            proof_gather_mat.clone()
        } else if i < third_gather * 2 {
            hunger_gather_mat.clone()
        } else {
            whisper_gather_mat.clone()
        };
        commands.spawn((
            Mesh3d(gather_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, -100.0, 0.0),
            Visibility::Hidden,
            GatherRenderEntity { index: i },
        ));
    }

    // HUD
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 20.0, ..default() },
        TextColor(Color::linear_rgb(0.0, 1.0, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(10.0),
            ..default()
        },
        HudText,
    ));

    // Selection info panel (bottom-right)
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 16.0, ..default() },
        TextColor(Color::linear_rgb(0.9, 0.9, 0.9)),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(10.0),
            bottom: Val::Px(40.0),
            ..default()
        },
        SelectionInfoText,
    ));

    commands.spawn((
        Text::new("F1/F2: Switch Player | WASD: Pan | Scroll: Zoom | RClick: Move | F: Wall"),
        TextFont { font_size: 14.0, ..default() },
        TextColor(Color::linear_rgb(0.5, 0.5, 0.6)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            bottom: Val::Px(10.0),
            ..default()
        },
    ));
}

pub(crate) fn spawn_health_bar(
    commands: &mut Commands,
    parent: Entity,
    bg_mesh: &Handle<Mesh>,
    fill_mesh: &Handle<Mesh>,
    bg_mat: &Handle<StandardMaterial>,
    fill_mat: &Handle<StandardMaterial>,
    y_offset: f32,
) {
    let bg = commands.spawn((
        Mesh3d(bg_mesh.clone()),
        MeshMaterial3d(bg_mat.clone()),
        Transform::from_xyz(0.0, y_offset, 0.0),
        HealthBarBg,
    )).id();

    let fill = commands.spawn((
        Mesh3d(fill_mesh.clone()),
        MeshMaterial3d(fill_mat.clone()),
        Transform::from_xyz(0.0, y_offset, 0.02),
        HealthBarFill,
    )).id();

    commands.entity(parent).add_children(&[bg, fill]);
}
