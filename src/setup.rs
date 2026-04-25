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
    mut bubble_materials: ResMut<Assets<crate::bubble::BubbleMaterial>>,
    mut space_materials: ResMut<Assets<crate::space_bg::SpaceMaterial>>,
    mut galaxy_materials: ResMut<Assets<crate::galaxy::GalaxyMaterial>>,
    mut edge_materials: ResMut<Assets<crate::proof_edge::ProofEdgeMaterial>>,
    mut hunger_materials: ResMut<Assets<crate::hunger_mat::HungerMaterial>>,
    mut swarm_buf: ResMut<SwarmBuffer>,
    selected: Res<SelectedScenario>,
    mut active_player: ResMut<ActivePlayer>,
    role: Res<crate::net::NetRole>,
    mut game_result: ResMut<GameResult>,
    mut whisper_field: ResMut<WhisperField>,
) {
    // Reset game result from any previous game
    *game_result = GameResult::default();

    // Load scenario config
    let all = scenarios::all_scenarios();
    let scenario = &all[selected.index.min(all.len() - 1)];
    info!("Loading scenario: {} — {}", scenario.name, scenario.description);
    commands.insert_resource(AiEnabled(scenario.ai_enabled));
    // Only set team from scenario in offline mode; multiplayer lobby already assigned teams
    if *role == crate::net::NetRole::Offline {
        active_player.team = scenario.player_faction;
    }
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

    // Space background — large inverted sphere with nebula shader
    let sky_mesh = meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(1500.0)));
    let sky_mat = space_materials.add(crate::space_bg::SpaceMaterial {
        time: 0.0,
    });
    commands.spawn((
        Mesh3d(sky_mesh),
        MeshMaterial3d(sky_mat),
        Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(-1.0)), // invert to render inside
        bevy::render::view::NoFrustumCulling,
    ));

    // Map boundary — faint glowing ring at the circular edge
    let edge_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.1, 0.15, 0.3, 0.3),
        emissive: LinearRgba::new(0.1, 0.2, 0.5, 1.0) * 4.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let ring_mesh = meshes.add(Mesh::from(bevy::math::primitives::Torus::new(MAP_RADIUS - 0.3, MAP_RADIUS + 0.3)));
    commands.spawn((
        Mesh3d(ring_mesh),
        MeshMaterial3d(edge_mat),
        Transform::from_xyz(0.0, 0.0, 0.0),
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
    let hbar_res = HealthBarMeshes {
        bg_mesh: bg_mesh.clone(),
        fill_mesh: fill_mesh.clone(),
        bg_mat: bg_mat.clone(),
        fill_mat: fill_mat.clone(),
    };
    commands.insert_resource(hbar_res.clone());

    // --- Shared positions (from scenario) ---
    let player_base = scenario.player_base_pos;
    let enemy_base = scenario.enemies.first().map(|e| e.base_pos).unwrap_or(Vec3::ZERO);

    // --- Compute Proof grid angle early so home bases can use it ---
    let proof_grid_angle = if scenario.player_faction == 0 {
        let home = Vec2::new(player_base.x, player_base.z);
        let enemies: Vec<Vec2> = scenario.enemies.iter()
            .map(|e| Vec2::new(e.base_pos.x, e.base_pos.z))
            .collect();
        ProofGridTransform::from_bases(home, &enemies).angle
    } else if let Some(pe) = scenario.enemies.iter().find(|e| e.faction == 0) {
        let home = Vec2::new(pe.base_pos.x, pe.base_pos.z);
        let mut enemies: Vec<Vec2> = vec![Vec2::new(player_base.x, player_base.z)];
        for e in &scenario.enemies {
            if e.faction != 0 {
                enemies.push(Vec2::new(e.base_pos.x, e.base_pos.z));
            }
        }
        ProofGridTransform::from_bases(home, &enemies).angle
    } else {
        0.0
    };

    // --- Home Bases ---
    let faction_mesh = |faction: u8, meshes: &mut ResMut<Assets<Mesh>>| -> Handle<Mesh> {
        match faction {
            0 => meshes.add(crate::polyhedra::octahedron().to_mesh(6.0)), // Proof: octahedron (d8)
            1 => meshes.add(Mesh::from(bevy::math::primitives::Cylinder::new(5.5, 0.8))),
            _ => meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(8.0, 1.5, 8.0))),
        }
    };
    let faction_color = |faction: u8| -> (f32, f32, f32) {
        FACTION_COLORS[faction.min(2) as usize]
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
    let pb = if scenario.player_faction == 2 {
        // Whisper: tendril descending from above
        let (base_col, edge_col) = whisper_node_color(NET_BUILD);
        let bubble_mat = bubble_materials.add(crate::bubble::BubbleMaterial {
            time: 0.0, tint_strength: 0.15, ripple_pattern: 5.0, ripple_strength: 0.8, base_color: base_col, edge_color: edge_col,
        });
        let tendril = crate::systems::generate_whisper_tendril(0.5, 7.5, 20.0, 0.0, 20, 28);
        commands.spawn((
            Mesh3d(meshes.add(tendril)),
            MeshMaterial3d(bubble_mat),
            Transform::from_translation(player_base),
            Building, Owner(scenario.player_faction),
            Health { current: 2000, max: 2000 },
            HomeBase {
                unlocked_networks: scenario.player_start_networks,
                resources: scenario.player_start_resources,
                research_progress: 0.0,
            },
            WhisperTendril { base_flare_radius: 7.5, zone_hp_ratio: 1.0, last_base_y: 0.0 },
            bevy::render::view::NoFrustumCulling,
        )).id()
    } else if scenario.player_faction == 1 {
        // Hunger: worm swarm home base
        spawn_hunger_home_base(
            &mut commands, &mut meshes, &mut materials, &mut hunger_materials,
            player_base, scenario.player_faction,
            2000, scenario.player_start_networks, scenario.player_start_resources,
            0.0, &emissive,
        )
    } else {
        let base_transform = if scenario.player_faction == 0 {
            Transform::from_translation(player_base)
                .with_rotation(Quat::from_rotation_y(-proof_grid_angle))
        } else {
            Transform::from_translation(player_base)
        };
        commands.spawn((
            Mesh3d(player_mesh),
            MeshMaterial3d(faction_material(pr, pg, pb_c, 12.0, scenario.player_faction, &mut materials)),
            base_transform,
            Building, Owner(scenario.player_faction),
            Health { current: 2000, max: 2000 },
            HomeBase {
                unlocked_networks: scenario.player_start_networks,
                resources: scenario.player_start_resources,
                research_progress: 0.0,
            },
        )).id()
    };
    spawn_health_bar(&mut commands, pb, &bg_mesh, &fill_mesh, &bg_mat, &fill_mat, 2.5);
    if scenario.player_start_networks & NET_SWARM != 0 {
        commands.entity(pb).insert(SwarmSpawner { target: enemy_base, rate: 3 });
    }

    // Proof home base: edge beams with traveling pulses
    if scenario.player_faction == 0 {
        let (r, g, b) = FACTION_COLORS[0];
        let poly = crate::polyhedra::octahedron();
        let radius = 6.0;
        let beam_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.4, 0.4, 1.0)));
        let mat = edge_materials.add(crate::proof_edge::ProofEdgeMaterial {
            time: 0.0,
            base_color: LinearRgba::new(r, g, b, 1.0),
        });
        for &(va, vb) in &poly.edges {
            let a = poly.verts[va] * radius;
            let b = poly.verts[vb] * radius;
            let mid = (a + b) * 0.5;
            let diff = b - a;
            let len = diff.length();
            let dir = diff / len;
            let child = commands.spawn((
                Mesh3d(beam_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(mid)
                    .looking_to(dir, if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                    .with_scale(Vec3::new(1.0, 1.0, len)),
                ProofEdgeRing,
            )).id();
            commands.entity(pb).add_children(&[child]);
        }
    }

    // Proof: pre-fill starting drone grid around home base using the rotated grid
    if scenario.player_faction == 0 {
        let grid_radius = 10i32;
        let cap = PROOF_SWARM_CAP[1.min(PROOF_SWARM_CAP.len() - 1)];
        let proof_grid = ProofGridTransform::from_bases(
            Vec2::new(player_base.x, player_base.z),
            &scenario.enemies.iter()
                .map(|e| Vec2::new(e.base_pos.x, e.base_pos.z))
                .collect::<Vec<_>>(),
        );
        commands.insert_resource(proof_grid.clone());
        let mut count = 0;
        for gx in -grid_radius..=grid_radius {
            for gz in -grid_radius..=grid_radius {
                if count >= cap { break; }
                let dist_sq = gx * gx + gz * gz;
                if dist_sq > grid_radius * grid_radius { continue; }
                if gx.abs() <= 2 && gz.abs() <= 2 { continue; }

                // Convert grid-local coords to world position
                let world = proof_grid.node_world_pos(gx, gz);
                if world.length() > MAP_RADIUS { continue; }

                swarm_buf.particles.push(SwarmParticle {
                    pos: Vec3::new(world.x, LAYER_DRONES, world.y),
                    vel: Vec3::ZERO,
                    lifetime: f32::MAX,
                    owner: 0,
                    hp: PROOF_SWARM_HP,
                    building_dmg: 1,
                    is_wall: false,
                    mode: DroneMode::Grid,
                    grid_node: Some((gx, gz)), // grid-local coordinates
                });
                count += 1;
            }
            if count >= cap { break; }
        }
    }

    // Enemy home bases (from scenario)
    for enemy in &scenario.enemies {
        let eb_entity = if enemy.faction == 2 {
            // Whisper enemy: bubble shader
            let (base_col, edge_col) = whisper_node_color(NET_BUILD);
            let bmat = bubble_materials.add(crate::bubble::BubbleMaterial {
                time: 0.0, tint_strength: 0.15, ripple_pattern: 5.0, ripple_strength: 0.8, base_color: base_col, edge_color: edge_col,
            });
            let tendril = crate::systems::generate_whisper_tendril(0.5, 7.5, 20.0, 0.0, 20, 28);
            commands.spawn((
                Mesh3d(meshes.add(tendril)),
                MeshMaterial3d(bmat),
                Transform::from_translation(enemy.base_pos),
                Building, Owner(enemy.faction),
                Health { current: enemy.hp, max: enemy.hp },
                HomeBase {
                    unlocked_networks: enemy.start_networks,
                    resources: enemy.start_resources,
                    research_progress: 0.0,
                },
                WhisperTendril { base_flare_radius: 7.5, zone_hp_ratio: 1.0, last_base_y: 0.0 },
                bevy::render::view::NoFrustumCulling,
            )).id()
        } else if enemy.faction == 1 {
            // Hunger enemy: worm swarm home base
            let eseed = enemy.base_pos.x * 3.1 + enemy.base_pos.z * 7.7;
            spawn_hunger_home_base(
                &mut commands, &mut meshes, &mut materials, &mut hunger_materials,
                enemy.base_pos, enemy.faction,
                enemy.hp, enemy.start_networks, enemy.start_resources,
                eseed, &emissive,
            )
        } else {
            let emesh = faction_mesh(enemy.faction, &mut meshes);
            let (er, eg, eb) = faction_color(enemy.faction);
            let enemy_transform = if enemy.faction == 0 {
                Transform::from_translation(enemy.base_pos)
                    .with_rotation(Quat::from_rotation_y(-proof_grid_angle))
            } else {
                Transform::from_translation(enemy.base_pos)
            };
            commands.spawn((
                Mesh3d(emesh),
                MeshMaterial3d(faction_material(er, eg, eb, 12.0, enemy.faction, &mut materials)),
                enemy_transform,
                Building, Owner(enemy.faction),
                Health { current: enemy.hp, max: enemy.hp },
                HomeBase {
                    unlocked_networks: enemy.start_networks,
                    resources: enemy.start_resources,
                    research_progress: 0.0,
                },
            )).id()
        };
        spawn_health_bar(&mut commands, eb_entity, &bg_mesh, &fill_mesh, &bg_mat, &fill_mat, 2.5);
        if enemy.start_networks & NET_SWARM != 0 {
            commands.entity(eb_entity).insert(SwarmSpawner { target: player_base, rate: 3 });
        }

    }

    // Compute Proof grid transform (rotation so enemies are at 45° diagonal)
    if scenario.player_faction == 0 {
        let home = bevy::math::Vec2::new(player_base.x, player_base.z);
        let enemies: Vec<bevy::math::Vec2> = scenario.enemies.iter()
            .map(|e| bevy::math::Vec2::new(e.base_pos.x, e.base_pos.z))
            .collect();
        commands.insert_resource(ProofGridTransform::from_bases(home, &enemies));
    } else {
        // Find the Proof player among the enemies
        let proof_enemy = scenario.enemies.iter().find(|e| e.faction == 0);
        if let Some(pe) = proof_enemy {
            let home = bevy::math::Vec2::new(pe.base_pos.x, pe.base_pos.z);
            let mut enemies: Vec<bevy::math::Vec2> = vec![
                bevy::math::Vec2::new(player_base.x, player_base.z)
            ];
            for e in &scenario.enemies {
                if e.faction != 0 {
                    enemies.push(bevy::math::Vec2::new(e.base_pos.x, e.base_pos.z));
                }
            }
            commands.insert_resource(ProofGridTransform::from_bases(home, &enemies));
        }
    }

    // Set Whisper field grid origin to the Whisper home base
    {
        let whisper_base = if scenario.player_faction == 2 {
            player_base
        } else {
            scenario.enemies.iter()
                .find(|e| e.faction == 2)
                .map(|e| e.base_pos)
                .unwrap_or(Vec3::ZERO)
        };
        whisper_field.origin = Vec2::new(whisper_base.x, whisper_base.z);
    }

    // --- Player pre-placed buildings ---
    for &(pos, network_flags, _level) in &scenario.player_start_nodes {
        crate::systems::spawn_node(
            &mut commands, &mut meshes, &mut materials,
            &mut bubble_materials, &mut edge_materials, &mut hunger_materials, &hbar_res,
            pos, scenario.player_faction, network_flags, enemy_base,
            proof_grid_angle, None,
        );
    }

    // Also spawn pre-placed enemy buildings using spawn_node for proper visuals
    for enemy_cfg in &scenario.enemies {
        for &(pos, network_flags, _level) in &enemy_cfg.nodes {
            let e_enemy_pos = if enemy_cfg.faction == 0 {
                // Proof enemy targets the player
                player_base
            } else {
                // Others target nearest non-self base
                scenario.enemies.iter()
                    .find(|e| e.faction != enemy_cfg.faction)
                    .map(|e| e.base_pos)
                    .unwrap_or(player_base)
            };
            crate::systems::spawn_node(
                &mut commands, &mut meshes, &mut materials,
                &mut bubble_materials, &mut edge_materials, &mut hunger_materials, &hbar_res,
                pos, enemy_cfg.faction, network_flags, e_enemy_pos,
                proof_grid_angle, None,
            );
        }
    }

    // Pre-fill Whisper field to stabilized 200 HP distribution
    {
        let whisper_has_field = if scenario.player_faction == 2 {
            scenario.player_start_networks & NET_SWARM != 0
        } else {
            scenario.enemies.iter().any(|e| e.faction == 2 && e.start_networks & NET_SWARM != 0)
        };
        if whisper_has_field {
            let cap = 200.0_f32;
            let diffuse_rate = WHISPER_FIELD_DIFFUSE_RATE;
            let dt = 1.0 / 60.0;

            // Seed: dump all 200 HP into cell (0,0)
            whisper_field.cells.insert((0, 0), cap);

            // Diffuse outward for many iterations to reach a natural spread
            for _ in 0..2000 {
                let mut deltas: std::collections::HashMap<(i32, i32), f32> = std::collections::HashMap::new();
                for (&(cx, cz), &hp) in whisper_field.cells.iter() {
                    if hp <= 0.1 { continue; }
                    let share = hp * diffuse_rate * dt;
                    for &(ddx, ddz) in &[(1i32,0),(-1,0),(0,1),(0,-1)] {
                        let nb = (cx + ddx, cz + ddz);
                        let (nwx, nwz) = whisper_field.cell_to_world(nb.0, nb.1);
                        if nwx * nwx + nwz * nwz > MAP_RADIUS * MAP_RADIUS { continue; }
                        let nb_hp = whisper_field.cells.get(&nb).copied().unwrap_or(0.0);
                        if nb_hp < hp {
                            let flow = share * 0.25 * ((hp - nb_hp) / hp.max(1.0));
                            *deltas.entry(nb).or_insert(0.0) += flow;
                            *deltas.entry((cx, cz)).or_insert(0.0) -= flow;
                        }
                    }
                }
                for ((cx, cz), delta) in deltas {
                    *whisper_field.cells.entry((cx, cz)).or_insert(0.0) += delta;
                }
                whisper_field.cells.retain(|_, hp| *hp > 0.01);
            }
            whisper_field.total_hp = whisper_field.cells.values().sum();
        }
    }

    // --- Resource Patches as Galaxies ---
    let galaxy_disc = meshes.add(Mesh::from(bevy::math::primitives::Circle::new(1.0)));
    let mut rng = rand::thread_rng();

    // Galaxy color palettes
    let galaxy_palettes: [(LinearRgba, LinearRgba); 5] = [
        (LinearRgba::new(1.0, 0.9, 0.6, 1.0), LinearRgba::new(0.3, 0.5, 1.0, 1.0)), // warm core, blue arms
        (LinearRgba::new(1.0, 0.7, 0.4, 1.0), LinearRgba::new(0.8, 0.3, 0.6, 1.0)), // orange core, magenta arms
        (LinearRgba::new(0.9, 0.9, 1.0, 1.0), LinearRgba::new(0.2, 0.6, 0.9, 1.0)), // white core, blue arms
        (LinearRgba::new(1.0, 0.8, 0.5, 1.0), LinearRgba::new(0.4, 0.8, 0.5, 1.0)), // gold core, green arms
        (LinearRgba::new(0.9, 0.6, 0.6, 1.0), LinearRgba::new(0.6, 0.2, 0.4, 1.0)), // pink core, wine arms
    ];

    for (idx, &(center, remaining, richness, _tile_count)) in scenario.resource_patches.iter().enumerate() {
        // Resource patch entity (game logic)
        commands.spawn((
            Transform::from_translation(center),
            ResourcePatch { remaining, initial: remaining, richness },
        ));

        // Large galaxy visual — each gets unique colors
        let seed = rng.gen_range(0.0_f32..100.0);
        let base_palette = galaxy_palettes[idx % galaxy_palettes.len()];
        // Tint the palette with random variation
        let core_col = LinearRgba::new(
            (base_palette.0.red * (0.7 + rng.gen_range(0.0_f32..0.6))).min(1.0),
            (base_palette.0.green * (0.7 + rng.gen_range(0.0_f32..0.6))).min(1.0),
            (base_palette.0.blue * (0.7 + rng.gen_range(0.0_f32..0.6))).min(1.0),
            1.0,
        );
        let arm_col = LinearRgba::new(
            (base_palette.1.red * (0.5 + rng.gen_range(0.0_f32..1.0))).min(1.0),
            (base_palette.1.green * (0.5 + rng.gen_range(0.0_f32..1.0))).min(1.0),
            (base_palette.1.blue * (0.5 + rng.gen_range(0.0_f32..1.0))).min(1.0),
            1.0,
        );
        let galaxy_size = 16.0 + richness * 0.6;

        let galaxy_type = rng.gen_range(0.0_f32..6.0).floor();
        let gal_mat = galaxy_materials.add(crate::galaxy::GalaxyMaterial {
            time: 0.0,
            core_color: core_col,
            arm_color: arm_col,
            galaxy_seed: seed,
            galaxy_type,
            integration: 0.0,
        });

        // Random tilt for 3D depth
        let tilt_x = rng.gen_range(-30.0_f32..30.0).to_radians();
        let tilt_z = rng.gen_range(-20.0_f32..20.0).to_radians();

        // Bulge profile: many layers, thicker in center
        // Per-galaxy bulge ratio (0.3 = flat disc, 0.8 = nearly spherical core)
        let bulge = 0.15 + rng.gen_range(0.0_f32..0.25);
        let num_layers = 9i32; // more layers = smoother volume
        let half = num_layers / 2;
        for layer in -half..=half {
            let t = layer.abs() as f32 / half as f32; // 0 at center, 1 at edge
            let y_off = layer as f32 * galaxy_size * bulge * 0.04; // spacing scales with size + bulge
            // Outer layers shrink faster for disc shape, slower for bulgy galaxies
            let layer_scale = (1.0 - t * t) * (1.0 - t * (1.0 - bulge)); // quadratic falloff
            if layer_scale <= 0.0 { continue; }
            commands.spawn((
                Mesh3d(galaxy_disc.clone()),
                MeshMaterial3d(gal_mat.clone()),
                Transform::from_translation(center + Vec3::Y * y_off)
                    .with_rotation(
                        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2 + tilt_x)
                        * Quat::from_rotation_z(tilt_z)
                    )
                    .with_scale(Vec3::splat(galaxy_size * layer_scale)),
                GalaxyVisual { patch_center: center, base_scale: galaxy_size * layer_scale },
            ));
        }

        // Point light at the galaxy center for real 3D glow
        commands.spawn((
            PointLight {
                color: Color::linear_rgb(core_col.red, core_col.green, core_col.blue),
                intensity: 10000.0 * richness,
                range: galaxy_size * 3.0,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(center),
        ));
    }

    // Scatter decorative galaxies across the map — varied sizes and types
    // Collect all galaxy centers for minimum distance enforcement
    let mut galaxy_centers: Vec<Vec2> = scenario.resource_patches.iter()
        .map(|&(c, _, _, _)| Vec2::new(c.x, c.z))
        .collect();
    let min_galaxy_dist = 35.0_f32; // minimum distance between any two galaxy centers

    let small_galaxy_count = 7;
    for i in 0..small_galaxy_count {
        // Retry placement to maintain minimum distance
        let (x, z) = {
            let mut best = (0.0_f32, 0.0_f32);
            for _ in 0..20 {
                let angle = rng.gen_range(0.0_f32..std::f32::consts::TAU);
                let dist = rng.gen_range(5.0..MAP_RADIUS * 0.95);
                let cx = angle.cos() * dist;
                let cz = angle.sin() * dist;
                let candidate = Vec2::new(cx, cz);
                let too_close = galaxy_centers.iter().any(|c| c.distance(candidate) < min_galaxy_dist);
                if !too_close {
                    best = (cx, cz);
                    break;
                }
                best = (cx, cz); // fallback to last attempt if all fail
            }
            best
        };
        galaxy_centers.push(Vec2::new(x, z));
        let size = rng.gen_range(6.0_f32..24.0);
        let seed = rng.gen_range(0.0_f32..100.0);
        let galaxy_type = rng.gen_range(0.0_f32..6.0).floor();
        let base_palette = galaxy_palettes[(i as usize + 2) % galaxy_palettes.len()];
        let core_col = LinearRgba::new(
            (base_palette.0.red * (0.6 + rng.gen_range(0.0_f32..0.8))).min(1.0),
            (base_palette.0.green * (0.6 + rng.gen_range(0.0_f32..0.8))).min(1.0),
            (base_palette.0.blue * (0.6 + rng.gen_range(0.0_f32..0.8))).min(1.0),
            1.0,
        );
        let arm_col = LinearRgba::new(
            (base_palette.1.red * (0.3 + rng.gen_range(0.0_f32..1.4))).min(1.0),
            (base_palette.1.green * (0.3 + rng.gen_range(0.0_f32..1.4))).min(1.0),
            (base_palette.1.blue * (0.3 + rng.gen_range(0.0_f32..1.4))).min(1.0),
            1.0,
        );

        let gal_mat = galaxy_materials.add(crate::galaxy::GalaxyMaterial {
            time: 0.0,
            core_color: core_col,
            arm_color: arm_col,
            galaxy_seed: seed,
            galaxy_type,
            integration: 0.0,
        });

        let tilt_x = rng.gen_range(-60.0_f32..60.0).to_radians();
        let tilt_z = rng.gen_range(-40.0_f32..40.0).to_radians();

        let bulge = 0.15 + rng.gen_range(0.0_f32..0.25);
        let small_layers = 7i32;
        let small_half = small_layers / 2;
        for layer in -small_half..=small_half {
            let t = layer.abs() as f32 / small_half as f32;
            let y_off = layer as f32 * size * bulge * 0.04;
            let layer_scale = (1.0 - t * t) * (1.0 - t * (1.0 - bulge));
            if layer_scale <= 0.0 { continue; }
            commands.spawn((
                Mesh3d(galaxy_disc.clone()),
                MeshMaterial3d(gal_mat.clone()),
                Transform::from_translation(Vec3::new(x, y_off, z))
                    .with_rotation(
                        Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2 + tilt_x)
                        * Quat::from_rotation_z(tilt_z)
                    )
                    .with_scale(Vec3::splat(size * layer_scale)),
            ));
        }

        // Faint light for small galaxies
        commands.spawn((
            PointLight {
                color: Color::linear_rgb(core_col.red * 0.5, core_col.green * 0.5, core_col.blue * 0.5),
                intensity: 1000.0,
                range: size * 2.0,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(Vec3::new(x, 0.0, z)),
        ));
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
    // Team 2 (Whisper): fog blobs only (bubble edge is separate pool with custom shader)
    let whisper_fog_mesh = meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(0.5)));
    let whisper_fog_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.3, 0.12, 0.5, 0.15),
        emissive: LinearRgba::new(0.6, 0.25, 1.0, 1.0) * 15.0,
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
            (whisper_fog_mesh.clone(), whisper_fog_mat.clone())
        };

        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, -100.0, 0.0),
            Visibility::Hidden,
            SwarmRenderEntity { index: i },
        ));
    }

    // --- Whisper bubble perimeter (single procedural mesh with custom shader) ---
    // Start with a degenerate mesh; rebuild_bubble_mesh will populate it
    let mut bubble_init_mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        bevy::render::render_asset::RenderAssetUsages::default(),
    );
    bubble_init_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, -200.0, 0.0]; 3]);
    bubble_init_mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 3]);
    bubble_init_mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3]);
    bubble_init_mesh.insert_indices(bevy::render::mesh::Indices::U32(vec![0, 1, 2]));
    let bubble_mesh_handle = meshes.add(bubble_init_mesh);
    let bubble_mat = bubble_materials.add(crate::bubble::BubbleMaterial {
        time: 0.0,
        tint_strength: 0.15,
        ripple_pattern: 5.0,
        ripple_strength: 0.8,
        base_color: LinearRgba::new(0.5, 0.2, 0.8, 1.0),
        edge_color: LinearRgba::new(1.0, 0.6, 1.0, 1.0),
    });
    commands.insert_resource(crate::bubble::BubbleMeshHandle(bubble_mesh_handle.clone()));
    commands.spawn((
        Mesh3d(bubble_mesh_handle),
        MeshMaterial3d(bubble_mat),
        Transform::IDENTITY,
        Visibility::Visible,
        bevy::render::view::NoFrustumCulling,
        BubbleEdgeEntity { index: 0 },
    ));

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
    let debris_mats = [
        materials.add(emissive(0.1, 0.5, 1.0, 12.0)),
        materials.add(emissive(1.0, 0.3, 0.1, 12.0)),
        materials.add(emissive(0.6, 0.3, 1.0, 12.0)),
    ];
    spawn_faction_pool(&mut commands, DEBRIS_POOL_SIZE, &debris_mesh, &debris_mats, |i| DebrisRenderEntity { index: i });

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
    let gather_mats = [
        materials.add(emissive(0.8, 1.0, 0.2, 18.0)),
        materials.add(emissive(1.0, 0.7, 0.1, 18.0)),
        materials.add(emissive(0.7, 0.5, 1.0, 18.0)),
    ];
    spawn_faction_pool(&mut commands, GATHER_POOL_SIZE, &gather_mesh, &gather_mats, |i| GatherRenderEntity { index: i });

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

    // Build menu (center-left, hidden by default)
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 18.0, ..default() },
        TextColor(Color::linear_rgb(0.8, 0.9, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(40.0),
            ..default()
        },
        Visibility::Hidden,
        BuildMenuText,
    ));

    // Field tuner debug panel (bottom-left)
    commands.spawn((
        Text::new(""),
        TextFont { font_size: 16.0, ..default() },
        TextColor(Color::linear_rgb(0.6, 1.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            bottom: Val::Px(60.0),
            ..default()
        },
        Visibility::Hidden,
        FieldTunerText,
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

/// Spawn a Hunger faction home base entity: a worm-swarm sphere cluster parented to a root entity.
/// Returns the root entity id.
#[allow(clippy::too_many_arguments)]
fn spawn_hunger_home_base(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    _materials: &mut ResMut<Assets<StandardMaterial>>,
    hunger_materials: &mut ResMut<Assets<crate::hunger_mat::HungerMaterial>>,
    pos: Vec3,
    owner: u8,
    hp: i32,
    unlocked_networks: u8,
    resources: f32,
    seed: f32,
    _emissive: &impl Fn(f32, f32, f32, f32) -> StandardMaterial,
) -> Entity {
    let (hr, hg, hb) = FACTION_COLORS[1];
    let hmat = hunger_materials.add(crate::hunger_mat::HungerMaterial {
        time: 0.0,
        base_color: LinearRgba::new(hr, hg, hb, 1.0),
        seed,
    });
    let root = commands.spawn((
        Transform::from_translation(pos),
        Visibility::Visible,
        Building, Owner(owner),
        Health { current: hp, max: hp },
        HomeBase {
            unlocked_networks,
            resources,
            research_progress: 0.0,
        },
    )).id();
    // Glowing core sphere
    crate::systems::spawn_hunger_bulge(
        commands, meshes, &hmat, root, seed, 4.5, 14,
    );
    root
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

/// Spawn a pool of entities split into thirds by faction, each with a different material.
fn spawn_faction_pool<C: Component>(
    commands: &mut Commands,
    pool_size: usize,
    mesh: &Handle<Mesh>,
    faction_mats: &[Handle<StandardMaterial>; 3],
    make_component: impl Fn(usize) -> C,
) {
    let third = pool_size / 3;
    for i in 0..pool_size {
        let mat = if i < third {
            faction_mats[0].clone()
        } else if i < third * 2 {
            faction_mats[1].clone()
        } else {
            faction_mats[2].clone()
        };
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, -100.0, 0.0),
            Visibility::Hidden,
            make_component(i),
        ));
    }
}

