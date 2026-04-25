use bevy::prelude::*;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::window::PrimaryWindow;
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;

use crate::constants::*;
use crate::net::{GameRng, GameCommand, InputBuffer, NetRole};
use crate::types::*;
use crate::factions::{FactionBehavior, FactionBehaviors, SteerContext};
use crate::scenarios::all_scenarios;
use crate::setup::spawn_health_bar;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Utility functions
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn net_flag_name(flag: u8, faction: u8) -> &'static str {
    net_name(flag, faction)
}

pub(crate) fn ray_ground_intersect(
    camera_transform: &Transform,
    camera: &Camera,
    screen_pos: Vec2,
    window: &Window,
) -> Option<Vec3> {
    let ndc_x = (2.0 * screen_pos.x / window.width()) - 1.0;
    let ndc_y = 1.0 - (2.0 * screen_pos.y / window.height());

    let view = camera_transform.compute_matrix();
    let proj = camera.clip_from_view();
    let inv_vp = (proj * view.inverse()).inverse();

    let near = inv_vp.project_point3(Vec3::new(ndc_x, ndc_y, -1.0));
    let far = inv_vp.project_point3(Vec3::new(ndc_x, ndc_y, 1.0));

    let dir = (far - near).normalize();
    if dir.y.abs() < 1e-6 {
        return None;
    }
    let t = -near.y / dir.y;
    if t < 0.0 {
        return None;
    }
    Some(near + dir * t)
}

fn angle_diff(from: f32, to: f32) -> f32 {
    let mut d = to - from;
    while d > PI { d -= 2.0 * PI; }
    while d < -PI { d += 2.0 * PI; }
    d
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Health bar system
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn health_bar_system(
    cam_q: Query<&Transform, With<Camera3d>>,
    parents: Query<(&Health, &GlobalTransform, Has<Selected>)>,
    mut bars_bg: Query<(&Parent, &mut Transform, &mut Visibility), (With<HealthBarBg>, Without<HealthBarFill>, Without<Camera3d>)>,
    mut bars_fill: Query<(&Parent, &mut Transform, &mut Visibility), (With<HealthBarFill>, Without<HealthBarBg>, Without<Camera3d>)>,
) {
    let Ok(cam_transform) = cam_q.get_single() else { return };
    let cam_fwd = cam_transform.forward();
    let bar_rotation = Quat::from_rotation_arc(Vec3::NEG_Z, (-*cam_fwd).normalize());

    for (parent, mut transform, mut vis) in bars_bg.iter_mut() {
        if let Ok((_health, parent_global, selected)) = parents.get(parent.get()) {
            if !selected {
                *vis = Visibility::Hidden;
                continue;
            }
            *vis = Visibility::Visible;
            // Undo parent rotation so bar always faces camera
            let parent_rot = parent_global.to_scale_rotation_translation().1;
            transform.rotation = parent_rot.inverse() * bar_rotation;
        }
    }

    for (parent, mut transform, mut vis) in bars_fill.iter_mut() {
        if let Ok((health, parent_global, selected)) = parents.get(parent.get()) {
            if !selected {
                *vis = Visibility::Hidden;
                continue;
            }
            *vis = Visibility::Visible;
            let frac = (health.current as f32 / health.max as f32).clamp(0.0, 1.0);
            let parent_rot = parent_global.to_scale_rotation_translation().1;
            transform.rotation = parent_rot.inverse() * bar_rotation;
            transform.scale.x = frac;
            transform.translation.x = (frac - 1.0) * 1.0;
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Swarm simulation (FixedUpdate)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn swarm_wall_system(
    mut buf: ResMut<SwarmBuffer>,
    mut walls: ResMut<SwarmWalls>,
    proof_grid: Res<ProofGridTransform>,
    faction_behaviors: Res<FactionBehaviors>,
) {
    let dt = 1.0 / SIM_HZ as f32;
    let auto_reassign = walls.auto_reassign;
    let proof_territory = faction_behaviors.proof_territory();

    // Remove wall slots outside grid territory (for Proof owner)
    walls.slots.retain(|s| {
        if s.owner != 0 { return true; }
        let node = proof_grid.snap_to_node(Vec2::new(s.pos.x, s.pos.z));
        proof_territory.contains(&node)
    });

    // For each unfilled slot: assign nearest available drone (Free or Grid mode, not already Wall)
    for slot_idx in 0..walls.slots.len() {
        let slot = &walls.slots[slot_idx];
        if slot.filled { continue; }
        if slot.assigned_drone.is_some() { continue; } // already has a drone en route

        let mut best_idx: Option<usize> = None;
        let mut best_dist = f32::MAX;

        for (i, p) in buf.particles.iter().enumerate() {
            if p.owner != slot.owner { continue; }
            if p.is_wall { continue; }
            if p.mode == DroneMode::Wall { continue; } // already assigned to another wall
            // Prioritize Free drones, then Grid drones
            let d = (p.pos - slot.pos).length_squared();
            // Prefer free drones (add penalty for grid drones so free ones are picked first)
            let penalty = if p.mode == DroneMode::Grid { 100.0 } else { 0.0 };
            if d + penalty < best_dist {
                best_dist = d + penalty;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            walls.slots[slot_idx].assigned_drone = Some(idx);
            buf.particles[idx].mode = DroneMode::Wall;
            buf.particles[idx].grid_node = None; // leave the grid
        }
    }

    // Steer assigned drones toward their wall slots
    for slot in walls.slots.iter_mut() {
        if slot.filled { continue; }
        let Some(drone_idx) = slot.assigned_drone else { continue };

        // Check if assigned drone still exists and is alive
        if drone_idx >= buf.particles.len() || buf.particles[drone_idx].hp <= 0
            || buf.particles[drone_idx].mode != DroneMode::Wall
        {
            // Drone died or was reassigned
            slot.assigned_drone = None;
            if auto_reassign {
                slot.timeout = 0.0; // will get reassigned next tick
            } else {
                slot.timeout += dt;
            }
            continue;
        }

        let p = &mut buf.particles[drone_idx];
        let to_slot = slot.pos - p.pos;
        let dist = to_slot.xz().length();

        if dist < WALL_ARRIVE_DIST {
            // Arrived — become a wall particle
            p.pos = slot.pos;
            p.vel = Vec3::ZERO;
            p.hp = WALL_PARTICLE_HP;
            p.is_wall = true;
            p.lifetime = f32::MAX;
            slot.filled = true;
        } else {
            // Steer toward slot
            p.vel = to_slot.normalize_or_zero() * SWARM_SPEED;
        }
    }

    // Age unfilled unassigned slots
    for slot in walls.slots.iter_mut() {
        if !slot.filled && slot.assigned_drone.is_none() {
            slot.age += dt;
        }
    }

    // Check for wall particles that died
    for slot in walls.slots.iter_mut() {
        if !slot.filled { continue; }
        let has_wall_particle = buf.particles.iter().any(|p| {
            p.is_wall && p.owner == slot.owner
                && (p.pos - slot.pos).length_squared() < 1.0
        });
        if !has_wall_particle {
            slot.filled = false;
            slot.assigned_drone = None;
        }
    }

    // Remove expired slots (5s timeout for unassigned, or 2s timeout for dead-drone slots)
    walls.slots.retain(|s| {
        if s.filled { return true; }
        if s.timeout > 2.0 { return false; } // drone died, timed out
        s.age < 5.0 // general expiry
    });
}

/// Look up swarm cap from table, extrapolating linearly beyond the table end.
fn swarm_cap_for(node_count: usize, table: &[usize]) -> usize {
    if node_count < table.len() {
        table[node_count]
    } else {
        // Extrapolate: last entry + per-node increment for each extra node
        let last = table[table.len() - 1];
        let per_node = if table.len() >= 2 { last - table[table.len() - 2] } else { 1000 };
        last + per_node * (node_count - (table.len() - 1))
    }
}

fn swarm_rate_for(node_count: usize, table: &[usize]) -> usize {
    if node_count < table.len() {
        table[node_count]
    } else {
        let last = table[table.len() - 1];
        let per_node = if table.len() >= 2 { last - table[table.len() - 2] } else { 1 };
        last + per_node * (node_count - (table.len() - 1))
    }
}

pub(crate) fn swarm_spawn_system(
    mut buf: ResMut<SwarmBuffer>,
    net_state: Res<NetworkState>,
    hunger_feedback: Res<HungerFeedback>,
    mut game_rng: ResMut<GameRng>,
    spawners: Query<(Entity, &Transform, &SwarmSpawner, &Owner, &Health)>,
    bases: Query<(&Transform, &Owner), With<HomeBase>>,
) {
    // Collect base positions per team for multi-target spawning
    let base_positions: Vec<(u8, Vec3)> = bases.iter()
        .map(|(t, o)| (o.0, t.translation))
        .collect();
    // Count spawners per team to determine caps (only alive ones)
    let mut team_spawner_count = [0usize; 3];
    for (_, _, _, owner, health) in spawners.iter() {
        if health.current <= 0 { continue; }
        let o = owner.0 as usize;
        if o < 3 { team_spawner_count[o] += 1; }
    }

    // Count existing particles per team.
    // Proof grid drones don't count — the grid is a permanent investment that
    // frees up cap space, so there's always a trickle of free drones flowing.
    let mut team_particle_count = [0usize; 3];
    for p in &buf.particles {
        let o = p.owner as usize;
        if o < 3 {
            if o == 0 && p.mode == DroneMode::Grid { continue; }
            team_particle_count[o] += 1;
        }
    }

    let faction_hp = [PROOF_SWARM_HP, HUNGER_SWARM_HP, 0];
    let proof_cap = swarm_cap_for(team_spawner_count[0], &PROOF_SWARM_CAP);
    let hunger_cap = swarm_cap_for(team_spawner_count[1], &HUNGER_SWARM_CAP);
    let team_cap = [
        proof_cap,
        hunger_cap,
        0, // Whisper: no particles, uses HP field instead
    ];
    let team_spawn_rate = [
        swarm_rate_for(team_spawner_count[0], &PROOF_SPAWN_RATE),
        swarm_rate_for(team_spawner_count[1], &HUNGER_SPAWN_RATE),
        0,
    ];

    for (entity, transform, spawner, owner, health) in spawners.iter() {
        let o = owner.0 as usize;
        if o >= 3 { continue; }
        if o == 2 { continue; } // Whisper uses HP field
        if team_spawn_rate[o] == 0 { continue; }
        if health.current <= 0 { continue; }

        let base_hp = faction_hp[o];
        let effective = net_state.combo_map.get(&entity).copied().unwrap_or(0);
        let mut combo_hp = base_hp;
        if effective & NET_SWARM != 0 && effective & NET_DEFENSE != 0 {
            combo_hp += 2;
        }
        if effective & NET_RESEARCH != 0 && effective & NET_SWARM != 0 {
            combo_hp += 1;
        }

        let origin = transform.translation;

        // Use table rate (divided among spawners) instead of per-spawner rate
        let per_spawner_rate = (team_spawn_rate[o] / team_spawner_count[o].max(1)).max(1);
        let base_rate = match owner.0 {
            1 => {
                let multiplier = (1 + hunger_feedback.kills_this_tick[1] / HUNGER_KILL_RATE_BONUS).min(HUNGER_KILL_RATE_MAX) as usize;
                per_spawner_rate * multiplier
            }
            _ => per_spawner_rate,
        };
        // BUILD + SWARM → 50% faster spawn rate (near home base)
        let effective_rate = if effective & NET_BUILD != 0 && effective & NET_SWARM != 0 {
            base_rate * 3 / 2
        } else {
            base_rate
        };

        for _ in 0..effective_rate {
            if team_particle_count[o] >= team_cap[o] { break; }
            if buf.particles.len() >= RENDER_POOL_SIZE { break; }

            // Proof: pick random enemy base weighted by proximity
            // Others: use spawner's fixed target
            let target = if owner.0 == 0 {
                let enemies: Vec<Vec3> = base_positions.iter()
                    .filter(|(o, _)| *o != owner.0)
                    .map(|(_, p)| *p)
                    .collect();
                if enemies.len() > 1 {
                    // Weighted random: closer bases get more particles but
                    // even far bases get a meaningful share (sqrt dampens extremes)
                    let weights: Vec<f32> = enemies.iter()
                        .map(|p| 1.0 / ((*p - origin).length().max(1.0)).sqrt())
                        .collect();
                    let total: f32 = weights.iter().sum();
                    let mut roll = game_rng.range(0.0, total);
                    let mut picked = enemies[0];
                    for (j, &w) in weights.iter().enumerate() {
                        roll -= w;
                        if roll <= 0.0 { picked = enemies[j]; break; }
                    }
                    picked
                } else {
                    spawner.target
                }
            } else {
                spawner.target
            };
            let to_target = (target - origin).normalize_or_zero();
            let noise = Vec3::new(
                game_rng.range(-SWARM_NOISE, SWARM_NOISE),
                0.0,
                game_rng.range(-SWARM_NOISE, SWARM_NOISE),
            );
            let vel = (to_target * SWARM_SPEED + noise).clamp_length_max(SWARM_SPEED * 1.5);

            let offset = Vec3::new(
                game_rng.range(-1.5, 1.5),
                game_rng.range(0.2, 0.6),
                game_rng.range(-1.5, 1.5),
            );

            let lifetime = if owner.0 == 0 { f32::MAX } else { SWARM_LIFETIME + game_rng.range(-3.0, 3.0) };
            // MILITARY + SWARM → 2x building damage
            let building_dmg = if effective & NET_MILITARY != 0 && effective & NET_SWARM != 0 { 2 } else { 1 };
            buf.particles.push(SwarmParticle {
                pos: origin + offset,
                vel,
                lifetime,
                owner: owner.0,
                hp: combo_hp,
                building_dmg,
                is_wall: false,
                grid_node: None,
                mode: DroneMode::Free,
            });
            team_particle_count[o] += 1;
        }
    }
}

pub(crate) fn swarm_simulate_system(
    mut buf: ResMut<SwarmBuffer>,
    mut flashes: ResMut<FlashBuffer>,
    mut targets: Query<(Entity, &Owner, &GlobalTransform, &mut Health, Option<&Shield>)>,
    mut grid: ResMut<SpatialGrid>,
    walls: Res<SwarmWalls>,
    hunger_feedback: Res<HungerFeedback>,
    proof_buildings: Query<(&Transform, &Owner, Has<HomeBase>), With<Building>>,
    mut faction_behaviors: ResMut<FactionBehaviors>,
    whisper_field: Res<WhisperField>,
    proof_grid: Res<ProofGridTransform>,
) {
    let dt = 1.0 / SIM_HZ as f32;
    let _half = MAP_SIZE * 0.5;
    let hit_sq = SWARM_HIT_RANGE * SWARM_HIT_RANGE;

    // Snapshot swarm positions/owners so we can search for enemy particles
    // while mutably iterating the buffer
    let swarm_snapshot: Vec<(Vec3, u8)> = buf.particles.iter()
        .map(|p| (p.pos, p.owner))
        .collect();

    // Build spatial grid for swarm-vs-swarm aggro
    grid.cells.clear();
    for (idx, (pos, _)) in swarm_snapshot.iter().enumerate() {
        let cx = (pos.x / COLLISION_CELL).floor() as i32;
        let cz = (pos.z / COLLISION_CELL).floor() as i32;
        grid.cells.entry((cx, cz)).or_default().push(idx);
    }

    // Snapshot target data: (entity, owner, pos, shielded)
    let target_snapshot: Vec<(Entity, u8, Vec3, bool)> = targets
        .iter()
        .filter(|(_, _, _, h, _)| h.current > 0)
        .map(|(e, o, gt, _, shield)| {
            let shielded = shield.map(|s| s.active).unwrap_or(false);
            (e, o.0, gt.translation(), shielded)
        })
        .collect();

    // Prepare faction behaviors — pass each faction its own buildings
    let building_data: [Vec<(Vec3, bool)>; 3] = [
        proof_buildings.iter().filter(|(_, o, _)| o.0 == 0).map(|(tf, _, is_home)| (tf.translation, is_home)).collect(),
        proof_buildings.iter().filter(|(_, o, _)| o.0 == 1).map(|(tf, _, is_home)| (tf.translation, is_home)).collect(),
        proof_buildings.iter().filter(|(_, o, _)| o.0 == 2).map(|(tf, _, is_home)| (tf.translation, is_home)).collect(),
    ];

    // Copy grid transform into ProofBehavior
    if let crate::factions::FactionSteerer::Proof(ref mut pb) = faction_behaviors.factions[0] {
        pb.grid_origin = proof_grid.origin;
        pb.grid_cos = proof_grid.cos_a;
        pb.grid_sin = proof_grid.sin_a;
    }

    for (idx, steerer) in faction_behaviors.factions.iter_mut().enumerate() {
        steerer.prepare_tick(&buf.particles, &building_data[idx], &walls.slots);
    }

    // Snapshot Proof territory for territory effects (denial + healing)
    let proof_territory = faction_behaviors.proof_territory().clone();

    // Collect enemy base positions per team for multi-target grid expansion
    let mut enemy_bases_by_team: [Vec<Vec3>; 3] = [vec![], vec![], vec![]];
    for (tf, o, is_home) in proof_buildings.iter() {
        if !is_home { continue; }
        for team in 0..3u8 {
            if o.0 != team {
                enemy_bases_by_team[team as usize].push(tf.translation);
            }
        }
    }

    // Accumulate damage per entity (only for unshielded hits)
    let mut damage_map: HashMap<Entity, i32> = HashMap::new();

    // === Batched per-cell precomputation ===
    // Use a coarse grid (8 units) for batching — much fewer cells than the 1.2-unit collision grid.
    // All particles in the same coarse cell share the same nearest-target computation.
    let batch_cell = 8.0_f32;
    struct CellCache {
        nearest_target_pos: [Option<Vec3>; 3],   // per owner
        nearest_target_dist_sq: [f32; 3],
        nearest_target_entity: [Option<(Entity, bool)>; 3], // (entity, shielded)
        has_enemy_swarm: [bool; 3],              // per owner: is there enemy swarm nearby?
        enemy_swarm_pos: [Option<Vec3>; 3],
    }
    let mut cell_cache: HashMap<(i32, i32), CellCache> = HashMap::new();

    // Collect unique coarse cells from particle positions
    let mut coarse_cells: HashSet<(i32, i32)> = HashSet::new();
    for &(pos, _) in &swarm_snapshot {
        let cx = (pos.x / batch_cell).floor() as i32;
        let cz = (pos.z / batch_cell).floor() as i32;
        coarse_cells.insert((cx, cz));
    }

    for &(cx, cz) in &coarse_cells {
        let cell_center = Vec3::new(
            (cx as f32 + 0.5) * batch_cell,
            0.0,
            (cz as f32 + 0.5) * batch_cell,
        );

        let mut cache = CellCache {
            nearest_target_pos: [None; 3],
            nearest_target_dist_sq: [f32::MAX; 3],
            nearest_target_entity: [None; 3],
            has_enemy_swarm: [false; 3],
            enemy_swarm_pos: [None; 3],
        };

        // Find nearest target per owner
        for &(entity, t_owner, tpos, shielded) in &target_snapshot {
            let d_sq = (tpos - cell_center).xz().length_squared();
            for owner in 0..3u8 {
                if t_owner == owner { continue; }
                if d_sq < cache.nearest_target_dist_sq[owner as usize] {
                    cache.nearest_target_dist_sq[owner as usize] = d_sq;
                    cache.nearest_target_pos[owner as usize] = Some(tpos);
                    if d_sq < hit_sq * 4.0 { // slightly larger radius for cell-level check
                        cache.nearest_target_entity[owner as usize] = Some((entity, shielded));
                    }
                }
            }
        }

        // Check for enemy swarm in the fine collision grid cells that overlap this coarse cell
        let fine_per_coarse = (batch_cell / COLLISION_CELL).ceil() as i32;
        let fine_base_x = (cx as f32 * batch_cell / COLLISION_CELL).floor() as i32;
        let fine_base_z = (cz as f32 * batch_cell / COLLISION_CELL).floor() as i32;
        for owner in 0..3u8 {
            'swarm: for fdx in -1..=fine_per_coarse {
                for fdz in -1..=fine_per_coarse {
                    if let Some(indices) = grid.cells.get(&(fine_base_x + fdx, fine_base_z + fdz)) {
                        for &idx in indices {
                            let (spos, sowner) = swarm_snapshot[idx];
                            if sowner != owner {
                                cache.has_enemy_swarm[owner as usize] = true;
                                cache.enemy_swarm_pos[owner as usize] = Some(spos);
                                break 'swarm;
                            }
                        }
                    }
                }
            }
        }

        cell_cache.insert((cx, cz), cache);
    }

    let mut i = 0;
    while i < buf.particles.len() {
        let pos = buf.particles[i].pos;
        let vel = buf.particles[i].vel;
        let owner = buf.particles[i].owner;
        let is_wall = buf.particles[i].is_wall;

        if is_wall {
            if buf.particles[i].hp <= 0 {
                buf.particles.swap_remove(i);
                continue;
            }
            i += 1;
            continue;
        }

        // Coarse cell for batched target lookup
        let bcx = (pos.x / batch_cell).floor() as i32;
        let bcz = (pos.z / batch_cell).floor() as i32;
        // Fine cell for collision grid
        let pcx = (pos.x / COLLISION_CELL).floor() as i32;
        let pcz = (pos.z / COLLISION_CELL).floor() as i32;
        let o = owner as usize;

        // Use precomputed cell cache for nearest target
        let (mut nearest_dist_sq, mut nearest_pos, mut hit_entity) = if let Some(cache) = cell_cache.get(&(bcx, bcz)) {
            (
                cache.nearest_target_dist_sq[o.min(2)],
                cache.nearest_target_pos[o.min(2)],
                // Refine hit check with actual particle position
                None::<(Entity, bool)>,
            )
        } else {
            (f32::MAX, None, None)
        };

        // Precise hit check only if cell-level says something is close
        if nearest_dist_sq < hit_sq * 4.0 {
            for &(entity, t_owner, tpos, shielded) in &target_snapshot {
                if t_owner == owner { continue; }
                let d_sq = (tpos - pos).xz().length_squared();
                if d_sq < nearest_dist_sq {
                    nearest_dist_sq = d_sq;
                    nearest_pos = Some(tpos);
                }
                if d_sq < hit_sq {
                    hit_entity = Some((entity, shielded));
                }
            }
        }

        // Non-Whisper particles target Whisper field boundary
        if owner != 2 {
            let fcx = whisper_field.world_to_cell(pos.x, pos.z).0;
            let fcz = whisper_field.world_to_cell(pos.x, pos.z).1;
            for ddx in -2..=2_i32 {
                for ddz in -2..=2_i32 {
                    let fk = (fcx + ddx, fcz + ddz);
                    let fhp = whisper_field.cells.get(&fk).copied().unwrap_or(0.0);
                    if fhp < 1.0 { continue; }
                    let is_boundary = [(-1,0),(1,0),(0,-1),(0,1)].iter()
                        .any(|&(dx, dz)| {
                            whisper_field.cells.get(&(fk.0 + dx, fk.1 + dz))
                                .copied().unwrap_or(0.0) < 1.0
                        });
                    if !is_boundary { continue; }
                    let (fwx, fwz) = whisper_field.cell_to_world(fk.0, fk.1);
                    let field_pos = Vec3::new(fwx, 0.0, fwz);
                    let d_sq = (field_pos - pos).xz().length_squared();
                    if d_sq < nearest_dist_sq {
                        nearest_dist_sq = d_sq;
                        nearest_pos = Some(field_pos);
                    }
                }
            }
        }

        // Use precomputed enemy swarm from cell cache
        let nearest_swarm_pos = cell_cache.get(&(bcx, bcz))
            .and_then(|c| c.enemy_swarm_pos[o.min(2)]);

        // --- Faction-specific steering via FactionBehaviors ---
        let o_idx = owner as usize;
        let ctx = SteerContext {
            pos,
            vel,
            owner,
            grid_node: buf.particles[i].grid_node,
            nearest_enemy_target: nearest_pos,
            nearest_enemy_dist_sq: nearest_dist_sq,
            nearest_enemy_swarm: nearest_swarm_pos,
            fight_hotspots: &hunger_feedback.fight_hotspots,
            all_enemy_bases: if o_idx < 3 { &enemy_bases_by_team[o_idx] } else { &[] },
        };

        let result = if o_idx < 3 {
            faction_behaviors.factions[o_idx].steer_particle(&ctx, i)
        } else {
            // Fallback: keep current velocity
            SteerResult {
                new_vel: vel,
                grid_node_update: None,
                lifetime_penalty: 0.0,
            }
        };

        // Apply grid_node_update + sync drone mode
        if let Some(node_opt) = result.grid_node_update {
            buf.particles[i].grid_node = node_opt;
            buf.particles[i].mode = if node_opt.is_some() { DroneMode::Grid } else { DroneMode::Free };
        }

        // Apply lifetime penalty
        if result.lifetime_penalty > 0.0 {
            buf.particles[i].lifetime -= dt * result.lifetime_penalty;
        }

        // Snap position if Proof particle arrived at grid node
        if owner == 0 {
            if let Some((gx, gz)) = buf.particles[i].grid_node {
                let world = proof_grid.node_world_pos(gx, gz);
                let target_pos = Vec3::new(world.x, pos.y, world.y);
                let dist = (target_pos - pos).xz().length();
                if dist < 0.1 {
                    buf.particles[i].pos.x = world.x;
                    buf.particles[i].pos.z = world.y;
                }
            }
        }

        // Gentle same-team repulsion for moving Proof particles
        let mut repel = Vec3::ZERO;
        let do_repulsion = if o_idx < 3 { faction_behaviors.factions[o_idx].apply_repulsion() } else { false };
        if do_repulsion && result.new_vel.length_squared() > 0.1 {
            if let Some(indices) = grid.cells.get(&(pcx, pcz)) {
                for &idx in indices {
                    if idx == i { continue; }
                    let (spos, sowner) = swarm_snapshot[idx];
                    if sowner != owner { continue; }
                    let diff = Vec3::new(pos.x - spos.x, 0.0, pos.z - spos.z);
                    let d_sq = diff.x * diff.x + diff.z * diff.z;
                    if d_sq > 0.01 && d_sq < 1.0 {
                        repel += diff / d_sq;
                    }
                }
            }
        }

        // Write back — zero Y to keep particles grounded
        let p = &mut buf.particles[i];
        let mut final_vel = result.new_vel + repel * 0.5;
        final_vel.y = 0.0;
        p.vel = final_vel.clamp_length_max(SWARM_SPEED * 1.5);

        // Proof territory effects
        let cell = (p.pos.x.round() as i32, p.pos.z.round() as i32);
        let in_proof_territory = proof_territory.contains(&cell);
        if in_proof_territory {
            if owner == 0 {
                // Proof particles in own territory: regenerate 1 HP every 2 seconds
                // At 30Hz, that's every 60 ticks. Use position hash for stagger.
                let tick_hash = ((cell.0.wrapping_mul(73) ^ cell.1.wrapping_mul(137)) as u32) % 60;
                if tick_hash == 0 && p.hp < SWARM_HP + 3 {
                    p.hp += 1;
                }
            } else {
                // Enemy particles in Proof territory: 50% speed penalty
                p.vel *= 0.5;
            }
        }

        // Whisper field attrition: enemy particles inside the field decay faster
        if owner != 2 {
            let fog_cx = (p.pos.x / 4.0).floor() as i32;
            let fog_cz = (p.pos.z / 4.0).floor() as i32;
            let field_hp = whisper_field.cells.get(&(fog_cx, fog_cz)).copied().unwrap_or(0.0);
            if field_hp >= 2.0 {
                // In Whisper field: lose lifetime 2x faster + speed penalty
                p.lifetime -= dt * 2.0;
                p.vel *= 0.85;
            }
        }

        p.pos += p.vel * dt;
        let do_decay = if o_idx < 3 { faction_behaviors.factions[o_idx].decay_lifetime() } else { true };
        if do_decay { p.lifetime -= dt; }
        p.pos.y = if p.is_wall { LAYER_WALLS } else { LAYER_DRONES };

        // Circular map edge: soft bounce toward center near boundary
        let dist_from_center = p.pos.xz().length();
        let edge_start = MAP_RADIUS - 2.0;
        if dist_from_center > edge_start {
            let push_strength = (dist_from_center - edge_start) * 2.0;
            let toward_center = -p.pos.xz().normalize_or_zero();
            p.vel.x += toward_center.x * push_strength;
            p.vel.z += toward_center.y * push_strength;
        }
        // Hard clamp to radius
        if dist_from_center > MAP_RADIUS {
            let dir = p.pos.xz().normalize_or_zero();
            p.pos.x = dir.x * MAP_RADIUS;
            p.pos.z = dir.y * MAP_RADIUS;
        }

        // Impact: particle always dies, but only deals damage if target unshielded
        // Whisper particles push but never deal building damage (spec: "no damage")
        if let Some((entity, shielded)) = hit_entity {
            if !shielded && owner != 2 {
                let mut dmg = p.building_dmg;
                // Hunger density damage: bonus from nearby friendly swarm particles
                if owner == 1 {
                    let mut nearby = 0u32;
                    for dx in -1..=1 {
                        for dz in -1..=1 {
                            if let Some(indices) = grid.cells.get(&(pcx + dx, pcz + dz)) {
                                for &idx in indices {
                                    if idx == i { continue; }
                                    if swarm_snapshot[idx].1 == 1 { nearby += 1; }
                                }
                            }
                        }
                    }
                    // +1 damage per 5 nearby friendlies (dense swarm hits harder)
                    dmg += (nearby / 5) as i32;
                }
                *damage_map.entry(entity).or_insert(0) += dmg;
            }
            if flashes.particles.len() < FLASH_POOL_SIZE {
                flashes.particles.push(FlashParticle {
                    pos: p.pos,
                    lifetime: FLASH_LIFETIME,
                });
            }
            buf.particles.swap_remove(i);
            continue;
        }

        if p.lifetime <= 0.0 {
            buf.particles.swap_remove(i);
        } else {
            i += 1;
        }
    }

    // Apply damage
    for (entity, _, _, mut health, _) in targets.iter_mut() {
        if let Some(&dmg) = damage_map.get(&entity) {
            health.current -= dmg;
        }
    }
}

// Need to use SteerResult here since it's referenced locally
use crate::factions::SteerResult;

pub(crate) fn swarm_collision_system(
    mut buf: ResMut<SwarmBuffer>,
    mut flashes: ResMut<FlashBuffer>,
    mut debris: ResMut<DebrisBuffer>,
    mut grid: ResMut<SpatialGrid>,
    mut hunger_feedback: ResMut<HungerFeedback>,
    mut game_rng: ResMut<GameRng>,
    mut whisper_field: ResMut<WhisperField>,
    net_state: Res<NetworkState>,
    _whisper_rage: ResMut<WhisperRage>,
) {
    // Reset per-tick kill counters
    hunger_feedback.kills_this_tick = [0; 3];
    hunger_feedback.fight_hotspots.clear();

    // Enemy swarm particles collide with the Whisper field membrane.
    // Collision happens when a particle OUTSIDE the field is near the edge of an occupied cell.
    // This creates a clean line of impacts at the membrane surface.
    let cell_size = 4.0_f32;
    let hit_dist = 1.2_f32; // collision distance from cell edge

    let field_occupied: HashSet<(i32, i32)> = whisper_field.cells.keys()
        .filter(|k| whisper_field.cells.get(k).copied().unwrap_or(0.0) >= 1.0)
        .copied()
        .collect();

    for p in buf.particles.iter_mut() {
        if p.owner == 2 { continue; }
        let (fcx, fcz) = whisper_field.world_to_cell(p.pos.x, p.pos.z);

        // Particle must be OUTSIDE the field (in an empty cell)
        if field_occupied.contains(&(fcx, fcz)) {
            // Already inside — push outward hard
            // Find nearest empty neighbor direction
            let mut push = Vec3::ZERO;
            for &(dx, dz) in &[(-1i32,0),(1,0),(0,-1),(0,1)] {
                if !field_occupied.contains(&(fcx + dx, fcz + dz)) {
                    push += Vec3::new(dx as f32, 0.0, dz as f32);
                }
            }
            if push.length_squared() > 0.01 {
                p.vel = push.normalize() * SWARM_SPEED;
            }
            continue;
        }

        // Check if any adjacent cell is an occupied boundary cell
        let mut nearest_edge_dist_sq = f32::MAX;
        let mut nearest_edge_pos = Vec3::ZERO;
        let mut nearest_field_cell: Option<(i32, i32)> = None;

        for &(dx, dz) in &[(-1i32,0),(1,0),(0,-1),(0,1),(-1,-1),(-1,1),(1,-1),(1,1)] {
            let nk = (fcx + dx, fcz + dz);
            if !field_occupied.contains(&nk) { continue; }

            // Edge point: nearest point on this cell's boundary to the particle
            let (cwx, cwz) = whisper_field.cell_to_world(nk.0, nk.1);
            let half = cell_size * 0.5;
            let cell_min_x = cwx - half;
            let cell_min_z = cwz - half;
            let cell_max_x = cwx + half;
            let cell_max_z = cwz + half;
            let closest_x = p.pos.x.clamp(cell_min_x, cell_max_x);
            let closest_z = p.pos.z.clamp(cell_min_z, cell_max_z);
            let edge_pos = Vec3::new(closest_x, 0.0, closest_z);
            let d_sq = (p.pos - edge_pos).xz().length_squared();

            if d_sq < nearest_edge_dist_sq {
                nearest_edge_dist_sq = d_sq;
                nearest_edge_pos = edge_pos;
                nearest_field_cell = Some(nk);
            }
        }

        // Collision if within hit distance of the field edge
        if nearest_edge_dist_sq < hit_dist * hit_dist {
            if let Some(fk) = nearest_field_cell {
                if let Some(hp) = whisper_field.cells.get_mut(&fk) {
                    let dmg_table = match p.owner { 0 => PROOF_DAMAGE, 1 => HUNGER_DAMAGE, _ => WHISPER_DAMAGE };
                    if *hp >= 1.0 {
                        *hp -= dmg_table[1] as f32; // deal_to_field

                        // Burning Boundary: Field + Rage combo — membrane damage scales with HP
                        let whisper_flags = net_state.team_combo_flags[2];
                        let has_burning = whisper_flags & NET_SWARM != 0 && whisper_flags & NET_FACTORY != 0;
                        let bonus_dmg = if has_burning { (*hp / BURNING_BOUNDARY_DIVISOR) as i32 } else { 0 };
                        p.hp -= dmg_table[3] + bonus_dmg; // take_from_field + burning bonus

                        // Push away from the membrane
                        let push_dir = (p.pos - nearest_edge_pos).normalize_or_zero();
                        p.vel = push_dir * SWARM_SPEED * 0.6;

                        if flashes.particles.len() < FLASH_POOL_SIZE {
                            flashes.particles.push(FlashParticle {
                                pos: nearest_edge_pos + Vec3::Y * 0.3,
                                lifetime: FLASH_LIFETIME,
                            });
                        }
                    }
                }
            }
        }
    }

    // Build spatial grid
    grid.cells.clear();
    for (i, p) in buf.particles.iter().enumerate() {
        let cx = (p.pos.x / COLLISION_CELL).floor() as i32;
        let cz = (p.pos.z / COLLISION_CELL).floor() as i32;
        grid.cells.entry((cx, cz)).or_default().push(i);
    }

    // Find collisions: each collision deals 1 damage to both particles
    let radius_sq = COLLISION_RADIUS * COLLISION_RADIUS;
    let mut damage: Vec<i32> = vec![0; buf.particles.len()];
    let mut pushback_vel: Vec<Vec3> = vec![Vec3::ZERO; buf.particles.len()];
    let mut damaged_by: Vec<u8> = vec![0; buf.particles.len()]; // bitmask of attacker teams

    let mut cells: Vec<(i32, i32)> = grid.cells.keys().copied().collect();
    cells.sort(); // deterministic iteration order — critical for lockstep sync

    for (cx, cz) in &cells {
        let mut owner0: Vec<usize> = Vec::new();
        let mut owner1: Vec<usize> = Vec::new();
        let mut owner2: Vec<usize> = Vec::new();

        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(indices) = grid.cells.get(&(cx + dx, cz + dz)) {
                    for &idx in indices {
                        match buf.particles[idx].owner {
                            0 => owner0.push(idx),
                            1 => owner1.push(idx),
                            _ => owner2.push(idx),
                        }
                    }
                }
            }
        }

        if !grid.cells.contains_key(&(*cx, *cz)) { continue; }

        // Collide all enemy pairs: 0v1, 0v2, 1v2
        let pairs: [(&[usize], &[usize], u8, u8); 3] = [
            (&owner0, &owner1, 0, 1),
            (&owner0, &owner2, 0, 2),
            (&owner1, &owner2, 1, 2),
        ];

        for (team_a, team_b, team_a_id, team_b_id) in pairs {
            let mut j = 0;
            for &ia in team_a {
                if buf.particles[ia].hp - damage[ia] <= 0 { continue; }
                while j < team_b.len() && buf.particles[team_b[j]].hp - damage[team_b[j]] <= 0 {
                    j += 1;
                }
                if j >= team_b.len() { break; }

                let ib = team_b[j];
                let pa = buf.particles[ia].pos;
                let pb = buf.particles[ib].pos;
                let d_sq = (pa - pb).length_squared();

                if d_sq < radius_sq {
                    let a_owner = buf.particles[ia].owner;
                    let b_owner = buf.particles[ib].owner;

                    // Whisper particles don't deal damage but push attackers back
                    if a_owner == 2 {
                        // a is Whisper: takes damage but doesn't deal any
                        damage[ia] += 1;
                        damaged_by[ia] |= 1 << team_b_id;
                        // Push b away from the Whisper particle
                        let pushback = (pb - pa).normalize_or_zero() * SWARM_SPEED * 0.5;
                        pushback_vel[ib] += pushback;
                    } else if b_owner == 2 {
                        // b is Whisper: takes damage but doesn't deal any
                        damage[ib] += 1;
                        damaged_by[ib] |= 1 << team_a_id;
                        let pushback = (pa - pb).normalize_or_zero() * SWARM_SPEED * 0.5;
                        pushback_vel[ia] += pushback;
                    } else {
                        // Normal collision: both take damage
                        damage[ia] += 1;
                        damage[ib] += 1;
                        damaged_by[ia] |= 1 << team_b_id;
                        damaged_by[ib] |= 1 << team_a_id;
                    }
                    j += 1;

                    if flashes.particles.len() < FLASH_POOL_SIZE {
                        flashes.particles.push(FlashParticle {
                            pos: (pa + pb) * 0.5,
                            lifetime: FLASH_LIFETIME,
                        });
                    }
                }
            }
        }
    }

    // Apply damage, pushback, and remove dead
    for i in 0..buf.particles.len() {
        buf.particles[i].hp -= damage[i];
        let pb = pushback_vel[i];
        if pb.length_squared() > 0.01 {
            buf.particles[i].vel = Vec3::new(pb.x, 0.0, pb.z);
        }
    }

    // Hunger consume: nearby Hunger particles gain +1 HP when an enemy dies
    // (feeding frenzy — successful swarms get tankier)
    for i in 0..buf.particles.len() {
        if buf.particles[i].hp > 0 { continue; } // only dead particles
        if buf.particles[i].owner == 1 { continue; } // Hunger doesn't feed on own dead
        let dead_pos = buf.particles[i].pos;
        let cx = (dead_pos.x / COLLISION_CELL).floor() as i32;
        let cz = (dead_pos.z / COLLISION_CELL).floor() as i32;
        // Find nearby Hunger particles and feed them
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(indices) = grid.cells.get(&(cx + dx, cz + dz)) {
                    for &idx in indices {
                        if idx >= buf.particles.len() { continue; }
                        if buf.particles[idx].owner != 1 { continue; }
                        if buf.particles[idx].hp <= 0 { continue; }
                        let d_sq = (buf.particles[idx].pos - dead_pos).length_squared();
                        if d_sq < COLLISION_CELL * COLLISION_CELL {
                            buf.particles[idx].hp += 1;
                            break; // only one feeder per kill
                        }
                    }
                }
            }
        }
    }

    let mut i = buf.particles.len();
    while i > 0 {
        i -= 1;
        if buf.particles[i].hp <= 0 {
            // Credit each team that dealt damage to this particle
            for team in 0u8..3 {
                if damaged_by[i] & (1 << team) != 0 {
                    hunger_feedback.kills_this_tick[team as usize] += 1;
                }
            }
            // Record fight hotspot for Hunger's fight-attraction mechanic
            if buf.particles[i].owner == 1 {
                hunger_feedback.fight_hotspots.push(buf.particles[i].pos);
            }
            // Spawn 1-2 debris particles for collision deaths
            let particle_pos = buf.particles[i].pos;
            let particle_owner = buf.particles[i].owner;
            let debris_count = 1 + (game_rng.next_u64() % 2) as usize;
            for _ in 0..debris_count {
                if debris.particles.len() < DEBRIS_POOL_SIZE {
                    debris.particles.push(DebrisParticle {
                        pos: particle_pos,
                        vel: Vec3::new(game_rng.range(-2.0, 2.0), game_rng.range(1.0, 3.0), game_rng.range(-2.0, 2.0)),
                        lifetime: DEBRIS_LIFETIME * 0.5, // shorter than building debris
                        owner: particle_owner,
                    });
                }
            }
            let dead_pos = buf.particles[i].pos;
            let dead_owner = buf.particles[i].owner;
            let killer = damaged_by[i];

            // === HUNGER COMBO: Consumption Spawning (Hive + Ingestion) ===
            // If a Hunger particle killed an enemy, chance to spawn a new swarmling
            if killer == 1 && dead_owner != 1 {
                let hunger_flags = net_state.team_combo_flags[1];
                let has_consumption = hunger_flags & NET_SWARM != 0 && hunger_flags & NET_MINING != 0;
                if has_consumption && game_rng.range(0.0, 1.0) < CONSUMPTION_SPAWN_CHANCE {
                    if buf.particles.len() < RENDER_POOL_SIZE {
                        buf.particles.push(SwarmParticle {
                            pos: dead_pos,
                            vel: Vec3::new(game_rng.range(-1.0, 1.0), 0.0, game_rng.range(-1.0, 1.0)).normalize_or_zero() * SWARM_SPEED,
                            lifetime: SWARM_LIFETIME,
                            owner: 1,
                            hp: HUNGER_SWARM_HP,
                            building_dmg: 1,
                            is_wall: false,
                            grid_node: None,
                            mode: DroneMode::Free,
                        });
                    }
                }
            }

            // === HUNGER COMBO: Fission (Hive + Recycling) ===
            // Dying Hunger swarmlings split into 2 weaker ones
            if dead_owner == 1 {
                let hunger_flags = net_state.team_combo_flags[1];
                let has_fission = hunger_flags & NET_SWARM != 0 && hunger_flags & NET_DEFENSE != 0;
                if has_fission && buf.particles.len() + 2 <= RENDER_POOL_SIZE {
                    for _ in 0..2 {
                        buf.particles.push(SwarmParticle {
                            pos: dead_pos + Vec3::new(game_rng.range(-0.3, 0.3), 0.0, game_rng.range(-0.3, 0.3)),
                            vel: Vec3::new(game_rng.range(-1.0, 1.0), 0.0, game_rng.range(-1.0, 1.0)).normalize_or_zero() * SWARM_SPEED,
                            lifetime: SWARM_LIFETIME * 0.5,
                            owner: 1,
                            hp: FISSION_HP,
                            building_dmg: 1,
                            is_wall: false,
                            grid_node: None,
                            mode: DroneMode::Free,
                        });
                    }
                }
            }

            let removed_idx = i;
            buf.particles.swap_remove(removed_idx);
            let last = damaged_by.len() - 1;
            if removed_idx < last {
                damaged_by.swap(removed_idx, last);
            }
            damaged_by.pop();
        }
    }
}

pub(crate) fn swarm_gather_collision_system(
    buf: Res<SwarmBuffer>,
    mut gather_buf: ResMut<GatherBuffer>,
    mut flashes: ResMut<FlashBuffer>,
    grid: Res<SpatialGrid>,
) {
    let kill_range_sq = COLLISION_RADIUS * COLLISION_RADIUS;

    let mut i = 0;
    while i < gather_buf.particles.len() {
        let gp = &gather_buf.particles[i];
        let gcx = (gp.pos.x / COLLISION_CELL).floor() as i32;
        let gcz = (gp.pos.z / COLLISION_CELL).floor() as i32;

        let mut killed = false;
        'search: for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(indices) = grid.cells.get(&(gcx + dx, gcz + dz)) {
                    for &idx in indices {
                        if idx >= buf.particles.len() { continue; }
                        let sp = &buf.particles[idx];
                        if sp.owner == gp.owner { continue; }
                        let d = (sp.pos.x - gp.pos.x) * (sp.pos.x - gp.pos.x)
                              + (sp.pos.z - gp.pos.z) * (sp.pos.z - gp.pos.z);
                        if d < kill_range_sq {
                            killed = true;
                            break 'search;
                        }
                    }
                }
            }
        }

        if killed {
            if flashes.particles.len() < FLASH_POOL_SIZE {
                flashes.particles.push(FlashParticle {
                    pos: gather_buf.particles[i].pos,
                    lifetime: FLASH_LIFETIME,
                });
            }
            gather_buf.particles.swap_remove(i);
        } else {
            i += 1;
        }
    }
}

pub(crate) fn clearer_attack_system(
    mut clearers: Query<(&Transform, &mut SwarmClearer, &Owner, &Health)>,
    mut buf: ResMut<SwarmBuffer>,
    mut flashes: ResMut<FlashBuffer>,
) {
    let range_sq = SWEEP_RANGE * SWEEP_RANGE;

    for (transform, mut clearer, owner, health) in clearers.iter_mut() {
        if health.current <= 0 { continue; }
        // Cooldown phase
        if clearer.cooldown_timer > 0 {
            clearer.cooldown_timer -= 1;
            clearer.firing = false;
            continue;
        }

        // Wind-up phase
        if !clearer.firing {
            clearer.firing = true;
            clearer.windup_timer = SWEEP_DELAY;
        }

        if clearer.windup_timer > 0 {
            clearer.windup_timer -= 1;
            continue;
        }

        // Fire the sweep
        let pos = transform.translation;
        let facing = transform.rotation * Vec3::NEG_Z; // forward direction
        let facing_2d = Vec2::new(facing.x, facing.z).normalize_or_zero();

        let mut i = 0;
        while i < buf.particles.len() {
            let p = &buf.particles[i];

            // Only hit enemy particles
            if p.owner == owner.0 {
                i += 1;
                continue;
            }

            let to_p = Vec2::new(p.pos.x - pos.x, p.pos.z - pos.z);
            let dist_sq = to_p.length_squared();

            if dist_sq < range_sq && dist_sq > 0.01 {
                let to_p_norm = to_p.normalize();
                let dot = facing_2d.dot(to_p_norm);

                if dot >= SWEEP_HALF_ANGLE.cos() {
                    // In the arc — deal 2 damage
                    buf.particles[i].hp -= 2;
                    if buf.particles[i].hp <= 0 {
                        if flashes.particles.len() < FLASH_POOL_SIZE {
                            flashes.particles.push(FlashParticle {
                                pos: buf.particles[i].pos,
                                lifetime: FLASH_LIFETIME,
                            });
                        }
                        buf.particles.swap_remove(i);
                        continue;
                    }
                }
            }

            i += 1;
        }

        // Reset cooldown
        clearer.firing = false;
        clearer.cooldown_timer = SWEEP_COOLDOWN;
    }
}

pub(crate) fn unit_combat_system(
    mut commands: Commands,
    beam_assets: Res<BeamAssets>,
    mut attackers: Query<(Entity, &Transform, &Owner, &mut UnitAttacker)>,
    mut health_q: Query<(Entity, &Owner, &GlobalTransform, &mut Health)>,
    mut shields: Query<&mut Shield>,
) {
    // Snapshot all potential targets (includes attackers, buildings, everything with Owner+Health)
    let targets: Vec<(Entity, u8, Vec3)> = health_q
        .iter()
        .filter(|(_, _, _, h)| h.current > 0)
        .map(|(e, o, gt, _)| (e, o.0, gt.translation()))
        .collect();

    let mut damage_map: HashMap<Entity, i32> = HashMap::new();
    let mut beams_to_spawn: Vec<(Vec3, Vec3, u8)> = Vec::new();

    for (entity, transform, owner, mut attacker) in attackers.iter_mut() {
        // Check if we're alive via target snapshot
        let alive = targets.iter().any(|&(e, _, _)| e == entity);
        if !alive { continue; }

        if attacker.timer > 0 {
            attacker.timer -= 1;
            continue;
        }

        let pos = transform.translation;
        let range_sq = attacker.range * attacker.range;

        // Find nearest enemy
        let mut best: Option<(Entity, Vec3)> = None;
        let mut best_dist = f32::MAX;

        for &(e, o, tpos) in &targets {
            if o == owner.0 || e == entity { continue; }
            let d = (tpos - pos).length_squared();
            if d < range_sq && d < best_dist {
                best_dist = d;
                best = Some((e, tpos));
            }
        }

        if let Some((target_entity, target_pos)) = best {
            *damage_map.entry(target_entity).or_insert(0) += attacker.damage;
            attacker.timer = attacker.cooldown;
            beams_to_spawn.push((pos, target_pos, owner.0));
        }
    }

    // Apply damage and pop shields
    for (entity, _, _, mut health) in health_q.iter_mut() {
        if let Some(&dmg) = damage_map.get(&entity) {
            health.current -= dmg;
            // Pop shield if this entity has one
            if let Ok(mut shield) = shields.get_mut(entity) {
                shield.active = false;
                shield.cooldown = LINESWEEP_SHIELD_COOLDOWN;
            }
        }
    }

    // Spawn beam visuals
    for (from, to, owner) in beams_to_spawn {
        let mat = match owner {
            0 => beam_assets.player_mat.clone(),
            1 => beam_assets.enemy_mat.clone(),
            _ => beam_assets.whisper_mat.clone(),
        };
        let midpoint = (from + to) * 0.5 + Vec3::Y * 0.3;
        let diff = to - from;
        let length = diff.length().max(0.1);
        let dir = diff.normalize();

        commands.spawn((
            Mesh3d(beam_assets.mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(midpoint)
                .looking_to(dir, Vec3::Y)
                .with_scale(Vec3::new(1.0, 1.0, length)),
            AttackBeam { timer: 0.1 },
        ));
    }
}

pub(crate) fn wall_ghost_system(
    mut commands: Commands,
    walls: Res<SwarmWalls>,
    ghosts: Query<Entity, With<WallGhostMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Despawn old ghosts
    for e in ghosts.iter() {
        commands.entity(e).despawn();
    }
    // Spawn ghost cubes for unfilled wall slots
    let ghost_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.15, 0.15, 0.15)));
    let ghost_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.8, 1.0, 0.25),
        emissive: LinearRgba::new(0.0, 0.8, 1.0, 1.0) * 5.0,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    for slot in walls.slots.iter() {
        if slot.filled { continue; }
        commands.spawn((
            Mesh3d(ghost_mesh.clone()),
            MeshMaterial3d(ghost_mat.clone()),
            Transform::from_translation(slot.pos),
            WallGhostMarker,
        ));
    }
}

pub(crate) fn beam_cleanup_system(
    mut commands: Commands,
    time: Res<Time>,
    mut beams: Query<(Entity, &mut AttackBeam)>,
) {
    for (entity, mut beam) in beams.iter_mut() {
        beam.timer -= time.delta_secs();
        if beam.timer <= 0.0 {
            commands.entity(entity).despawn_recursive();
        }
    }
}

pub(crate) fn line_sweeper_system(
    mut commands: Commands,
    beam_assets: Res<BeamAssets>,
    mut sweepers: Query<(Entity, &Transform, &Owner, &Health, &LineSweeper, &mut Shield)>,
    mut buf: ResMut<SwarmBuffer>,
    mut flashes: ResMut<FlashBuffer>,
) {
    let connect_sq = LINESWEEP_CONNECT_RANGE * LINESWEEP_CONNECT_RANGE;
    let beam_w_sq = LINESWEEP_BEAM_WIDTH * LINESWEEP_BEAM_WIDTH;

    // Tick shield cooldowns and restore
    for (_, _, _, _, _, mut shield) in sweepers.iter_mut() {
        if !shield.active {
            if shield.cooldown > 0 {
                shield.cooldown -= 1;
            } else {
                shield.active = true;
            }
        }
    }

    // Snapshot sweeper positions for connection finding
    let sweeper_data: Vec<(Entity, u8, Vec3)> = sweepers
        .iter()
        .filter(|(_, _, _, h, _, _)| h.current > 0)
        .map(|(e, t, o, _, _, _)| (e, o.0, t.translation))
        .collect();

    // Find connected pairs (same team, within range, no duplicates)
    let mut pairs: Vec<(Vec3, Vec3, u8)> = Vec::new();
    for i in 0..sweeper_data.len() {
        for j in (i + 1)..sweeper_data.len() {
            let (_, o1, p1) = sweeper_data[i];
            let (_, o2, p2) = sweeper_data[j];
            if o1 != o2 { continue; }
            let d_sq = (p1 - p2).length_squared();
            if d_sq < connect_sq {
                pairs.push((p1, p2, o1));
            }
        }
    }

    // For each beam pair, kill enemy swarm particles near the line segment
    for &(a, b, beam_owner) in &pairs {
        let ab = b - a;
        let ab_len_sq = ab.length_squared();
        if ab_len_sq < 0.01 { continue; }

        let mut i = 0;
        while i < buf.particles.len() {
            let p = &buf.particles[i];
            if p.owner == beam_owner {
                i += 1;
                continue;
            }

            // Point-to-line-segment distance (XZ plane)
            let ap = p.pos - a;
            let t = (ap.dot(ab) / ab_len_sq).clamp(0.0, 1.0);
            let closest = a + ab * t;
            let dx = p.pos.x - closest.x;
            let dz = p.pos.z - closest.z;
            let dist_sq = dx * dx + dz * dz;

            if dist_sq < beam_w_sq {
                buf.particles[i].hp -= 1;
                if buf.particles[i].hp <= 0 {
                    if flashes.particles.len() < FLASH_POOL_SIZE {
                        flashes.particles.push(FlashParticle {
                            pos: buf.particles[i].pos,
                            lifetime: FLASH_LIFETIME,
                        });
                    }
                    buf.particles.swap_remove(i);
                } else {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }

        // Spawn visual beam (short-lived, refreshed each tick)
        let midpoint = (a + b) * 0.5 + Vec3::Y * 0.5;
        let diff = b - a;
        let length = diff.length().max(0.1);
        let dir = diff.normalize();
        let mat = match beam_owner {
            0 => beam_assets.player_mat.clone(),
            1 => beam_assets.enemy_mat.clone(),
            _ => beam_assets.whisper_mat.clone(),
        };

        commands.spawn((
            Mesh3d(beam_assets.mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(midpoint)
                .looking_to(dir, Vec3::Y)
                .with_scale(Vec3::new(2.0, 2.0, length)),
            AttackBeam { timer: 1.0 / SIM_HZ as f32 + 0.02 },
        ));
    }
}

pub(crate) fn death_system(
    mut commands: Commands,
    mut debris: ResMut<DebrisBuffer>,
    mut game_rng: ResMut<GameRng>,
    entities: Query<(Entity, &Health, &GlobalTransform, &Owner)>,
) {
    for (entity, health, gt, owner) in entities.iter() {
        if health.current > 0 { continue; }

        let pos = gt.translation();

        // Spawn debris shards
        for _ in 0..DEBRIS_PER_DEATH {
            if debris.particles.len() >= DEBRIS_POOL_SIZE { break; }

            let dir = Vec3::new(
                game_rng.range(-1.0, 1.0),
                game_rng.range(0.3, 1.0),
                game_rng.range(-1.0, 1.0),
            )
            .normalize();

            debris.particles.push(DebrisParticle {
                pos: pos + dir * game_rng.range(0.0, 0.5),
                vel: dir * DEBRIS_SPEED * game_rng.range(0.3, 1.0),
                lifetime: DEBRIS_LIFETIME + game_rng.range(-0.5, 0.5),
                owner: owner.0,
            });
        }

        commands.entity(entity).despawn_recursive();
    }
}

pub(crate) fn debris_simulate_system(mut debris: ResMut<DebrisBuffer>) {
    let dt = 1.0 / SIM_HZ as f32;

    let mut i = 0;
    while i < debris.particles.len() {
        let p = &mut debris.particles[i];
        p.vel.y -= DEBRIS_GRAVITY * dt;
        p.pos += p.vel * dt;
        p.lifetime -= dt;

        // Bounce off ground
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

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Sync render pools (Update)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn sync_render_pool(
    buf: Res<SwarmBuffer>,
    time: Res<Time>,
    mut render_entities: Query<(&SwarmRenderEntity, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    let third_pool = RENDER_POOL_SIZE / 3;

    // Store position + grid_node for Proof rotation
    let mut p0_data: Vec<(Vec3, Option<(i32, i32)>)> = Vec::new();
    let mut p1_positions: Vec<Vec3> = Vec::new();

    for p in &buf.particles {
        match p.owner {
            0 => p0_data.push((p.pos, p.grid_node)),
            1 => p1_positions.push(p.pos),
            _ => {} // Whisper particles rendered as field, not individually
        }
    }



    for (sre, mut transform, mut vis) in render_entities.iter_mut() {
        if sre.index < third_pool {
            // Proof particles (owner 0)
            let local = sre.index;
            if local < p0_data.len() {
                let (pos, grid_node) = p0_data[local];
                transform.translation = pos;
                if grid_node.is_some() {
                    // Grid-settled: slower rotation, smaller, fainter presence
                    transform.rotation = Quat::from_rotation_y(t * 0.3 + pos.x + pos.z);
                    transform.scale = Vec3::splat(0.5);
                } else {
                    // Free-flying: full size
                    transform.rotation = Quat::IDENTITY;
                    transform.scale = Vec3::ONE;
                }
                *vis = Visibility::Visible;
            } else {
                *vis = Visibility::Hidden;
                transform.translation.y = -100.0;
            }
        } else if sre.index < third_pool * 2 {
            // Hunger particles (owner 1)
            let local = sre.index - third_pool;
            if local < p1_positions.len() {
                transform.translation = p1_positions[local];
                transform.rotation = Quat::IDENTITY;
                transform.scale = Vec3::ONE;
                *vis = Visibility::Visible;
            } else {
                *vis = Visibility::Hidden;
                transform.translation.y = -100.0;
            }
        } else {
            // Whisper: no individual particle rendering — bubble shader handles visuals
            *vis = Visibility::Hidden;
            transform.translation.y = -100.0;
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

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Mobile unit movement (FixedUpdate)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn mobile_unit_system(mut units: Query<(&mut Transform, &mut MobileUnit)>) {
    let dt = 1.0 / SIM_HZ as f32;

    for (mut transform, mut unit) in units.iter_mut() {
        if let Some(target) = unit.move_target {
            let to_target = target - transform.translation;
            let dist = to_target.xz().length();

            if dist < 0.5 {
                unit.move_target = None;
            } else {
                let dir = Vec3::new(to_target.x, 0.0, to_target.z).normalize();
                transform.translation += dir * unit.speed * dt;
                transform.rotation = Quat::from_rotation_y(dir.x.atan2(dir.z));
            }
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Camera
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn camera_input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut scroll_events: EventReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    mut cam: ResMut<CameraController>,
    tuner: Res<FieldTuner>,
) {
    let dt = time.delta_secs();

    // Right-click drag to rotate camera
    let cursor_pos = windows.get_single().ok()
        .and_then(|w| w.cursor_position())
        .unwrap_or(cam.last_mouse);

    if mouse_buttons.just_pressed(MouseButton::Right) {
        cam.dragging = true;
        cam.last_mouse = cursor_pos;
    }
    if mouse_buttons.just_released(MouseButton::Right) {
        cam.dragging = false;
    }
    if cam.dragging {
        let delta = cursor_pos - cam.last_mouse;
        cam.last_mouse = cursor_pos;

        let sensitivity = 0.005;
        cam.target_yaw -= delta.x * sensitivity;
        cam.target_pitch = (cam.target_pitch + delta.y * sensitivity)
            .clamp(10.0_f32.to_radians(), 85.0_f32.to_radians());
    }

    // WASD pan
    let mut pan = Vec3::ZERO;
    let fwd = Vec3::new(-cam.yaw.sin(), 0.0, -cam.yaw.cos());
    let right = Vec3::new(fwd.z, 0.0, -fwd.x);

    if keys.pressed(KeyCode::KeyW) || (!tuner.active && keys.pressed(KeyCode::ArrowUp)) {
        pan += fwd;
    }
    if keys.pressed(KeyCode::KeyS) || (!tuner.active && keys.pressed(KeyCode::ArrowDown)) {
        pan -= fwd;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        pan -= right;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        pan += right;
    }

    if pan.length_squared() > 0.001 {
        let zoom_factor = cam.zoom / 50.0;
        cam.target_pos += pan.normalize() * CAM_PAN_SPEED * zoom_factor * dt;
    }

    let cam_dist = cam.target_pos.xz().length();
    let cam_bound = MAP_RADIUS * 1.1;
    if cam_dist > cam_bound {
        let dir = cam.target_pos.xz().normalize_or_zero();
        cam.target_pos.x = dir.x * cam_bound;
        cam.target_pos.z = dir.y * cam_bound;
    }

    for ev in scroll_events.read() {
        let delta = match ev.unit {
            MouseScrollUnit::Line => ev.y,
            MouseScrollUnit::Pixel => ev.y * 0.01,
        };
        cam.target_zoom -= delta * CAM_ZOOM_STEP;
        cam.target_zoom = cam.target_zoom.clamp(CAM_ZOOM_MIN, CAM_ZOOM_MAX);
    }
}

pub(crate) fn camera_update_system(
    mut cam: ResMut<CameraController>,
    time: Res<Time>,
    mut query: Query<&mut Transform, With<Camera3d>>,
) {
    let dt = time.delta_secs();
    let smooth = (CAM_SMOOTH * dt).min(1.0);

    let delta_pos = (cam.target_pos - cam.pos) * smooth;
    cam.pos += delta_pos;
    cam.yaw += angle_diff(cam.yaw, cam.target_yaw) * smooth;
    cam.pitch += (cam.target_pitch - cam.pitch) * smooth;
    cam.zoom += (cam.target_zoom - cam.zoom) * smooth;

    for mut transform in query.iter_mut() {
        let look_at = cam.pos;
        let pitch = cam.pitch;
        let dist = cam.zoom;

        let offset = Vec3::new(
            cam.yaw.sin() * pitch.cos() * dist,
            pitch.sin() * dist,
            cam.yaw.cos() * pitch.cos() * dist,
        );

        transform.translation = look_at + offset;
        *transform = transform.looking_at(look_at, Vec3::Y);
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Input — swarm control, player switch, command input
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn swarm_control_input_system(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &Transform), With<Camera3d>>,
    mut control: ResMut<SwarmControlState>,
    mut walls: ResMut<SwarmWalls>,
    active: Res<ActivePlayer>,
    preview_q: Query<Entity, With<WallPreviewLine>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    role: Res<NetRole>,
    mut input_buf: ResMut<InputBuffer>,
    proof_grid: Res<ProofGridTransform>,
    faction_behaviors: Res<FactionBehaviors>,
) {
    // Toggle swarm control mode with F
    if keys.just_pressed(KeyCode::KeyF) {
        control.active = !control.active;
        if !control.active {
            control.drawing = false;
            control.draw_points.clear();
            // Clean up preview lines
            for e in preview_q.iter() {
                commands.entity(e).despawn_recursive();
            }
        }
    }

    if !control.active { return; }

    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, cam_transform)) = camera_q.get_single() else { return };
    let Some(cursor_pos) = window.cursor_position() else { return };
    let Some(ground_pos) = ray_ground_intersect(cam_transform, camera, cursor_pos, window) else {
        return;
    };

    // Start drawing with left click
    if mouse_buttons.just_pressed(MouseButton::Left) {
        control.drawing = true;
        control.draw_points.clear();
        control.draw_points.push(ground_pos);
        // Clean up old preview
        for e in preview_q.iter() {
            commands.entity(e).despawn_recursive();
        }
    }

    // Continue drawing
    if control.drawing && mouse_buttons.pressed(MouseButton::Left) {
        // Add point if far enough from last
        if let Some(&last) = control.draw_points.last() {
            if (ground_pos - last).xz().length() > WALL_SLOT_SPACING * 2.0 {
                control.draw_points.push(ground_pos);

                // Spawn preview line segment
                let mid = (last + ground_pos) * 0.5 + Vec3::Y * 0.3;
                let diff = ground_pos - last;
                let len = diff.length().max(0.01);
                let dir = diff.normalize();
                let mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.1, 0.1, 1.0)));
                let mat = materials.add(StandardMaterial {
                    base_color: Color::linear_rgba(0.0, 1.0, 0.5, 0.5),
                    emissive: LinearRgba::new(0.0, 1.0, 0.5, 1.0) * 8.0,
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                });
                commands.spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(mat),
                    Transform::from_translation(mid)
                        .looking_to(dir, Vec3::Y)
                        .with_scale(Vec3::new(1.0, 1.0, len)),
                    WallPreviewLine,
                ));
            }
        }
    }

    // Finish drawing on release
    if mouse_buttons.just_released(MouseButton::Left) && control.drawing {
        control.drawing = false;

        // Sample the drawn path into wall slots
        let mut new_wall_positions: Vec<(f32, f32)> = Vec::new();
        if control.draw_points.len() >= 2 {
            for w in 0..control.draw_points.len() - 1 {
                let a = control.draw_points[w];
                let b = control.draw_points[w + 1];
                let seg = b - a;
                let seg_len = seg.xz().length();
                let steps = (seg_len / WALL_SLOT_SPACING).ceil() as usize;
                for s in 0..steps {
                    let t = s as f32 / steps.max(1) as f32;
                    let pos = a + seg * t;
                    new_wall_positions.push((pos.x, pos.z));
                }
            }
        }

        // For Proof: filter to only positions within grid territory
        if active.team == 0 {
            let territory = faction_behaviors.proof_territory();
            new_wall_positions.retain(|&(wx, wz)| {
                let node = proof_grid.snap_to_node(Vec2::new(wx, wz));
                territory.contains(&node)
            });
        }

        if !new_wall_positions.is_empty() {
            if *role != NetRole::Offline {
                // Multiplayer: route through input buffer for deterministic sync
                input_buf.pending_commands.push(GameCommand::PlaceWall {
                    slots: new_wall_positions,
                });
            } else {
                // Offline: apply immediately
                for &(wx, wz) in &new_wall_positions {
                    walls.slots.push(WallSlot {
                        pos: Vec3::new(wx, 0.0, wz),
                        owner: active.team,
                        filled: false,
                        age: 0.0,
                        assigned_drone: None,
                        timeout: 0.0,
                    });
                }
            }
        }

        control.draw_points.clear();

        // Clean up preview after a delay (or immediately)
        for e in preview_q.iter() {
            commands.entity(e).despawn_recursive();
        }
    }
}

pub(crate) fn player_switch_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut active: ResMut<ActivePlayer>,
    mut cam: ResMut<CameraController>,
    mut commands: Commands,
    selected_q: Query<Entity, With<Selected>>,
    mut scenario: ResMut<SelectedScenario>,
    mut overlay: ResMut<OverlayVisible>,
    bases_q: Query<(&Transform, &Owner), With<HomeBase>>,
) {
    if keys.just_pressed(KeyCode::Tab) {
        overlay.0 = !overlay.0;
    }
    // F1/F2/F3 switch by player index (not faction). Only teams with a home
    // base in the current game are selectable.
    let mut teams_in_game: Vec<(u8, Vec3)> = bases_q.iter()
        .map(|(tf, o)| (o.0, tf.translation))
        .collect();
    teams_in_game.sort_by_key(|(t, _)| *t);
    teams_in_game.dedup_by_key(|(t, _)| *t);

    let fkey = if keys.just_pressed(KeyCode::F1) { Some(0usize) }
        else if keys.just_pressed(KeyCode::F2) { Some(1) }
        else if keys.just_pressed(KeyCode::F3) { Some(2) }
        else { None };

    if let Some(player_idx) = fkey {
        if let Some(&(team, base_pos)) = teams_in_game.get(player_idx) {
            if active.team != team {
                active.team = team;
                for e in selected_q.iter() {
                    commands.entity(e).remove::<Selected>();
                }
                cam.target_pos = base_pos;
            }
        }
    }

    // F5-F11: select scenario (takes effect on restart)
    let scenarios = all_scenarios();
    let new_index = if keys.just_pressed(KeyCode::F5) { Some(0) }
        else if keys.just_pressed(KeyCode::F6) { Some(1) }
        else if keys.just_pressed(KeyCode::F7) { Some(2) }
        else if keys.just_pressed(KeyCode::F8) { Some(3) }
        else if keys.just_pressed(KeyCode::F9) { Some(4) }
        else if keys.just_pressed(KeyCode::F10) { Some(5) }
        else if keys.just_pressed(KeyCode::F11) { Some(6) }
        else { None };
    if let Some(idx) = new_index {
        if idx < scenarios.len() && scenario.index != idx {
            scenario.index = idx;
            info!("Scenario changed to [{}]: {} — restart to apply", idx, scenarios[idx].name);
        }
    }
}

pub(crate) fn command_input_system(
    mut commands: Commands,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &Transform), With<Camera3d>>,
    control: Res<SwarmControlState>,
    active: Res<ActivePlayer>,
    mut units: Query<(Entity, &mut MobileUnit, &Transform, &Owner), Without<Camera3d>>,
    selectables: Query<(Entity, &Transform, &Owner), (With<Health>, Without<Camera3d>)>,
    selected_q: Query<Entity, With<Selected>>,
    role: Res<NetRole>,
    mut input_buf: ResMut<InputBuffer>,
) {
    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, cam_transform)) = camera_q.get_single() else { return };
    let Some(cursor_pos) = window.cursor_position() else { return };
    let Some(ground_pos) = ray_ground_intersect(cam_transform, camera, cursor_pos, window) else {
        return;
    };

    // Left-click: select nearest entity with Health (when not in wall mode)
    if mouse_buttons.just_pressed(MouseButton::Left) && !control.active {
        for e in selected_q.iter() {
            commands.entity(e).remove::<Selected>();
        }
        let mut best: Option<Entity> = None;
        let mut best_dist = 64.0_f32; // 8 unit selection radius
        for (entity, tf, owner) in selectables.iter() {
            if owner.0 != active.team { continue; }
            let d = (tf.translation - ground_pos).xz().length_squared();
            if d < best_dist {
                best_dist = d;
                best = Some(entity);
            }
        }
        if let Some(entity) = best {
            commands.entity(entity).insert(Selected);
        }
    }

    // Right-click: move selected mobile units (or all active-player units if none selected)
    if mouse_buttons.just_pressed(MouseButton::Right) {
        if *role == NetRole::Offline {
            // Offline: apply immediately
            let has_selection = !selected_q.is_empty();
            for (entity, mut unit, _, owner) in units.iter_mut() {
                if owner.0 != active.team { continue; }
                if has_selection && !selected_q.contains(entity) { continue; }
                unit.move_target = Some(ground_pos);
            }
        } else {
            // Multiplayer: route through input buffer for deterministic sync
            input_buf.pending_commands.push(GameCommand::MoveUnits {
                target_x: ground_pos.x,
                target_z: ground_pos.z,
            });
        }
    }
}

pub(crate) fn spawn_node(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    bubble_materials: &mut Assets<crate::bubble::BubbleMaterial>,
    edge_materials: &mut Assets<crate::proof_edge::ProofEdgeMaterial>,
    hunger_materials: &mut Assets<crate::hunger_mat::HungerMaterial>,
    hbar: &HealthBarMeshes,
    pos: Vec3,
    owner: u8,
    flag: u8,
    enemy_pos: Vec3,
    grid_angle: f32,
    galaxy_center: Option<Vec3>,
) -> Entity {
    // Color based on network type
    let (r, g, b) = match flag {
        NET_BUILD    => (0.1, 0.6, 1.0),
        NET_RESEARCH => (0.2, 0.3, 1.0),
        NET_SWARM    => (0.0, 0.9, 1.0),
        NET_MINING   => (0.1, 0.85, 0.7),
        NET_MILITARY => (0.9, 0.2, 0.2),
        NET_DEFENSE  => (0.1, 0.6, 1.0),
        NET_FACTORY  => (0.0, 0.7, 0.9),
        _ => (0.5, 0.5, 0.5),
    };

    // Whisper buildings use the bubble shader with per-type shapes
    if owner == 2 {
        let (base_col, edge_col, ripple_pattern, ripple_strength) = whisper_node_style(flag);

        // Each network type gets a distinct silhouette via mesh + scale
        // y_offset raises the mesh so its base sits on the ground plane
        let (mesh, scale, y_offset) = match flag {
            NET_FACTORY => {
                // Rage: tall sharp spike, same ~3 unit base footprint
                (meshes.add(Mesh::from(bevy::math::primitives::Cone { radius: 1.5, height: 12.0 })),
                 Vec3::new(1.0, 1.0, 1.0), 6.0)
            }
            NET_SWARM => {
                // Field: shield volcano — same ~3 unit base, low and flat
                (meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(1.5))),
                 Vec3::new(2.0, 0.4, 2.0), 0.0)
            }
            NET_RESEARCH => {
                // Ascension: tall slender ellipsoid, ~3 unit base
                (meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(1.5))),
                 Vec3::new(1.0, 2.5, 1.0), 0.0)
            }
            NET_MINING => {
                // Power: squat cylinder, ~3 unit base
                (meshes.add(Mesh::from(bevy::math::primitives::Cylinder::new(1.5, 2.0))),
                 Vec3::ONE, 0.0)
            }
            NET_DEFENSE => {
                // Form: torus, ~3 unit base
                (meshes.add(Mesh::from(bevy::math::primitives::Torus::new(0.5, 1.5))),
                 Vec3::new(1.0, 0.8, 1.0), 0.0)
            }
            NET_MILITARY => {
                // Gaze: tall capsule, ~3 unit base
                (meshes.add(Mesh::from(bevy::math::primitives::Capsule3d::new(1.0, 4.0))),
                 Vec3::ONE, 0.0)
            }
            _ => {
                // Default: sphere, ~3 unit base
                (meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(1.5))),
                 Vec3::ONE, 0.0)
            }
        };

        let mat = bubble_materials.add(crate::bubble::BubbleMaterial {
            time: 0.0,
            tint_strength: 0.85,
            ripple_pattern,
            ripple_strength,
            base_color: base_col,
            edge_color: edge_col,
        });
        let entity = commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::from_translation(pos + Vec3::Y * y_offset).with_scale(scale),
            Building, Owner(owner),
            Health { current: 800, max: 800 },
            NetworkNode { network_flags: flag, level: 1 },
            NetworkConnections::default(),
        )).id();

        // Role-specific components
        if flag & NET_SWARM != 0 {
            commands.entity(entity).insert(SwarmSpawner { target: enemy_pos, rate: NODE_SWARM_RATE });
        }
        if flag & NET_MILITARY != 0 {
            commands.entity(entity).insert(UnitAttacker {
                range: AUTO_TURRET_RANGE, damage: AUTO_TURRET_DAMAGE,
                cooldown: AUTO_TURRET_COOLDOWN, timer: 0, target: None,
            });
        }
        if flag & NET_FACTORY != 0 {
            commands.entity(entity).insert(FactoryTimer { timer: FACTORY_COOLDOWN_TICKS / 2, spawn_count: 0 });
        }
        spawn_health_bar(commands, entity, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 2.0);
        return entity;
    }

    // Hunger buildings: worm swarm — tube meshes that weave around each other
    if owner == 1 {
        let seed = pos.x * 7.3 + pos.z * 13.1 + flag as f32 * 3.7;

        let entity = commands.spawn((
            Transform::from_translation(pos),
            Visibility::Visible,
            Building, Owner(owner),
            Health { current: 800, max: 800 },
            NetworkNode { network_flags: flag, level: 1 },
            NetworkConnections::default(),
        )).id();

        let mat = hunger_materials.add(crate::hunger_mat::HungerMaterial {
            time: 0.0,
            base_color: LinearRgba::new(r, g, b, 1.0),
            seed,
        });

        spawn_hunger_bulge(commands, meshes, &mat, entity, seed, 1.8, 10);

        if flag & NET_SWARM != 0 {
            commands.entity(entity).insert(SwarmSpawner { target: enemy_pos, rate: NODE_SWARM_RATE });
        }
        if flag & NET_MILITARY != 0 {
            commands.entity(entity).insert(UnitAttacker {
                range: AUTO_TURRET_RANGE, damage: AUTO_TURRET_DAMAGE,
                cooldown: AUTO_TURRET_COOLDOWN, timer: 0, target: None,
            });
        }
        if flag & NET_FACTORY != 0 {
            commands.entity(entity).insert(FactoryTimer { timer: FACTORY_COOLDOWN_TICKS / 2, spawn_count: 0 });
        }
        spawn_health_bar(commands, entity, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 2.0);
        return entity;
    }

    // Proof mining: no polyhedron — custom ring/frame visual instead
    if owner == 0 && flag == NET_MINING {
        let entity = commands.spawn((
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(-grid_angle)),
            Visibility::Visible,
            Building, Owner(owner),
            Health { current: 800, max: 800 },
            NetworkNode { network_flags: flag, level: 1 },
            NetworkConnections::default(),
            NeedsGridDisplacement,
        )).id();

        let (cr, cg, cb) = FACTION_COLORS[0];
        let edge_mat = edge_materials.add(crate::proof_edge::ProofEdgeMaterial {
            time: 0.0,
            base_color: LinearRgba::new(cr, cg, cb, 1.0),
        });
        let thin_beam = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.15, 0.15, 1.0)));

        // Galaxy center offset from building position (in local space since building is rotated)
        let gc = galaxy_center.unwrap_or(pos);
        let gc_offset = Quat::from_rotation_y(grid_angle) * (gc - pos); // undo building rotation

        // Inner ring radius scales with galaxy size (approximate from distance to galaxy center)
        // Resource patches have galaxy_size = 16 + richness*0.6, but we don't have richness here.
        // Use a reasonable default that looks good with typical galaxies.
        let inner_radius = 1.0;
        let outer_radius = 0.5;
        let ring_segments = 16;

        let ring_rotations = [
            Quat::IDENTITY,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ];

        // 6 intersection points for 3 orthogonal circles (the axis-aligned points)
        let intersection_dirs: [Vec3; 6] = [
            Vec3::X, Vec3::NEG_X,
            Vec3::Y, Vec3::NEG_Y,
            Vec3::Z, Vec3::NEG_Z,
        ];

        // Helper: spawn a tri-circle at a given center (local space) with given radius
        let spawn_tri_rings = |commands: &mut Commands, center: Vec3, radius: f32, entity: Entity| {
            for ring_rot in ring_rotations {
                for seg in 0..ring_segments {
                    let a0 = std::f32::consts::TAU * seg as f32 / ring_segments as f32;
                    let a1 = std::f32::consts::TAU * (seg + 1) as f32 / ring_segments as f32;
                    let p0 = center + ring_rot * Vec3::new(a0.cos() * radius, 0.0, a0.sin() * radius);
                    let p1 = center + ring_rot * Vec3::new(a1.cos() * radius, 0.0, a1.sin() * radius);
                    let mid = (p0 + p1) * 0.5;
                    let diff = p1 - p0;
                    let len = diff.length();
                    let dir = diff / len;
                    let child = commands.spawn((
                        Mesh3d(thin_beam.clone()),
                        MeshMaterial3d(edge_mat.clone()),
                        Transform::from_translation(mid)
                            .looking_to(dir, if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                            .with_scale(Vec3::new(1.0, 1.0, len)),
                        ProofEdgeRing,
                    )).id();
                    commands.entity(entity).add_children(&[child]);
                }
            }
        };

        // Inner tri-circle: centered on galaxy center, larger radius
        spawn_tri_rings(commands, gc_offset, inner_radius, entity);

        // Outer tri-circle: centered on building center (0,0,0 in local space)
        spawn_tri_rings(commands, Vec3::ZERO, outer_radius, entity);

        // Connecting beams between corresponding intersection points
        for &dir in &intersection_dirs {
            let inner_pt = gc_offset + dir * inner_radius;
            let outer_pt = dir * outer_radius;
            let mid = (inner_pt + outer_pt) * 0.5;
            let diff = outer_pt - inner_pt;
            let len = diff.length();
            if len < 0.01 { continue; }
            let beam_dir = diff / len;
            let child = commands.spawn((
                Mesh3d(thin_beam.clone()),
                MeshMaterial3d(edge_mat.clone()),
                Transform::from_translation(mid)
                    .looking_to(beam_dir, if beam_dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                    .with_scale(Vec3::new(1.0, 1.0, len)),
                ProofEdgeRing,
            )).id();
            commands.entity(entity).add_children(&[child]);
        }

        // Square frame (4 units wide) on the ground plane
        let half = 2.0;
        let frame_y = 0.1;
        let corners = [
            Vec3::new(-half, frame_y, -half),
            Vec3::new( half, frame_y, -half),
            Vec3::new( half, frame_y,  half),
            Vec3::new(-half, frame_y,  half),
        ];
        for i in 0..4 {
            let a = corners[i];
            let b = corners[(i + 1) % 4];
            let mid = (a + b) * 0.5;
            let diff = b - a;
            let len = diff.length();
            let dir = diff / len;
            let child = commands.spawn((
                Mesh3d(thin_beam.clone()),
                MeshMaterial3d(edge_mat.clone()),
                Transform::from_translation(mid)
                    .looking_to(dir, if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                    .with_scale(Vec3::new(1.0, 1.0, len)),
                ProofEdgeRing,
            )).id();
            commands.entity(entity).add_children(&[child]);
        }

        // Beams from each corner of the square to the nearest point on the horizontal circle (outer)
        for corner in corners {
            let dir_to_center = Vec2::new(-corner.x, -corner.z).normalize();
            let ring_point = Vec3::new(
                dir_to_center.x * outer_radius,
                0.0,
                dir_to_center.y * outer_radius,
            );
            let mid = (corner + ring_point) * 0.5;
            let diff = ring_point - corner;
            let len = diff.length();
            if len < 0.01 { continue; }
            let dir = diff / len;
            let child = commands.spawn((
                Mesh3d(thin_beam.clone()),
                MeshMaterial3d(edge_mat.clone()),
                Transform::from_translation(mid)
                    .looking_to(dir, if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                    .with_scale(Vec3::new(1.0, 1.0, len)),
                ProofEdgeRing,
            )).id();
            commands.entity(entity).add_children(&[child]);
        }

        if flag & NET_SWARM != 0 {
            commands.entity(entity).insert(SwarmSpawner { target: enemy_pos, rate: NODE_SWARM_RATE });
        }
        spawn_health_bar(commands, entity, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 2.0);
        return entity;
    }

    // Proof (non-mining) / other: polyhedra with standard material
    let mesh = if owner == 0 {
        let poly = crate::polyhedra::shape_for_flag(flag);
        meshes.add(poly.to_mesh(4.0))
    } else {
        meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(2.5)))
    };

    let mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(r * 0.3, g * 0.3, b * 0.3),
        emissive: LinearRgba::new(r, g, b, 1.0) * 10.0,
        perceptual_roughness: 0.6,
        metallic: 0.3,
        ..default()
    });

    let transform = if owner == 0 {
        Transform::from_translation(pos)
            .with_rotation(Quat::from_rotation_y(-grid_angle))
    } else {
        Transform::from_translation(pos)
    };

    let mut entity_cmds = commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        transform,
        Building, Owner(owner),
        Health { current: 800, max: 800 },
        NetworkNode { network_flags: flag, level: 1 },
        NetworkConnections::default(),
    ));
    // Proof buildings displace grid drones
    if owner == 0 {
        entity_cmds.insert(NeedsGridDisplacement);
    }
    let entity = entity_cmds.id();

    // Add role-specific components
    if flag & NET_SWARM != 0 {
        commands.entity(entity).insert(SwarmSpawner { target: enemy_pos, rate: NODE_SWARM_RATE });
    }
    if flag & NET_MILITARY != 0 {
        commands.entity(entity).insert(UnitAttacker {
            range: AUTO_TURRET_RANGE, damage: AUTO_TURRET_DAMAGE,
            cooldown: AUTO_TURRET_COOLDOWN, timer: 0, target: None,
        });
    }
    if flag & NET_FACTORY != 0 {
        commands.entity(entity).insert(FactoryTimer { timer: FACTORY_COOLDOWN_TICKS / 2, spawn_count: 0 });
    }

    spawn_health_bar(commands, entity, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 2.0);

    // Proof buildings: edge beams with traveling pulses
    if owner == 0 {
        let (cr, cg, cb) = FACTION_COLORS[0];
        let poly = crate::polyhedra::shape_for_flag(flag);
        let beam_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.4, 0.4, 1.0)));
        let edge_mat = edge_materials.add(crate::proof_edge::ProofEdgeMaterial {
            time: 0.0,
            base_color: LinearRgba::new(cr, cg, cb, 1.0),
        });
        for &(va, vb) in &poly.edges {
            let a = poly.verts[va] * 4.0;
            let b = poly.verts[vb] * 4.0;
            let mid = (a + b) * 0.5;
            let diff = b - a;
            let len = diff.length();
            let dir = diff / len;
            let child = commands.spawn((
                Mesh3d(beam_mesh.clone()),
                MeshMaterial3d(edge_mat.clone()),
                Transform::from_translation(mid)
                    .looking_to(dir, if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                    .with_scale(Vec3::new(1.0, 1.0, len)),
                ProofEdgeRing,
            )).id();
            commands.entity(entity).add_children(&[child]);
        }

    }

    entity
}

pub(crate) fn build_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &Transform), With<Camera3d>>,
    active: Res<ActivePlayer>,
    mut build_mode: ResMut<BuildMode>,
    bases: Query<(Entity, &Transform, &Owner, &HomeBase)>,
    buildings: Query<(Entity, &Transform, &Owner), With<Building>>,
    buf: Res<SwarmBuffer>,
    resource_patches: Query<&Transform, With<ResourcePatch>>,
    selected_q: Query<Entity, (With<Selected>, With<HomeBase>)>,
    proof_grid: Res<ProofGridTransform>,
    mut input_buf: ResMut<InputBuffer>,
) {
    let home_selected = !selected_q.is_empty();

    // Esc: cancel build mode
    if keys.just_pressed(KeyCode::Escape) {
        build_mode.active = false;
    }

    // U: toggle unlock mode (no selection required)
    if keys.just_pressed(KeyCode::KeyU) {
        build_mode.unlock_mode = !build_mode.unlock_mode;
        if build_mode.unlock_mode { build_mode.active = false; }
    }

    // In unlock mode: 1-6 picks which network to unlock
    if build_mode.unlock_mode && home_selected {
        let unlock_keys = [
            (KeyCode::Digit1, 0usize),
            (KeyCode::Digit2, 1),
            (KeyCode::Digit3, 2),
            (KeyCode::Digit4, 3),
            (KeyCode::Digit5, 4),
            (KeyCode::Digit6, 5),
        ];

        let unlocks = faction_unlock(active.team);
        for (key, idx) in unlock_keys {
            if keys.just_pressed(key) && idx < unlocks.len() {
                let (flag, _cost) = unlocks[idx];
                // Check if already unlocked
                let already = bases.iter()
                    .find(|(_, _, o, _)| o.0 == active.team)
                    .map(|(_, _, _, h)| h.unlocked_networks & flag != 0)
                    .unwrap_or(true);
                if already { continue; }

                // Always route through input buffer
                input_buf.pending_commands.push(GameCommand::UnlockNetwork { flag });
                build_mode.unlock_mode = false;
                break;
            }
        }

        if keys.just_pressed(KeyCode::Escape) {
            build_mode.unlock_mode = false;
        }
    }

    // B: toggle build mode (no selection required)
    if keys.just_pressed(KeyCode::KeyB) {
        build_mode.active = !build_mode.active;
        if build_mode.active && build_mode.selected_flag == 0 {
            build_mode.selected_flag = NET_BUILD;
        }
    }

    if !build_mode.active { return; }

    // Number keys select node type (only unlocked types)
    let key_map = [
        (KeyCode::Digit1, NET_BUILD),
        (KeyCode::Digit2, NET_RESEARCH),
        (KeyCode::Digit3, NET_SWARM),
        (KeyCode::Digit4, NET_MINING),
        (KeyCode::Digit5, NET_MILITARY),
        (KeyCode::Digit6, NET_DEFENSE),
        (KeyCode::Digit7, NET_FACTORY),
    ];

    let unlocked = bases.iter()
        .find(|(_, _, o, _)| o.0 == active.team)
        .map(|(_, _, _, h)| h.unlocked_networks)
        .unwrap_or(0);

    for (key, flag) in key_map {
        if keys.just_pressed(key) && unlocked & flag != 0 {
            build_mode.selected_flag = flag;
        }
    }

    // Left-click: place node
    if !mouse_buttons.just_pressed(MouseButton::Left) { return; }
    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, cam_transform)) = camera_q.get_single() else { return };
    let Some(cursor_pos) = window.cursor_position() else { return };
    let Some(ground_pos) = ray_ground_intersect(cam_transform, camera, cursor_pos, window) else {
        return;
    };

    // Check resources
    let has_resources = bases.iter()
        .find(|(_, _, o, _)| o.0 == active.team)
        .map(|(_, _, _, h)| h.resources >= NODE_COST)
        .unwrap_or(false);
    if !has_resources { return; }

    // Check placement validity
    {
        // Must be inside circular map
        if ground_pos.xz().length() > MAP_RADIUS { return; }

        // Must be within connect range of an existing friendly building
        let connect_sq = NETWORK_CONNECT_RANGE * NETWORK_CONNECT_RANGE;
        let in_range = buildings.iter().any(|(_, tf, o)| {
            o.0 == active.team
                && (tf.translation - ground_pos).xz().length_squared() < connect_sq
        });
        if !in_range { return; }

        // Must not overlap any existing building (minimum 5 unit gap)
        let min_gap_sq = 5.0 * 5.0;
        let overlaps = buildings.iter().any(|(_, tf, _)| {
            (tf.translation - ground_pos).xz().length_squared() < min_gap_sq
        });
        if overlaps { return; }

        // Proof: must have grid drones at the target location
        if active.team == 0 {
            let snap = proof_grid.snap_to_intersection(Vec2::new(ground_pos.x, ground_pos.z));
            let target_node = proof_grid.snap_to_node(snap);
            let has_grid = buf.particles.iter().any(|p| {
                if p.owner != 0 { return false; }
                if let Some(node) = p.grid_node {
                    (node.0 - target_node.0).abs() <= 2 && (node.1 - target_node.1).abs() <= 2
                } else {
                    false
                }
            });
            if !has_grid { return; }
        }

        // Mining nodes must be placed near a resource patch (galaxy center)
        if build_mode.selected_flag == NET_MINING && active.team == 0 {
            let near_patch = resource_patches.iter().any(|patch_tf| {
                (patch_tf.translation - ground_pos).xz().length_squared() < 10.0 * 10.0
            });
            if !near_patch { return; }
        }
    }

    let flag = build_mode.selected_flag;

    // Proof: snap to rotated grid intersections
    let pos = if active.team == 0 {
        let snapped = proof_grid.snap_to_intersection(Vec2::new(ground_pos.x, ground_pos.z));
        Vec3::new(snapped.x, 0.0, snapped.y)
    } else {
        Vec3::new(ground_pos.x, 0.0, ground_pos.z)
    };

    // Always route through input buffer (even offline) — apply_remote_inputs handles spawn
    input_buf.pending_commands.push(GameCommand::PlaceNode {
        x: pos.x,
        z: pos.z,
        network_flag: flag,
    });
}

/// Show a wireframe preview of the building and connection line while in build mode.
pub(crate) fn build_preview_system(
    mut commands: Commands,
    build_mode: Res<BuildMode>,
    active: Res<ActivePlayer>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &Transform), With<Camera3d>>,
    proof_grid: Res<ProofGridTransform>,
    buildings: Query<(Entity, &Transform, &Owner), With<Building>>,
    existing_preview: Query<Entity, With<BuildPreview>>,
    existing_conn: Query<Entity, With<BuildPreviewConnection>>,
    constructions: Query<&BuildingConstruction>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Clean up old preview
    for e in existing_preview.iter() { commands.entity(e).despawn_recursive(); }
    for e in existing_conn.iter() { commands.entity(e).despawn(); }

    // Show red wireframe for buildings under construction
    for construction in constructions.iter() {
        if construction.owner != 0 { continue; }
        if construction.phase == ConstructionPhase::Done { continue; }
        spawn_poly_wireframe(&mut commands, &mut meshes, &mut materials,
            construction.target_pos, Color::linear_rgb(0.8, 0.1, 0.1), 0.3, construction.flag, proof_grid.angle);
    }

    if !build_mode.active || active.team != 0 { return; }

    // Raycast to ground
    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, cam_transform)) = camera_q.get_single() else { return };
    let Some(cursor_pos) = window.cursor_position() else { return };
    let Some(ground_pos) = ray_ground_intersect(cam_transform, camera, cursor_pos, window) else { return };

    // Snap to grid
    let snapped = proof_grid.snap_to_intersection(Vec2::new(ground_pos.x, ground_pos.z));
    let pos = Vec3::new(snapped.x, 0.5, snapped.y);

    // Grey wireframe preview
    spawn_poly_wireframe(&mut commands, &mut meshes, &mut materials,
        pos, Color::linear_rgb(0.3, 0.3, 0.3), 0.4, build_mode.selected_flag, proof_grid.angle);

    // Connection line to nearest friendly building
    let connect_sq = NETWORK_CONNECT_RANGE * NETWORK_CONNECT_RANGE;
    let nearest = buildings.iter()
        .filter(|(_, tf, o)| o.0 == active.team && (tf.translation - pos).xz().length_squared() < connect_sq)
        .min_by(|(_, a, _), (_, b, _)| {
            let da = (a.translation - pos).xz().length_squared();
            let db = (b.translation - pos).xz().length_squared();
            da.partial_cmp(&db).unwrap()
        });

    if let Some((_, tf, _)) = nearest {
        let a = pos;
        let b = tf.translation;

        let conn_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.05, 0.05, 1.0)));
        let conn_mat = materials.add(StandardMaterial {
            base_color: Color::linear_rgba(0.3, 0.3, 0.3, 0.4),
            emissive: LinearRgba::new(0.2, 0.5, 0.7, 1.0) * 2.0,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });

        // Proof: route preview along grid lines (L-shaped) — same path beams will use
        let preview_segs = proof_grid.grid_l_path(b, a);

        for (sa, sb) in preview_segs {
            let mid = (sa + sb) * 0.5;
            let diff = sb - sa;
            let len = diff.length().max(0.01);
            let dir = diff / len;
            commands.spawn((
                Mesh3d(conn_mesh.clone()),
                MeshMaterial3d(conn_mat.clone()),
                Transform::from_translation(mid)
                    .looking_to(dir, if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                    .with_scale(Vec3::new(1.0, 1.0, len)),
                BuildPreviewConnection,
            ));
        }
    }
}

fn spawn_poly_wireframe(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    pos: Vec3,
    color: Color,
    alpha: f32,
    flag: u8,
    grid_angle: f32,
) {
    let poly = crate::polyhedra::shape_for_flag(flag);
    let radius = 4.0;

    let beam_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.06, 0.06, 1.0)));
    let arr = color.to_linear().to_f32_array_no_alpha();
    let (cr, cg, cb) = (arr[0], arr[1], arr[2]);
    let mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(cr, cg, cb, alpha),
        emissive: LinearRgba::new(cr, cg, cb, 1.0) * 3.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    let parent = commands.spawn((
        Transform::from_translation(pos)
            .with_rotation(Quat::from_rotation_y(-grid_angle)),
        Visibility::Visible,
        BuildPreview,
    )).id();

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
        )).id();
        commands.entity(parent).add_children(&[child]);
    }
}

pub(crate) fn selection_info_system(
    selected_q: Query<(
        &Health,
        &Owner,
        Option<&HomeBase>,
        Option<&NetworkNode>,
        Option<&SwarmSpawner>,
        Option<&SwarmClearer>,
        Option<&UnitAttacker>,
        Option<&LineSweeper>,
        Option<&Building>,
    ), With<Selected>>,
    active: Res<ActivePlayer>,
    build_mode: Res<BuildMode>,
    mut info_q: Query<&mut Text, With<SelectionInfoText>>,
) {
    let Ok(mut text) = info_q.get_single_mut() else { return };
    let faction = active.team;

    // === UNLOCK MODE ===
    if build_mode.unlock_mode {
        let unlocks = faction_unlock(faction);
        let unlocked = selected_q.get_single()
            .ok()
            .and_then(|(_, _, home, _, _, _, _, _, _)| home)
            .map(|h| h.unlocked_networks)
            .unwrap_or(0);
        let mut lines = String::from("UNLOCK NETWORK\n");
        for (i, &(flag, cost)) in unlocks.iter().enumerate() {
            let name = net_flag_name(flag, faction);
            if unlocked & flag != 0 {
                lines += &format!("\n  [{}] {} (unlocked)", i + 1, name);
            } else {
                lines += &format!("\n  [{}] {} — {:.0} res", i + 1, name, cost);
            }
        }
        lines += "\n\n[Esc] Cancel";
        **text = lines;
        return;
    }

    // === BUILD MODE ===
    if build_mode.active {
        let unlocked = selected_q.get_single()
            .ok()
            .and_then(|(_, _, home, _, _, _, _, _, _)| home)
            .map(|h| h.unlocked_networks)
            .unwrap_or(0);
        let mut lines = format!("BUILD NODE — Cost: {:.0}\n", NODE_COST);
        let flags = [NET_BUILD, NET_RESEARCH, NET_SWARM, NET_MINING, NET_MILITARY, NET_DEFENSE, NET_FACTORY];
        for (i, &flag) in flags.iter().enumerate() {
            let name = net_flag_name(flag, faction);
            if unlocked & flag != 0 {
                let marker = if build_mode.selected_flag == flag { " <" } else { "" };
                lines += &format!("\n  [{}] {}{}", i + 1, name, marker);
            }
        }
        lines += "\n\n[Click] Place | [Esc] Cancel";
        **text = lines;
        return;
    }

    // === SELECTION INFO ===
    let Ok((health, owner, home, network_node, spawner, clearer, attacker, linesweep, building)) =
        selected_q.get_single()
    else {
        **text = String::new();
        return;
    };

    let team_name = match owner.0 {
        0 => "Proof",
        1 => "Hunger",
        _ => "Whisper",
    };

    // Network node or home base with stats
    if let Some(c) = network_node {
        let name = net_flag_name(c.network_flags, owner.0);
        let mut info = format!("[{}] {} Node\nHP: {}/{}", team_name, name, health.current, health.max);

        // Swarm/Drone/Hive output
        if let Some(sp) = spawner {
            let rate = sp.rate as f32 * SIM_HZ as f32;
            info += &format!("\nOutput: {:.0} drones/s", rate);
        }
        // Turret stats
        if let Some(att) = attacker {
            let dps = att.damage as f32 * SIM_HZ as f32 / att.cooldown.max(1) as f32;
            info += &format!("\nDPS: {:.1} | Range: {:.0}", dps, att.range);
        }
        // Mining: show income contribution
        if c.network_flags & NET_MINING != 0 {
            info += "\nGenerates resource income";
        }
        // Field/Defense
        if c.network_flags & NET_DEFENSE != 0 {
            info += "\nProvides area defense";
        }
        if c.network_flags & NET_SWARM != 0 && owner.0 == 2 {
            info += "\nPumps field HP";
        }
        // Factory
        if c.network_flags & NET_FACTORY != 0 {
            info += "\nProduces combat units";
        }
        // Research
        if c.network_flags & NET_RESEARCH != 0 {
            info += "\nBoosts research speed";
        }

        **text = info;
        return;
    }

    // Home base
    if let Some(h) = home {
        let mut info = format!("[{}] Home Base\nHP: {}/{}\nResources: {:.0}",
            team_name, health.current, health.max, h.resources);

        if let Some(sp) = spawner {
            let rate = sp.rate as f32 * SIM_HZ as f32;
            let label = if owner.0 == 2 { "Field output" } else { "Drone output" };
            info += &format!("\n{}: {:.0}/s", label, rate);
        }

        let unlocked_count = (0..7).filter(|i| h.unlocked_networks & (1 << i) != 0).count();
        info += &format!("\nNetworks: {}/7", unlocked_count);

        **text = info;
        return;
    }

    // Unit
    let unit_name = if home.is_some() {
        "Home Base"
    } else if spawner.is_some() {
        "Spawner"
    } else if clearer.is_some() {
        "Sweeper"
    } else if attacker.is_some() {
        "Striker"
    } else if linesweep.is_some() {
        "Line Sweeper"
    } else if building.is_some() {
        "Building"
    } else {
        "Unit"
    };

    let mut info = format!("[{}] {}\nHP: {}/{}", team_name, unit_name, health.current, health.max);

    if let Some(home) = home {
        info += &format!("\nRes: {:.0} | Research: {:.0}", home.resources, home.research_progress);

        // Unlocked networks list
        let unlocks = faction_unlock(owner.0);
        let mut unlocked_names: Vec<&str> = Vec::new();
        for &(flag, _) in unlocks {
            if home.unlocked_networks & flag != 0 {
                unlocked_names.push(net_flag_name(flag, owner.0));
            }
        }
        if !unlocked_names.is_empty() {
            info += &format!("\nNetworks: {}", unlocked_names.join(", "));
        }

        // Action keys
        info += "\n";
        let locked_count = unlocks.iter().filter(|&&(f, _)| home.unlocked_networks & f == 0).count();
        if locked_count > 0 {
            info += &format!("\n[U] Unlock Network ({} available)", locked_count);
        }
        info += "\n[B] Build Node";
    }

    if let Some(a) = attacker {
        info += &format!("\nDmg: {} | Range: {:.0}", a.damage, a.range);
    }

    **text = info;
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Network systems (FixedUpdate)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Auto-connect newly placed nodes to their nearest friendly building.
/// Runs once per node (only if links are empty = just spawned).
pub(crate) fn auto_connect_nodes(
    mut nodes: Query<(Entity, &Transform, &Owner, &mut NetworkConnections), With<NetworkNode>>,
    all_buildings: Query<(Entity, &Transform, &Owner, &Health), With<Building>>,
) {
    let connect_sq = NETWORK_CONNECT_RANGE * NETWORK_CONNECT_RANGE;

    for (node_e, node_tf, node_owner, mut conn) in nodes.iter_mut() {
        if !conn.links.is_empty() { continue; } // already connected

        // Find nearest alive friendly building within range
        let nearest = all_buildings.iter()
            .filter(|(e, _, o, h)| *e != node_e && o.0 == node_owner.0 && h.current > 0)
            .filter(|(_, tf, _, _)| (tf.translation - node_tf.translation).xz().length_squared() < connect_sq)
            .min_by(|(_, tf_a, _, _), (_, tf_b, _, _)| {
                let da = (tf_a.translation - node_tf.translation).xz().length_squared();
                let db = (tf_b.translation - node_tf.translation).xz().length_squared();
                da.partial_cmp(&db).unwrap()
            })
            .map(|(e, _, _, _)| e);

        if let Some(parent) = nearest {
            conn.links.push(parent);
        }
    }
}

pub(crate) fn network_connectivity_system(
    mut net_state: ResMut<NetworkState>,
    home_bases: Query<(Entity, &Transform, &Owner, &HomeBase, &Health)>,
    nodes_q: Query<(Entity, &Transform, &Owner, &NetworkNode, &Health, &NetworkConnections)>,
) {
    net_state.beam_pairs.clear();
    net_state.combo_map.clear();
    net_state.team_combo_flags = [0; 3];

    let overlap_sq = NODE_OVERLAP_RANGE * NODE_OVERLAP_RANGE;

    for (base_entity, base_tf, base_owner, home, base_health) in home_bases.iter() {
        if base_health.current <= 0 { continue; }
        let base_pos = base_tf.translation;
        net_state.combo_map.insert(base_entity, home.unlocked_networks);
        let team = base_owner.0 as usize;
        if team < 3 {
            net_state.team_combo_flags[team] |= home.unlocked_networks;
        }

        // Collect alive nodes for this team with their fixed connections
        let owned: Vec<(Entity, Vec3, u8, Vec<Entity>)> = nodes_q.iter()
            .filter(|(_, _, o, _, h, _)| o.0 == base_owner.0 && h.current > 0)
            .map(|(e, t, _, c, _, conn)| (e, t.translation, c.network_flags, conn.links.clone()))
            .collect();

        // Walk fixed connections from home base (BFS using stored links, not distance)
        let mut connected: Vec<(Entity, Vec3, u8)> = Vec::new();
        let mut visited: HashSet<Entity> = HashSet::new();
        visited.insert(base_entity);

        // Find nodes directly linked to home base
        let mut frontier: Vec<Entity> = Vec::new();
        for &(e, _, _, ref links) in &owned {
            if links.contains(&base_entity) {
                frontier.push(e);
            }
        }

        while let Some(front_e) = frontier.pop() {
            if visited.contains(&front_e) { continue; }
            visited.insert(front_e);

            let Some(&(_, pos, flags, ref links)) = owned.iter().find(|(e, _, _, _)| *e == front_e) else { continue };
            connected.push((front_e, pos, flags));

            // Generate beam for this connection
            // Find the parent this node connects to (the entity in its links that's already visited)
            for &link_target in links {
                if visited.contains(&link_target) {
                    let parent_pos = if link_target == base_entity {
                        base_pos
                    } else {
                        owned.iter().find(|(e, _, _, _)| *e == link_target)
                            .map(|(_, p, _, _)| *p)
                            .unwrap_or(base_pos)
                    };
                    let parent_flags = if link_target == base_entity {
                        home.unlocked_networks
                    } else {
                        owned.iter().find(|(e, _, _, _)| *e == link_target)
                            .map(|(_, _, f, _)| *f)
                            .unwrap_or(0)
                    };
                    net_state.beam_pairs.push((parent_pos, pos, base_owner.0, parent_flags, flags));
                    break;
                }
            }

            // Add this node's children (nodes that link to it) to frontier
            for &(e2, _, _, ref links2) in &owned {
                if !visited.contains(&e2) && links2.contains(&front_e) {
                    frontier.push(e2);
                }
            }
        }

        // Compute effective flags per node (union of overlapping neighbors)
        for i in 0..connected.len() {
            let (e, pos, flags) = connected[i];
            let mut effective = flags;
            for (j, &(_, pos2, flags2)) in connected.iter().enumerate() {
                if i == j { continue; }
                if (pos - pos2).length_squared() < overlap_sq {
                    effective |= flags2;
                }
            }
            net_state.combo_map.insert(e, effective);
            if team < 3 {
                net_state.team_combo_flags[team] |= effective;
            }
        }
    }
}

pub(crate) fn mining_system(
    net_state: Res<NetworkState>,
    nodes_q: Query<(Entity, &Transform, &Owner, &NetworkNode, &Health)>,
    mut patches: Query<(&Transform, &mut ResourcePatch)>,
    mut bases: Query<(&Owner, &mut HomeBase)>,
) {
    let range_sq = NODE_OVERLAP_RANGE * NODE_OVERLAP_RANGE;

    for (entity, c_tf, c_owner, _node, health) in nodes_q.iter() {
        if health.current <= 0 { continue; }
        let Some(&effective) = net_state.combo_map.get(&entity) else { continue };
        if effective & NET_MINING == 0 { continue; }

        let mut yield_mult = if effective & NET_RESEARCH != 0 { 2.0 } else { 1.0 };
        // DEFENSE + MINING → 1.5x mining speed
        if effective & NET_DEFENSE != 0 && effective & NET_MINING != 0 {
            yield_mult *= 1.5;
        }
        // MILITARY + MINING → 1.5x mining yield (military protection)
        if effective & NET_MILITARY != 0 && effective & NET_MINING != 0 {
            yield_mult *= 1.5;
        }
        let c_pos = c_tf.translation;

        for (p_tf, mut patch) in patches.iter_mut() {
            if patch.remaining <= 0.0 { continue; }
            if (p_tf.translation - c_pos).length_squared() < range_sq {
                let extract = (MINING_RATE * yield_mult).min(patch.remaining);
                patch.remaining -= extract;
                for (base_owner, mut home) in bases.iter_mut() {
                    if base_owner.0 == c_owner.0 {
                        home.resources += extract;
                    }
                }
                break;
            }
        }
    }
}

pub(crate) fn track_resources_system(
    bases: Query<(&Owner, &HomeBase)>,
    mut tracker: ResMut<ResourceTracker>,
) {
    for (owner, home) in bases.iter() {
        let t = owner.0 as usize;
        if t >= 3 { continue; }
        let delta = home.resources - tracker.last_resources[t];
        tracker.income_rate[t] = tracker.income_rate[t] * 0.95 + delta * SIM_HZ as f32 * 0.05;
        tracker.last_resources[t] = home.resources;
    }
}

pub(crate) fn research_system(
    net_state: Res<NetworkState>,
    nodes_q: Query<(Entity, &Owner, &NetworkNode, &Health)>,
    mut bases: Query<(&Owner, &mut HomeBase)>,
) {
    // Count research nodes per team
    let mut research_count: [u32; 4] = [0; 4];
    for (entity, c_owner, _node, health) in nodes_q.iter() {
        if health.current <= 0 { continue; }
        let Some(&effective) = net_state.combo_map.get(&entity) else { continue };
        if effective & NET_RESEARCH == 0 { continue; }
        let team = c_owner.0 as usize;
        if team < research_count.len() {
            research_count[team] += 1;
        }
    }

    // Apply research with compound multiplier: 1.0 * 1.2^(count-1)
    for (base_owner, mut home) in bases.iter_mut() {
        let team = base_owner.0 as usize;
        if team >= research_count.len() { continue; }
        let count = research_count[team];
        if count == 0 { continue; }
        let multiplier = 1.2_f32.powi(count as i32 - 1);
        home.research_progress += RESEARCH_RATE * count as f32 * multiplier;
    }
}

pub(crate) fn factory_system(
    mut commands: Commands,
    net_state: Res<NetworkState>,
    assets: Res<FactoryAssets>,
    hbar: Res<HealthBarMeshes>,
    mut factories: Query<(Entity, &Transform, &Owner, &mut FactoryTimer, &Health), With<NetworkNode>>,
    bases: Query<(&Transform, &Owner, &HomeBase)>,
) {
    for (entity, tf, owner, mut timer, health) in factories.iter_mut() {
        if health.current <= 0 { continue; }
        let Some(&effective) = net_state.combo_map.get(&entity) else { continue };
        if effective & NET_FACTORY == 0 { continue; }

        if timer.timer > 0 {
            timer.timer -= 1;
            continue;
        }
        // Factory cooldown combos (multiplicative)
        let mut cooldown = FACTORY_COOLDOWN_TICKS;
        // FACTORY + SWARM → 25% faster production
        if effective & NET_SWARM != 0 { cooldown = cooldown * 3 / 4; }
        // FACTORY + MINING → 15% faster production
        if effective & NET_MINING != 0 { cooldown = cooldown * 85 / 100; }
        timer.timer = cooldown;

        // Check tech tier from home base's research progress
        let research = bases.iter()
            .find(|(_, o, _)| o.0 == owner.0)
            .map(|(_, _, hb)| hb.research_progress)
            .unwrap_or(0.0);

        let mut available: Vec<u8> = Vec::new();
        if research >= TECH_TIER_1 { available.push(0); } // Spawner
        if research >= TECH_TIER_2 { available.push(1); } // Sweeper
        if research >= TECH_TIER_3 { available.push(2); } // Striker
        if research >= TECH_TIER_4 { available.push(3); } // LineSweeper
        if available.is_empty() { continue; }

        let unit_kind = available[timer.spawn_count as usize % available.len()];
        timer.spawn_count += 1;

        let pos = tf.translation + Vec3::new(0.0, -3.0, -3.0);
        let mat = match owner.0 {
            0 => assets.player_mat.clone(),
            1 => assets.enemy_mat.clone(),
            _ => assets.whisper_mat.clone(),
        };

        let enemy_pos = bases.iter()
            .find(|(_, o, _)| o.0 != owner.0)
            .map(|(t, _, _)| t.translation)
            .unwrap_or(Vec3::ZERO);

        let hp_bonus = if effective & NET_RESEARCH != 0 { 30 } else { 0 };
        // FACTORY + RESEARCH → factory units also get +2 speed
        let speed_bonus: f32 = if effective & NET_RESEARCH != 0 { 2.0 } else { 0.0 };
        // MILITARY + FACTORY → +30% damage on factory units
        let military_dmg_mult: f32 = if effective & NET_MILITARY != 0 { 1.3 } else { 1.0 };
        // FACTORY + DEFENSE → all factory units get shields
        let defense_shields = effective & NET_DEFENSE != 0;

        // Faction-specific stat multipliers per unit kind
        // (hp_mult, speed_mult, dmg_mult, range_mult, rate_mult)
        let (hp_mult, speed_mult, dmg_mult, range_mult, rate_mult): (f32, f32, f32, f32, f32) = match (owner.0, unit_kind) {
            // The Proof (owner 0) — precise, durable
            (0, 0) => (1.2, 0.8, 1.0, 1.0, 1.0),  // Spawner: +20% HP, -20% speed
            (0, 1) => (1.0, 1.0, 1.0, 1.3, 1.0),  // Sweeper: +30% sweep range
            (0, 2) => (1.0, 1.0, 0.9, 1.2, 1.0),  // Striker: +20% range, -10% damage
            (0, _) => (1.3, 1.0, 1.0, 1.0, 1.0),  // LineSweeper: +30% HP

            // The Hunger (owner 1) — fast, fragile, numerous
            (1, 0) => (0.8, 1.3, 1.0, 1.0, 1.5),  // Spawner: -20% HP, +30% speed, +50% spawn rate
            (1, 1) => (0.8, 1.2, 1.0, 1.0, 1.0),  // Sweeper: -20% HP, +20% speed
            (1, 2) => (1.0, 1.0, 1.2, 0.8, 1.0),  // Striker: +20% damage, -20% range
            (1, _) => (0.7, 1.3, 1.0, 1.0, 1.0),  // LineSweeper: -30% HP, +30% speed

            // The Whisper (owner 2) and default — balanced
            (_, 2) => (1.0, 1.0, 0.9, 1.0, 1.0),  // Whisper Striker: -10% damage
            _      => (1.0, 1.0, 1.0, 1.0, 1.0),  // all others: normal
        };

        match unit_kind {
            0 => {
                // Spawner: mobile swarm emitter
                let hp = ((80 + hp_bonus) as f32 * hp_mult) as i32;
                let spd = (5.0 + speed_bonus) * speed_mult;
                let rate = (SPAWNS_PER_TICK as f32 * rate_mult) as usize;
                let e = commands.spawn((
                    Mesh3d(assets.spawner_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_translation(pos),
                    MobileUnit { speed: spd, move_target: Some(enemy_pos) },
                    Owner(owner.0), Health { current: hp, max: hp },
                    SwarmSpawner { target: enemy_pos, rate },
                )).id();
                spawn_health_bar(&mut commands, e, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 1.2);
                if defense_shields || owner.0 == 2 { commands.entity(e).insert(Shield { active: true, cooldown: 0 }); }
            }
            1 => {
                // Sweeper: area swarm clearer
                let hp = ((150 + hp_bonus) as f32 * hp_mult) as i32;
                let spd = (6.0 + speed_bonus) * speed_mult;
                let e = commands.spawn((
                    Mesh3d(assets.sweeper_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_translation(pos),
                    MobileUnit { speed: spd, move_target: Some(enemy_pos) },
                    Owner(owner.0), Health { current: hp, max: hp },
                    SwarmClearer { cooldown_timer: 0, windup_timer: 0, firing: false },
                )).id();
                spawn_health_bar(&mut commands, e, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 1.4);
                if defense_shields || owner.0 == 2 { commands.entity(e).insert(Shield { active: true, cooldown: 0 }); }
            }
            2 => {
                // Striker: ranged attacker
                let hp = ((120 + hp_bonus) as f32 * hp_mult) as i32;
                let spd = (7.0 + speed_bonus) * speed_mult;
                let base_damage = if effective & NET_MILITARY != 0 { STRIKER_DAMAGE } else { 4 };
                let damage = (base_damage as f32 * dmg_mult * military_dmg_mult) as i32;
                let range = STRIKER_RANGE * range_mult;
                let e = commands.spawn((
                    Mesh3d(assets.striker_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_translation(pos),
                    MobileUnit { speed: spd, move_target: Some(enemy_pos) },
                    Owner(owner.0), Health { current: hp, max: hp },
                    UnitAttacker {
                        range, damage, cooldown: STRIKER_COOLDOWN,
                        timer: 0, target: None,
                    },
                )).id();
                spawn_health_bar(&mut commands, e, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 1.6);
                if defense_shields || owner.0 == 2 {
                    commands.entity(e).insert(Shield { active: true, cooldown: 0 });
                }
            }
            _ => {
                // LineSweeper: beam wall unit
                let hp = ((200 + hp_bonus) as f32 * hp_mult) as i32;
                let spd = (4.0 + speed_bonus) * speed_mult;
                let e = commands.spawn((
                    Mesh3d(assets.linesweeper_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_translation(pos),
                    MobileUnit { speed: spd, move_target: Some(enemy_pos) },
                    Owner(owner.0), Health { current: hp, max: hp },
                    LineSweeper,
                    Shield { active: true, cooldown: 0 },
                )).id();
                spawn_health_bar(&mut commands, e, &hbar.bg_mesh, &hbar.fill_mesh, &hbar.bg_mat, &hbar.fill_mat, 1.8);
            }
        }
    }
}

pub(crate) fn defense_aura_system(
    net_state: Res<NetworkState>,
    mut commands: Commands,
    nodes_q: Query<(Entity, &Transform, &Owner, &NetworkNode, &Health)>,
    friendlies: Query<(Entity, &Transform, &Owner, &Health), (Without<NetworkNode>, Without<HomeBase>, Without<Shield>)>,
) {
    for (entity, c_tf, c_owner, _node, health) in nodes_q.iter() {
        if health.current <= 0 { continue; }
        let Some(&effective) = net_state.combo_map.get(&entity) else { continue };
        if !has_defense(effective, c_owner.0) { continue; }

        // RESEARCH + DEFENSE → 50% larger aura range
        let range = if effective & NET_RESEARCH != 0 {
            DEFENSE_AURA_RANGE * 1.5
        } else {
            DEFENSE_AURA_RANGE
        };
        let range_sq = range * range;
        let c_pos = c_tf.translation;

        for (f_entity, f_tf, f_owner, f_health) in friendlies.iter() {
            if f_owner.0 != c_owner.0 { continue; }
            if f_health.current <= 0 { continue; }
            if (f_tf.translation - c_pos).length_squared() < range_sq {
                commands.entity(f_entity).insert(Shield { active: true, cooldown: 0 });
            }
        }
    }
}

pub(crate) fn gathering_swarm_system(
    net_state: Res<NetworkState>,
    nodes_q: Query<(Entity, &Transform, &Owner, &NetworkNode, &Health)>,
    patches: Query<(&Transform, &ResourcePatch)>,
    mut bases: Query<(&Transform, &Owner, &mut HomeBase)>,
    mut gather_buf: ResMut<GatherBuffer>,
    mut game_rng: ResMut<GameRng>,
) {
    let dt = 1.0 / SIM_HZ as f32;

    // Collect home base positions first (read-only pass)
    let base_positions: Vec<(u8, Vec3)> = bases.iter()
        .map(|(tf, o, _)| (o.0, tf.translation))
        .collect();

    // Spawn new gathering particles from Mining+Swarm nodes
    for (entity, c_tf, c_owner, _node, health) in nodes_q.iter() {
        if health.current <= 0 { continue; }
        let Some(&effective) = net_state.combo_map.get(&entity) else { continue };
        if effective & NET_MINING == 0 || effective & NET_SWARM == 0 { continue; }

        let c_pos = c_tf.translation;

        // Find nearest resource patch
        let mut best_patch: Option<Vec3> = None;
        let mut best_dist = f32::MAX;
        for (p_tf, patch) in patches.iter() {
            if patch.remaining <= 0.0 { continue; }
            let d = (p_tf.translation - c_pos).length_squared();
            if d < best_dist {
                best_dist = d;
                best_patch = Some(p_tf.translation);
            }
        }
        let Some(patch_pos) = best_patch else { continue; };

        let home_pos = base_positions.iter()
            .find(|(o, _)| *o == c_owner.0)
            .map(|(_, p)| *p)
            .unwrap_or(Vec3::ZERO);

        let team_count = gather_buf.particles.iter().filter(|p| p.owner == c_owner.0).count();
        let max_per_team = GATHER_POOL_SIZE / 3;
        let yield_mult = if effective & NET_RESEARCH != 0 { 3 } else { 1 };

        for _ in 0..GATHER_SPAWNS_PER_TICK * yield_mult {
            if team_count >= max_per_team { break; }
            if gather_buf.particles.len() >= GATHER_POOL_SIZE { break; }

            let offset = Vec3::new(game_rng.range(-1.0, 1.0), 0.5, game_rng.range(-1.0, 1.0));
            let to_patch = (patch_pos - c_pos).normalize_or_zero();

            gather_buf.particles.push(GatherParticle {
                pos: c_pos + offset,
                vel: to_patch * GATHER_SWARM_SPEED,
                owner: c_owner.0,
                hp: 1,
                carrying: false,
                target: patch_pos,
                home: home_pos,
            });
        }
    }

    // Simulate gathering particles
    let pickup_sq = GATHER_PICKUP_DIST * GATHER_PICKUP_DIST;
    let deposit_sq = GATHER_DEPOSIT_DIST * GATHER_DEPOSIT_DIST;
    let mut deposits: HashMap<u8, f32> = HashMap::new();

    let mut i = 0;
    while i < gather_buf.particles.len() {
        let p = &mut gather_buf.particles[i];

        if p.carrying {
            let to_home = p.home - p.pos;
            if to_home.length_squared() < deposit_sq {
                *deposits.entry(p.owner).or_default() += GATHER_CARRY_AMOUNT;
                gather_buf.particles.swap_remove(i);
                continue;
            }
            p.vel = to_home.normalize_or_zero() * GATHER_SWARM_SPEED;
        } else {
            let to_target = p.target - p.pos;
            if to_target.length_squared() < pickup_sq {
                p.carrying = true;
            }
            p.vel = to_target.normalize_or_zero() * GATHER_SWARM_SPEED;
        }

        p.pos += p.vel * dt;
        p.pos.y = p.pos.y.max(0.3);
        i += 1;
    }

    // Credit deposits to home bases
    for (_, owner, mut home) in bases.iter_mut() {
        if let Some(&amount) = deposits.get(&owner.0) {
            home.resources += amount;
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Network render sync (Update)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Manages Whisper beam tubes — bubble shader cylinders connecting nodes.
/// Spawns/despawns as beam_pairs change. Each beam blends between its two node colors.
pub(crate) fn sync_whisper_beams(
    mut commands: Commands,
    net_state: Res<NetworkState>,
    existing: Query<Entity, With<WhisperBeamEntity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bubble_mats: ResMut<Assets<crate::bubble::BubbleMaterial>>,
) {
    // Despawn old beams
    for e in existing.iter() {
        commands.entity(e).despawn();
    }

    // Spawn new beams for Whisper (owner == 2)
    for &(a, b, owner, flags_a, flags_b) in &net_state.beam_pairs {
        if owner != 2 { continue; }

        let (base_a, edge_a) = whisper_node_color(flags_a);
        let (base_b, edge_b) = whisper_node_color(flags_b);
        // Blend: average the two endpoint colors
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

        // Cylinder mesh oriented along the beam
        let diff = b - a;
        let dir = diff.normalize();
        let radius_a = if flags_a == NET_BUILD { 6.0 } else { 3.0 }; // home base vs node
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

/// Color for a Hunger network flag.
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

/// Manages Hunger beam tubes — gradient color, edge pulses, contiguous with buildings.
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
        // Start/end at building surfaces so the beam appears contiguous
        let radius_a = if flags_a == NET_BUILD { 4.5 } else { 1.8 };
        let radius_b = if flags_b == NET_BUILD { 4.5 } else { 1.8 };
        // Overlap slightly INTO the building so there's no gap
        let a_surface = a + dir * (radius_a * 0.7);
        let b_surface = b_pos - dir * (radius_b * 0.7);
        let tube_length = (b_surface - a_surface).length().max(0.1);
        let tube_mid = (a_surface + b_surface) * 0.5;

        // Thicker beam for organic feel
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
    // Expand beam pairs into individual line segments.
    // Proof beams follow grid lines (L-shaped path); others are straight.
    let mut segments: Vec<(Vec3, Vec3)> = Vec::new();
    for &(a, b, owner, _flags_a, _flags_b) in &net_state.beam_pairs {
        if owner == 2 || owner == 1 {
            continue; // Whisper/Hunger use faction-specific beam materials
        }
        if owner == 0 {
            // Proof: route along grid lines (L-shaped path)
            for seg in proof_grid.grid_l_path(a, b) {
                segments.push(seg);
            }
        } else {
            // Hunger: straight beam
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

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// HUD
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn update_hud(
    buf: Res<SwarmBuffer>,
    gather_buf: Res<GatherBuffer>,
    _net_state: Res<NetworkState>,
    bases: Query<(&Owner, &HomeBase)>,
    walls: Res<SwarmWalls>,
    control: Res<SwarmControlState>,
    active: Res<ActivePlayer>,
    diagnostics: Res<DiagnosticsStore>,
    scenario: Res<SelectedScenario>,
    tracker: Res<ResourceTracker>,
    whisper_field: Res<WhisperField>,
    spawners: Query<(&Owner, &Health), With<SwarmSpawner>>,
    time: Res<Time>,
    mut hud_q: Query<(&mut Text, &mut TextColor), With<HudText>>,
) {
    let mut active_res = 0.0f32;
    let mut active_research = 0.0f32;
    let active_income = tracker.income_rate.get(active.team as usize).copied().unwrap_or(0.0);
    for (owner, home) in bases.iter() {
        if owner.0 == active.team {
            active_res = home.resources;
            active_research = home.research_progress;
        }
    }

    let tier = if active_research >= TECH_TIER_4 { 4 }
        else if active_research >= TECH_TIER_3 { 3 }
        else if active_research >= TECH_TIER_2 { 2 }
        else if active_research >= TECH_TIER_1 { 1 }
        else { 0 };

    let _tier_label = match tier {
        1 => "Spawners",
        2 => "+Sweepers",
        3 => "+Strikers",
        4 => "+LineSweep",
        _ => "Swarm Only",
    };

    let player_name = match active.team {
        0 => "THE PROOF",
        1 => "THE HUNGER",
        _ => "THE WHISPER",
    };

    // Swarm size and rate for active player
    let (swarm_label, swarm_size, swarm_rate) = if active.team == 2 {
        // Whisper: show field HP
        let node_count = spawners.iter()
            .filter(|(o, h)| o.0 == 2 && h.current > 0)
            .count()
            .min(WHISPER_FIELD_CAP.len() - 1);
        let cap = WHISPER_FIELD_CAP[node_count];
        let current = whisper_field.total_hp;
        let rate = if current < cap { WHISPER_FIELD_PUMP[node_count] } else { 0.0 };
        ("Field HP".to_string(), format!("{:.0}/{:.0}", current, cap), format!("{:.1}/s", rate))
    } else {
        let team = active.team as usize;
        let count = buf.particles.iter()
            .filter(|p| p.owner == active.team)
            .count();
        let node_count = spawners.iter()
            .filter(|(o, h)| o.0 == active.team && h.current > 0)
            .count();
        let (cap, rate_per_tick) = if team == 0 {
            (swarm_cap_for(node_count, &PROOF_SWARM_CAP), swarm_rate_for(node_count, &PROOF_SPAWN_RATE))
        } else {
            (swarm_cap_for(node_count, &HUNGER_SWARM_CAP), swarm_rate_for(node_count, &HUNGER_SPAWN_RATE))
        };
        let effective_rate = if count >= cap { 0 } else { rate_per_tick * SIM_HZ as usize };
        ("Swarm".to_string(), format!("{}/{}", count, cap), format!("{}/s", effective_rate))
    };

    let _mode = if control.active { " [WALL]" } else { "" };
    let _gather_count = gather_buf.particles.len();
    let _wall_count = walls.slots.iter().filter(|s| s.filled).count();

    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let scenarios = all_scenarios();
    let scenario_name = scenarios.get(scenario.index).map(|s| s.name).unwrap_or("???");

    // Game clock: 1 real second = 10,000 years
    let elapsed = time.elapsed_secs();
    let years = elapsed * 10_000.0;
    let clock = if years < 1000.0 {
        format!("{:.0} years", years)
    } else if years < 1_000_000.0 {
        format!("{:.1}k years", years / 1_000.0)
    } else if years < 1_000_000_000.0 {
        format!("{:.1}M years", years / 1_000_000.0)
    } else {
        format!("{:.1}B years", years / 1_000_000_000.0)
    };

    for (mut text, mut color) in hud_q.iter_mut() {
        **text = format!(
            "{} | {} | FPS: {:.0} | Res: {:.0} (+{:.1}/s) | {}: {} (+{}) | {}",
            clock,
            player_name,
            fps,
            active_res,
            active_income,
            swarm_label, swarm_size, swarm_rate,
            scenario_name,
        );
        let (r, g, b) = FACTION_COLORS[active.team.min(2) as usize];
        *color = TextColor(Color::linear_rgb(r, g, b));
    }
}

pub(crate) fn build_menu_system(
    build_mode: Res<BuildMode>,
    active: Res<ActivePlayer>,
    bases: Query<(&Owner, &HomeBase)>,
    mut menu_q: Query<(&mut Text, &mut Visibility, &mut TextColor), With<BuildMenuText>>,
) {
    for (mut text, mut vis, mut color) in menu_q.iter_mut() {
        if !build_mode.active {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Visible;

        let unlocked = bases.iter()
            .find(|(o, _)| o.0 == active.team)
            .map(|(_, h)| h.unlocked_networks)
            .unwrap_or(0);

        let (r, g, b) = FACTION_COLORS[active.team.min(2) as usize];
        *color = TextColor(Color::linear_rgb(r * 0.8, g * 0.8, b * 0.8));

        let key_map: [(u8, &str); 7] = [
            (NET_BUILD, "1"),
            (NET_RESEARCH, "2"),
            (NET_SWARM, "3"),
            (NET_MINING, "4"),
            (NET_MILITARY, "5"),
            (NET_DEFENSE, "6"),
            (NET_FACTORY, "7"),
        ];

        let mut lines = String::from("[B] Build Node  |  ");
        for (flag, key) in key_map {
            let name = net_name(flag, active.team);
            let selected = build_mode.selected_flag == flag;
            let available = unlocked & flag != 0;
            if available {
                if selected {
                    lines.push_str(&format!("[{}] >{}<  ", key, name));
                } else {
                    lines.push_str(&format!("[{}] {}  ", key, name));
                }
            } else {
                lines.push_str(&format!("[{}] ---  ", key));
            }
        }
        lines.push_str(" |  [U] Unlock  [Esc] Cancel");
        **text = lines;
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Proof building construction animation
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Animates Proof building construction: probe → displace → assemble → spawn.
///
/// LOCKSTEP: This system runs in FixedUpdate (not Update) because it mutates
/// authoritative game state (SwarmBuffer, GameRng, spawns NetworkNodes). Running
/// it at variable framerate via Update would desync multiplayer clients.
/// All visual entity spawning (probe mesh, trail segments, assembly faces) also
/// lives here — the downstream animation systems (assembly_face_animation,
/// whisper_rift_animation) still run in Update and read construction.timer for
/// smooth tweens, which is acceptable because timer now advances in fixed steps.
pub(crate) fn construction_progress_system(
    mut commands: Commands,
    mut constructions: Query<(Entity, &mut BuildingConstruction)>,
    mut buf: ResMut<SwarmBuffer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bubble_materials: ResMut<Assets<crate::bubble::BubbleMaterial>>,
    mut edge_materials: ResMut<Assets<crate::proof_edge::ProofEdgeMaterial>>,
    mut hunger_materials: ResMut<Assets<crate::hunger_mat::HungerMaterial>>,
    hbar: Res<HealthBarMeshes>,
    mut game_rng: ResMut<crate::net::GameRng>,
    _flashes: ResMut<FlashBuffer>,
    proof_grid: Res<ProofGridTransform>,
    all_buildings: Query<(&Transform, &Owner), With<Building>>,
    probes: Query<Entity, With<ConstructionProbe>>,
) {
    let dt = 1.0 / SIM_HZ as f32;
    let probe_duration = 1.0; // always exactly 1 second
    let displace_duration = 0.3;
    let assemble_duration = 1.5;

    for (entity, mut construction) in constructions.iter_mut() {
        construction.timer += dt;

        // Safety timeout — if any phase takes too long, force spawn
        if construction.timer > 5.0 && construction.phase != ConstructionPhase::Done {
            construction.phase = ConstructionPhase::Done;
        }

        match construction.phase {
            ConstructionPhase::Probe => {
                // First frame: find nearest building, compute grid path, spawn probe light
                if construction.probe_path.is_empty() {
                    let target_pos = construction.target_pos;

                    // Find nearest friendly building
                    let nearest_pos = all_buildings.iter()
                        .filter(|(_, o)| o.0 == construction.owner)
                        .map(|(t, _)| t.translation)
                        .min_by(|a, b| {
                            let da = (*a - target_pos).xz().length_squared();
                            let db = (*b - target_pos).xz().length_squared();
                            da.partial_cmp(&db).unwrap()
                        })
                        .unwrap_or(Vec3::ZERO);

                    // Compute L-shaped grid path (same routing as beam connections)
                    let l_segs = proof_grid.grid_l_path(
                        Vec3::new(nearest_pos.x, 0.0, nearest_pos.z),
                        Vec3::new(target_pos.x, 0.0, target_pos.z),
                    );

                    // Build waypoints from the L-path segments
                    let mut waypoints: Vec<Vec3> = Vec::new();
                    for (seg_a, seg_b) in &l_segs {
                        let seg_len = (*seg_b - *seg_a).xz().length();
                        let steps = (seg_len).ceil().max(1.0) as i32;
                        let start_idx = if waypoints.is_empty() { 0 } else { 1 };
                        for i in start_idx..=steps {
                            let t = i as f32 / steps as f32;
                            let p = seg_a.lerp(*seg_b, t);
                            waypoints.push(Vec3::new(p.x, LAYER_PULSES, p.z));
                        }
                    }

                    if waypoints.len() >= 2 {
                        // Store waypoints and dummy probe_path for length tracking
                        construction.probe_path = (0..waypoints.len()).map(|i| (i as i32, 0)).collect();
                        construction.probe_waypoints = waypoints.clone();

                        // Spawn the probe as a bright point light with a tiny glowing core
                        let (cr, cg, cb) = FACTION_COLORS[0];
                        let probe_mesh = meshes.add(Mesh::from(
                            bevy::math::primitives::Sphere::new(0.15),
                        ));
                        let probe_mat = materials.add(StandardMaterial {
                            base_color: Color::linear_rgb(cr * 2.0, cg * 2.0, cb * 2.0),
                            emissive: LinearRgba::new(cr, cg, cb, 1.0) * 80.0,
                            unlit: true,
                            ..default()
                        });
                        let probe_e = commands.spawn((
                            Mesh3d(probe_mesh),
                            MeshMaterial3d(probe_mat),
                            Transform::from_translation(waypoints[0]),
                            ConstructionProbe,
                        )).id();
                        commands.entity(entity).add_children(&[probe_e]);

                        // Strong point light — this IS the visual
                        let light_e = commands.spawn((
                            PointLight {
                                color: Color::linear_rgb(cr, cg, cb),
                                intensity: 40000.0,
                                range: 20.0,
                                shadows_enabled: false,
                                ..default()
                            },
                            Transform::from_translation(Vec3::Y * 0.3),
                        )).id();
                        commands.entity(probe_e).add_children(&[light_e]);
                    } else {
                        construction.phase = ConstructionPhase::Assemble;
                        construction.timer = 0.0;
                    }
                }

                // Advance probe along stored waypoints
                if !construction.probe_waypoints.is_empty() {
                    let wp_count = construction.probe_waypoints.len() as f32;
                    let speed = (wp_count - 1.0) / probe_duration;
                    construction.probe_progress += speed * dt;

                    let progress = construction.probe_progress.min(wp_count - 1.001);
                    let seg_idx = progress.floor() as usize;
                    let seg_t = progress.fract();

                    if seg_idx + 1 < construction.probe_waypoints.len() {
                        let pos = construction.probe_waypoints[seg_idx]
                            .lerp(construction.probe_waypoints[seg_idx + 1], seg_t);
                        for probe_e in probes.iter() {
                            commands.entity(probe_e).try_insert(
                                Transform::from_translation(pos),
                            );
                        }
                    }

                    // Spawn trail beam segments behind the probe as it passes waypoints
                    let passed = seg_idx; // number of complete segments passed
                    if passed > construction.probe_trail_count {
                        let (cr, cg, cb) = FACTION_COLORS[0];
                        let trail_mesh = meshes.add(Mesh::from(
                            bevy::math::primitives::Cuboid::new(0.15, 0.15, 1.0),
                        ));
                        let trail_mat = edge_materials.add(crate::proof_edge::ProofEdgeMaterial {
                            time: 0.0,
                            base_color: LinearRgba::new(cr, cg, cb, 1.0),
                        });

                        for i in construction.probe_trail_count..passed {
                            let wa = construction.probe_waypoints[i];
                            let wb = construction.probe_waypoints[i + 1];
                            let mid = (wa + wb) * 0.5;
                            let diff = wb - wa;
                            let len = diff.length().max(0.01);
                            let dir = diff / len;
                            let child = commands.spawn((
                                Mesh3d(trail_mesh.clone()),
                                MeshMaterial3d(trail_mat.clone()),
                                Transform::from_translation(mid)
                                    .looking_to(dir, if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y })
                                    .with_scale(Vec3::new(1.0, 1.0, len)),
                                ProbeTrailSegment,
                            )).id();
                            commands.entity(entity).add_children(&[child]);
                        }
                        construction.probe_trail_count = passed;
                    }

                    if construction.probe_progress >= wp_count - 1.0 {
                        // Remove probe light (trail stays — gets cleaned up with construction entity)
                        for probe_e in probes.iter() {
                            commands.entity(probe_e).despawn_recursive();
                        }
                        construction.phase = ConstructionPhase::Displace;
                        construction.timer = 0.0;
                    }
                }
            }

            ConstructionPhase::Displace => {
                // First frame: displace drones at target
                if construction.timer < dt * 2.0 {
                    let target = construction.target_pos;
                    let tgt_node = proof_grid.snap_to_node(Vec2::new(target.x, target.z));

                    for p in buf.particles.iter_mut() {
                        if p.owner != 0 { continue; }
                        if let Some((gx, gz)) = p.grid_node {
                            if (gx - tgt_node.0).abs() <= 2 && (gz - tgt_node.1).abs() <= 2 {
                                p.grid_node = None;
                                p.mode = DroneMode::Free;
                                let angle = game_rng.range(0.0, std::f32::consts::TAU);
                                p.vel = Vec3::new(angle.cos(), 0.0, angle.sin()) * SWARM_SPEED;
                            }
                        }
                    }
                }

                if construction.timer >= displace_duration {
                    construction.phase = ConstructionPhase::Assemble;
                    construction.timer = 0.0;
                }
            }

            ConstructionPhase::Assemble => {
                // Spawn assembly faces on first frame — use correct polyhedron for this building
                if construction.timer < dt * 2.0 {
                    let poly = crate::polyhedra::shape_for_flag(construction.flag);
                    let radius = 4.0;
                    let (r, g, b) = FACTION_COLORS[0];
                    let building_rot = Quat::from_rotation_y(-proof_grid.angle);
                    let total_faces = poly.faces.len();

                    for (idx, face) in poly.faces.iter().enumerate() {
                        // Build the single-triangle mesh for this face
                        let va = poly.verts[face[0]] * radius;
                        let vb = poly.verts[face[1]] * radius;
                        let vc = poly.verts[face[2]] * radius;
                        let center = (va + vb + vc) / 3.0;
                        let normal = (vb - va).cross(vc - va).normalize();

                        // Ensure outward normal
                        let (vb_f, vc_f, normal_f) = if normal.dot(center) < 0.0 {
                            (vc, vb, -normal)
                        } else {
                            (vb, vc, normal)
                        };

                        // Build triangle mesh centered at origin
                        let positions = vec![
                            (va - center).to_array(),
                            (vb_f - center).to_array(),
                            (vc_f - center).to_array(),
                        ];
                        let normals = vec![normal_f.to_array(); 3];
                        let uvs = vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]];
                        let indices = bevy::render::mesh::Indices::U32(vec![0, 1, 2]);

                        let mut mesh = bevy::render::mesh::Mesh::new(
                            bevy::render::render_resource::PrimitiveTopology::TriangleList,
                            bevy::render::render_asset::RenderAssetUsages::default(),
                        );
                        mesh.insert_attribute(bevy::render::mesh::Mesh::ATTRIBUTE_POSITION, positions);
                        mesh.insert_attribute(bevy::render::mesh::Mesh::ATTRIBUTE_NORMAL, normals);
                        mesh.insert_attribute(bevy::render::mesh::Mesh::ATTRIBUTE_UV_0, uvs);
                        mesh.insert_indices(indices);

                        let face_mesh = meshes.add(mesh);
                        let face_mat = materials.add(StandardMaterial {
                            base_color: Color::linear_rgb(r * 0.3, g * 0.3, b * 0.3),
                            emissive: LinearRgba::new(r, g, b, 1.0) * 10.0,
                            perceptual_roughness: 0.6,
                            metallic: 0.3,
                            cull_mode: None, // double-sided so faces visible while spinning
                            ..default()
                        });

                        // Target position: face center in world space (building pos + rotated center)
                        let world_center = construction.target_pos + building_rot * center;

                        let child = commands.spawn((
                            Mesh3d(face_mesh),
                            MeshMaterial3d(face_mat),
                            Transform::from_translation(construction.target_pos)
                                .with_scale(Vec3::splat(0.01)),
                            AssemblyFace {
                                target_center: world_center,
                                target_rotation: building_rot,
                                face_index: idx,
                                total_faces,
                                duration: assemble_duration,
                            },
                        )).id();
                        commands.entity(entity).add_children(&[child]);
                    }
                }

                if construction.timer >= assemble_duration {
                    construction.phase = ConstructionPhase::Done;
                }
            }

            // === Whisper construction: instant spawn with bounce ===
            ConstructionPhase::Rift => {
                // Spawn building immediately on first frame
                if construction.timer < dt * 2.0 {

                    // Spawn the actual building immediately — it will animate via WhisperRiftVisual
                    let building_entity = spawn_node(
                        &mut commands, &mut meshes, &mut materials,
                        &mut bubble_materials, &mut edge_materials, &mut hunger_materials, &hbar,
                        construction.target_pos, construction.owner,
                        construction.flag, construction.enemy_pos,
                        proof_grid.angle, None,
                    );
                    // Tag for bounce animation — read the scale that spawn_node set
                    commands.entity(building_entity).insert(WhisperRiftVisual {
                        target_scale: Vec3::ONE, // will be captured on first animation frame
                        timer: 0.0,
                    });
                }

                // Done immediately — building already spawned above
                construction.phase = ConstructionPhase::Done;
            }

            ConstructionPhase::Done => {
                if construction.owner == 2 {
                    // Whisper: building already spawned in Rift/Burst phase
                    commands.entity(entity).despawn_recursive();
                } else {
                    // Proof: spawn the actual node
                    spawn_node(
                        &mut commands, &mut meshes, &mut materials,
                        &mut bubble_materials, &mut edge_materials, &mut hunger_materials, &hbar,
                        construction.target_pos, construction.owner,
                        construction.flag, construction.enemy_pos,
                        proof_grid.angle, None,
                    );
                    commands.entity(entity).despawn_recursive();
                }
            }
        }
    }
}

/// Spawn a Hunger bulge sphere — a deformable sphere with animated lumps.
pub(crate) fn spawn_hunger_bulge(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mat: &Handle<crate::hunger_mat::HungerMaterial>,
    parent: Entity,
    seed: f32,
    base_radius: f32,
    num_blobs: usize,
) {
    // Generate a UV sphere mesh (will be deformed each frame)
    let sphere_mesh = meshes.add(generate_uv_sphere(base_radius, 24, 16));

    // Generate blob definitions with varied params
    let mut blobs = Vec::with_capacity(num_blobs);
    for i in 0..num_blobs {
        let fi = i as f32;
        let s = |off: f32| -> f32 { let v = (seed + fi * 17.3 + off) * 0.1031; v - v.floor() };

        // Evenly distribute blob base directions on a sphere (fibonacci)
        let golden = (1.0 + 5.0_f32.sqrt()) / 2.0;
        let theta = std::f32::consts::TAU * fi / golden;
        let phi = (1.0 - 2.0 * (fi + 0.5) / num_blobs as f32).acos();
        let dir = Vec3::new(
            phi.sin() * theta.cos(),
            phi.cos(),
            phi.sin() * theta.sin(),
        );

        blobs.push(HungerBlobDef {
            dir,
            orbit_freq: Vec3::new(
                0.12 + s(31.0) * 0.08,
                0.10 + s(37.0) * 0.08,
                0.15 + s(41.0) * 0.08,
            ),
            orbit_phase: Vec3::new(
                s(47.0) * std::f32::consts::TAU,
                s(53.0) * std::f32::consts::TAU,
                s(59.0) * std::f32::consts::TAU,
            ),
            orbit_amount: 0.3 + s(61.0) * 0.4,
            strength: 0.15 + s(67.0) * 0.25,
            size: 3.0 + s(71.0) * 4.0, // angular falloff exponent
            pulse_speed: 0.07 + s(79.0) * 0.1,
            pulse_phase: s(83.0) * std::f32::consts::TAU,
        });
    }

    let child = commands.spawn((
        Mesh3d(sphere_mesh),
        MeshMaterial3d(mat.clone()),
        Transform::from_translation(Vec3::ZERO),
        HungerBulge { base_radius, blobs },
    )).id();
    commands.entity(parent).add_children(&[child]);
}

/// Generate a UV sphere with controllable resolution.
/// Generate a tendril mesh — narrow tube at top, splaying out at bottom.
/// UV.y = height (0 at bottom, 1 at top) for shader fade.
pub(crate) fn generate_whisper_tendril(
    top_radius: f32,
    bottom_radius: f32,
    height: f32,
    base_y: f32,
    segments: usize,
    rings: usize,
) -> Mesh {
    use bevy::render::mesh::Indices;
    use bevy::render::render_resource::PrimitiveTopology;

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for ring in 0..=rings {
        let t = ring as f32 / rings as f32; // 0=bottom, 1=top
        let y = base_y + t * height;
        // Hyperbolic profile: straight vertical tube at the top,
        // then curves outward sharply near the bottom.
        let k = 8.0;
        let r = top_radius + (bottom_radius - top_radius) / (1.0 + k * t);

        for seg in 0..=segments {
            let angle = std::f32::consts::TAU * seg as f32 / segments as f32;
            let (sa, ca) = angle.sin_cos();
            let pos = Vec3::new(ca * r, y, sa * r);
            let normal = Vec3::new(ca, 0.1, sa).normalize();
            positions.push(pos.to_array());
            normals.push(normal.to_array());
            // UV.x = 3.0 flags this as a tendril (enables bottom fade in shader)
            uvs.push([3.0, t]);
        }
    }

    for ring in 0..rings {
        for seg in 0..segments {
            let a = (ring * (segments + 1) + seg) as u32;
            let b = a + 1;
            let c = a + segments as u32 + 1;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn generate_uv_sphere(radius: f32, u_segments: usize, v_segments: usize) -> Mesh {
    use bevy::render::mesh::Indices;
    use bevy::render::render_resource::PrimitiveTopology;

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for v in 0..=v_segments {
        let phi = std::f32::consts::PI * v as f32 / v_segments as f32;
        let (sp, cp) = phi.sin_cos();
        for u in 0..=u_segments {
            let theta = std::f32::consts::TAU * u as f32 / u_segments as f32;
            let (st, ct) = theta.sin_cos();
            let normal = Vec3::new(sp * ct, cp, sp * st);
            positions.push((normal * radius).to_array());
            normals.push(normal.to_array());
            uvs.push([u as f32 / u_segments as f32, v as f32 / v_segments as f32]);
        }
    }

    for v in 0..v_segments {
        for u in 0..u_segments {
            let a = (v * (u_segments + 1) + u) as u32;
            let b = a + 1;
            let c = a + u_segments as u32 + 1;
            let d = c + 1;
            if v > 0 { indices.extend_from_slice(&[a, c, b]); }
            if v < v_segments - 1 { indices.extend_from_slice(&[b, c, d]); }
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Animate Hunger bulge spheres — displace vertices based on animated blob positions.
pub(crate) fn hunger_bulge_system(
    time: Res<Time>,
    mut bulges: Query<(&HungerBulge, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let t = time.elapsed_secs();

    for (bulge, mesh3d) in bulges.iter_mut() {
        let Some(mesh) = meshes.get_mut(&mesh3d.0) else { continue };
        let Some(positions) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) else { continue };
        let bevy::render::mesh::VertexAttributeValues::Float32x3(pos_data) = positions else { continue };

        // For each vertex, compute displacement from all blobs
        for pos in pos_data.iter_mut() {
            let base_normal = Vec3::from_array(*pos).normalize();
            let mut displacement = 0.0_f32;

            for blob in &bulge.blobs {
                // Animated blob center: drifts around its base direction
                let drift = Vec3::new(
                    (t * blob.orbit_freq.x + blob.orbit_phase.x).sin(),
                    (t * blob.orbit_freq.y + blob.orbit_phase.y).cos(),
                    (t * blob.orbit_freq.z + blob.orbit_phase.z).sin(),
                ) * blob.orbit_amount;
                let blob_dir = (blob.dir + drift).normalize();

                // How aligned is this vertex with the blob center?
                let alignment = base_normal.dot(blob_dir).max(0.0);
                let influence = alignment.powf(blob.size);

                // Pulsing strength
                let pulse = 1.0 + 0.3 * (t * blob.pulse_speed + blob.pulse_phase).sin();

                displacement += influence * blob.strength * pulse;
            }

            let r = bulge.base_radius * (1.0 + displacement);
            *pos = (base_normal * r).to_array();
        }

        // Recompute normals from displaced positions
        // (approximate: just use the displaced position direction as normal)
        let positions_copy: Vec<[f32; 3]> = {
            let bevy::render::mesh::VertexAttributeValues::Float32x3(p) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() else { continue };
            p.clone()
        };
        if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(norm_data)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        {
            for (n, p) in norm_data.iter_mut().zip(positions_copy.iter()) {
                *n = Vec3::from_array(*p).normalize().to_array();
            }
        }
    }
}

/// Headless auto-start: skip menu, set up netplay, transition to lobby/playing.
/// Skips when balance mode is active (balance_auto_start handles that).
pub(crate) fn headless_auto_start(
    config: Res<HeadlessConfig>,
    state: Res<State<GamePhase>>,
    mut next_state: ResMut<NextState<GamePhase>>,
    mut role: ResMut<crate::net::NetRole>,
    mut conn: ResMut<crate::net::NetConnection>,
    mut lobby: ResMut<crate::net::LobbyState>,
) {
    if !config.enabled { return; }
    if !config.balance_scenario.is_empty() { return; } // balance mode handled by balance_auto_start

    if *state.get() == GamePhase::Menu {
        if config.host {
            *role = crate::net::NetRole::Host;
            let code: String = (0..4).map(|i| {
                let c = ((config.relay_addr.len() + i * 7) % 26) as u8 + b'A';
                c as char
            }).collect();
            conn.room_code = code;
            info!("[HEADLESS] Hosting room: {}", conn.room_code);
        } else {
            *role = crate::net::NetRole::Client;
            conn.room_code = config.room_code.clone();
            info!("[HEADLESS] Joining room: {}", conn.room_code);
        }
        if !config.relay_addr.is_empty() {
            lobby.relay_override = config.relay_addr.clone();
        }
        next_state.set(GamePhase::Lobby);
    }
}

/// Headless auto-play: AI builds nodes and unlocks networks for testing.
pub(crate) fn headless_auto_play(
    config: Res<HeadlessConfig>,
    active: Res<ActivePlayer>,
    bases: Query<(&Owner, &HomeBase)>,
    mut input_buf: ResMut<crate::net::InputBuffer>,
    mut game_rng: ResMut<crate::net::GameRng>,
) {
    if !config.enabled { return; }
    if !config.balance_scenario.is_empty() { return; }
    let tick = input_buf.current_tick;

    // Every 5 seconds, try to unlock a network or build a node
    if !tick.is_multiple_of(300) { return; }

    let team = active.team;
    let Some((_, home)) = bases.iter().find(|(o, _)| o.0 == team) else { return };

    // Find cheapest locked network and unlock it
    let unlocks = crate::constants::faction_unlock(team);
    for &(flag, _cost) in unlocks {
        if home.unlocked_networks & flag == 0 && home.resources >= _cost {
            input_buf.pending_commands.push(crate::net::GameCommand::UnlockNetwork { flag });
            return;
        }
    }

    // All unlocked — try to place a random node
    if home.resources >= NODE_COST {
        // Pick a random position near the base
        let angle = game_rng.range(0.0_f32, std::f32::consts::TAU);
        let dist = game_rng.range(8.0_f32, 20.0);
        let flags = [NET_BUILD, NET_RESEARCH, NET_SWARM, NET_MINING, NET_DEFENSE, NET_FACTORY, NET_MILITARY];
        let flag = flags[game_rng.next_u64() as usize % flags.len()];

        // Get actual base position
        let home_pos = match team {
            0 => Vec3::new(PROOF_BASE_POS.0, 0.0, PROOF_BASE_POS.2),
            1 => Vec3::new(HUNGER_BASE_POS.0, 0.0, HUNGER_BASE_POS.2),
            _ => Vec3::new(WHISPER_BASE_POS.0, 0.0, WHISPER_BASE_POS.2),
        };
        let pos = home_pos + Vec3::new(angle.cos() * dist, 0.0, angle.sin() * dist);

        input_buf.pending_commands.push(crate::net::GameCommand::PlaceNode {
            x: pos.x, z: pos.z, network_flag: flag,
        });
    }
}

/// Headless tick logger: periodically logs game state for sync verification.
/// Skips in balance mode (balance_metrics_system handles that).
pub(crate) fn headless_tick_logger(
    config: Res<HeadlessConfig>,
    buf: Res<SwarmBuffer>,
    field: Res<WhisperField>,
    rage: Res<WhisperRage>,
    net_state: Res<NetworkState>,
    buildings: Query<(&Owner, &Health), With<Building>>,
    input_buf: Res<crate::net::InputBuffer>,
) {
    if !config.enabled { return; }
    if !config.balance_scenario.is_empty() { return; }
    let tick = input_buf.current_tick;
    if !tick.is_multiple_of(60) { return; }

    let particle_counts: [usize; 3] = [
        buf.particles.iter().filter(|p| p.owner == 0).count(),
        buf.particles.iter().filter(|p| p.owner == 1).count(),
        buf.particles.iter().filter(|p| p.owner == 2).count(),
    ];
    let building_counts: [usize; 3] = [
        buildings.iter().filter(|(o, _)| o.0 == 0).count(),
        buildings.iter().filter(|(o, _)| o.0 == 1).count(),
        buildings.iter().filter(|(o, _)| o.0 == 2).count(),
    ];
    let flags = net_state.team_combo_flags;

    info!(
        "[HEADLESS] tick={} particles=[{},{},{}] buildings=[{},{},{}] field_hp={:.0} cells={} rage={:.1} flags=[{:#04x},{:#04x},{:#04x}]",
        tick,
        particle_counts[0], particle_counts[1], particle_counts[2],
        building_counts[0], building_counts[1], building_counts[2],
        field.total_hp, field.cells.len(),
        rage.amount, flags[0], flags[1], flags[2],
    );
}

/// Whisper rage generation: Gaze seeing enemies generates rage.
pub(crate) fn whisper_rage_system(
    mut rage: ResMut<WhisperRage>,
    net_state: Res<NetworkState>,
    buf: Res<SwarmBuffer>,
    whisper_field: Res<WhisperField>,
) {
    let dt = 1.0 / SIM_HZ as f32;
    let whisper_flags = net_state.team_combo_flags[2];

    // Need Gaze (Intelligence) to generate rage
    let has_gaze = whisper_flags & NET_MILITARY != 0;
    if !has_gaze {
        rage.generation_rate = 0.0;
        return;
    }

    // Count enemy particles inside the Whisper field
    let mut enemies_seen = 0u32;
    for p in &buf.particles {
        if p.owner == 2 { continue; }
        let (cx, cz) = whisper_field.world_to_cell(p.pos.x, p.pos.z);
        if whisper_field.cells.get(&(cx, cz)).copied().unwrap_or(0.0) >= 1.0 {
            enemies_seen += 1;
        }
    }

    // Rage generation: passive + per enemy seen
    let has_rage_nodes = whisper_flags & NET_FACTORY != 0;
    rage.generation_rate = RAGE_PASSIVE_RATE + enemies_seen as f32 * RAGE_PER_ENEMY_SEEN;

    // Only accumulate if there are rage nodes to channel it
    if has_rage_nodes {
        rage.amount += rage.generation_rate * dt;
    }
}

/// Defense grid damage: Proof defense nodes damage enemy particles on grid cells.
pub(crate) fn proof_defense_grid_system(
    mut buf: ResMut<SwarmBuffer>,
    net_state: Res<NetworkState>,
    buildings: Query<(&Transform, &Owner, &NetworkNode, &Health), With<Building>>,
    _proof_grid: Res<ProofGridTransform>,
    mut tick_counter: Local<u32>,
) {
    let proof_flags = net_state.team_combo_flags[0];
    if proof_flags & NET_DEFENSE == 0 { return; }

    // Collect defense node positions
    let defense_positions: Vec<Vec3> = buildings.iter()
        .filter(|(_, o, nn, h)| o.0 == 0 && nn.network_flags & NET_DEFENSE != 0 && h.current > 0)
        .map(|(tf, _, _, _)| tf.translation)
        .collect();

    if defense_positions.is_empty() { return; }

    let defense_range_sq = 12.0 * 12.0; // defense aura radius

    // Integer-damage accumulation across ticks. DEFENSE_GRID_DPS = 2.0 hp/sec at
    // SIM_HZ = 30Hz means 0.0667 hp/tick, which truncates to 0 when cast to i32 —
    // silently disabling the Defense combo. Instead, fire 1 hp of damage every
    // `interval` ticks so the long-run rate matches the intended dps. Uses a
    // Local<u32> counter (deterministic in FixedUpdate — both lockstep clients
    // tick identically).
    *tick_counter = tick_counter.wrapping_add(1);
    let interval = ((SIM_HZ as f32 / DEFENSE_GRID_DPS).round() as u32).max(1);
    if !(*tick_counter).is_multiple_of(interval) { return; }

    for p in buf.particles.iter_mut() {
        if p.owner == 0 { continue; } // don't damage own particles
        // Check if enemy particle is near any defense node
        for def_pos in &defense_positions {
            let d_sq = (p.pos - *def_pos).xz().length_squared();
            if d_sq < defense_range_sq {
                p.hp -= 1;
                break; // only damage from one node
            }
        }
    }
}

/// Debug field tuner: F9 toggles, Up/Down adjusts HP, displays tube scale.
pub(crate) fn field_tuner_system(
    keys: Res<ButtonInput<KeyCode>>,
    mut tuner: ResMut<FieldTuner>,
    mut field: ResMut<WhisperField>,
    tendrils: Query<(&WhisperTendril, &Transform)>,
    mut tuner_text: Query<(&mut Text, &mut Visibility), With<FieldTunerText>>,
) {
    if keys.just_pressed(KeyCode::F9) {
        tuner.active = !tuner.active;
        if tuner.active {
            tuner.target_hp = field.total_hp;
        }
    }

    for (mut text, mut vis) in tuner_text.iter_mut() {
        if !tuner.active {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Visible;

        // Adjust HP
        let step = if keys.pressed(KeyCode::ShiftLeft) { 200.0 } else { 50.0 };
        if keys.just_pressed(KeyCode::ArrowUp) { tuner.target_hp += step; }
        if keys.just_pressed(KeyCode::ArrowDown) { tuner.target_hp = (tuner.target_hp - step).max(0.0); }

        // Scale all cells proportionally to hit the target
        let current = field.total_hp;
        if current > 0.1 && (current - tuner.target_hp).abs() > 0.5 {
            let scale = tuner.target_hp / current;
            for hp in field.cells.values_mut() {
                *hp *= scale;
            }
            field.cells.retain(|_, hp| *hp > 0.01);
            field.total_hp = field.cells.values().sum();
        }

        // Compute field radius and tube scale
        let mut max_dist_sq = 0.0_f32;
        for &(cx, cz) in field.cells.keys() {
            let d = (cx * cx + cz * cz) as f32;
            if d > max_dist_sq { max_dist_sq = d; }
        }
        let field_radius = max_dist_sq.sqrt() * WhisperField::CELL_SIZE;
        let tube_scale = tendrils.iter().next()
            .map(|(_t, tf)| tf.scale.x)
            .unwrap_or(1.0);
        let base_flare = tendrils.iter().next()
            .map(|(t, _)| t.base_flare_radius)
            .unwrap_or(7.5);

        let cell_count = field.cells.len();
        **text = format!(
            "[F9] Field Tuner  |  [Up/Down +Shift]\n\
             HP: {:.0}  |  Cells: {}  |  Radius: {:.1}\n\
             Tube scale: {:.2}x  |  Base flare: {:.1}",
            field.total_hp, cell_count, field_radius,
            tube_scale, base_flare,
        );
    }
}

/// Scale the Whisper tendril to match field radius, react to zone HP,
/// and rebuild mesh so its base sits at the membrane's peak height.
pub(crate) fn whisper_tendril_system(
    field: Res<WhisperField>,
    mut tendrils: Query<(&mut WhisperTendril, &mut Transform, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // Compute the field's approximate radius from its outermost cells
    let mut max_dist_sq = 0.0_f32;
    for &(cx, cz) in field.cells.keys() {
        let d = (cx * cx + cz * cz) as f32;
        if d > max_dist_sq { max_dist_sq = d; }
    }
    let field_radius = max_dist_sq.sqrt() * WhisperField::CELL_SIZE;

    // Tendril base_y: tuned to look right at various HP levels.
    // 50 HP → ~5.0 (raised), 150 → ~6.0, 250 → ~6.5 (perfect), 300+ → capped at ~6.5
    // Uses a curve that rises quickly then flattens.
    let total_hp = field.total_hp;
    let membrane_height = if total_hp < 1.0 {
        2.8
    } else {
        // Narrow range, faster rise at low HP
        // At 50:  3.0 + 0.5*(1-e^-0.63) = 3.0 + 0.24 = 3.24
        // At 100: 3.0 + 0.5*(1-e^-1.25) = 3.0 + 0.36 = 3.36
        // At 250: 3.0 + 0.5*(1-e^-3.13) = 3.0 + 0.48 = 3.48
        // At 300+: caps at 3.5
        (3.0 + 0.5 * (1.0 - (-total_hp / 80.0).exp())).min(3.5)
    };

    // Compute zone HP for the home node (cell 0,0)
    let pump_radius = WHISPER_FIELD_PUMP_RADIUS;
    let mut zone_total = 0.0_f32;
    let mut zone_max = 0.0_f32;
    for dx in -pump_radius..=pump_radius {
        for dz in -pump_radius..=pump_radius {
            if (dx * dx + dz * dz) as f32 > (pump_radius * pump_radius) as f32 { continue; }
            let hp = field.cells.get(&(dx, dz)).copied().unwrap_or(0.0);
            zone_total += hp;
            zone_max += 10.0;
        }
    }
    let zone_ratio = if zone_max > 0.0 { (zone_total / zone_max).clamp(0.0, 1.0) } else { 0.0 };

    // Fixed top: the tube always reaches the same height. Only the base_y moves.
    let fixed_top = 20.0; // constant top height

    for (mut tendril, mut transform, mesh3d) in tendrils.iter_mut() {
        tendril.zone_hp_ratio = zone_ratio;

        // XZ scale tracks field radius; narrows with HP loss; caps to prevent over-flare
        let scale_xz = if tendril.base_flare_radius > 0.1 && field_radius > 0.1 {
            (field_radius / tendril.base_flare_radius).clamp(0.2, 2.0)
        } else {
            1.0
        };
        let hp_scale = 0.3 + zone_ratio * 0.7;
        transform.scale.x = scale_xz * hp_scale;
        transform.scale.z = scale_xz * hp_scale;
        // Y scale stays 1.0 — top stays fixed, only base_y moves via mesh rebuild
        transform.scale.y = 1.0;

        // Rebuild mesh when membrane height changes — adjusts base_y, keeps top constant
        if (membrane_height - tendril.last_base_y).abs() > 0.1 {
            tendril.last_base_y = membrane_height;
            let tube_height = (fixed_top - membrane_height).max(2.0);
            if let Some(mesh) = meshes.get_mut(&mesh3d.0) {
                *mesh = generate_whisper_tendril(
                    0.5, tendril.base_flare_radius, tube_height,
                    membrane_height, 20, 28,
                );
            }
        }
    }
}

pub(crate) fn whisper_rift_animation(
    mut commands: Commands,
    time: Res<Time>,
    mut rift_visuals: Query<(Entity, &mut Transform, &mut WhisperRiftVisual)>,
) {
    let dt = time.delta_secs();
    let bounce_duration = 0.5;

    for (entity, mut transform, mut rift) in rift_visuals.iter_mut() {
        // Capture target scale on first frame
        if rift.timer == 0.0 {
            rift.target_scale = transform.scale;
            transform.scale = rift.target_scale * 1.8; // overshoot
        }

        rift.timer += dt;

        if rift.timer < bounce_duration {
            // Elastic ease: overshoot then settle
            let t = rift.timer / bounce_duration;
            // Damped spring: 1.0 + 0.8 * e^(-6t) * sin(t * 10)
            let bounce = 1.0 + 0.8 * (-6.0 * t).exp() * (t * 10.0).sin();
            transform.scale = rift.target_scale * bounce;
        } else {
            // Done
            transform.scale = rift.target_scale;
            commands.entity(entity).remove::<WhisperRiftVisual>();
        }
    }
}

/// Animate assembly edges: fly from random position to target, rotating and growing.
pub(crate) fn assembly_face_animation(
    constructions: Query<&BuildingConstruction>,
    mut faces: Query<(&AssemblyFace, &mut Transform, &Parent)>,
) {
    for (face, mut transform, parent) in faces.iter_mut() {
        let Ok(construction) = constructions.get(parent.get()) else { continue };

        let total_t = construction.timer;
        // Stagger: each face starts at a slightly different time
        let stagger = (face.face_index as f32 / face.total_faces as f32) * face.duration * 0.5;
        let face_t = ((total_t - stagger) / (face.duration * 0.6)).clamp(0.0, 1.0);

        // Smooth ease-out
        let t = 1.0 - (1.0 - face_t) * (1.0 - face_t);

        // Start position: scattered outward from center, elevated
        let scatter_dir = (face.target_center - construction.target_pos).normalize_or_zero();
        let start_pos = construction.target_pos + scatter_dir * 15.0 + Vec3::Y * 8.0;

        // Lerp position from scattered to final
        let pos = start_pos.lerp(face.target_center, t);

        // Rotation: spinning wildly → settled into target rotation
        let spin_amount = (1.0 - t) * std::f32::consts::TAU * 3.0;
        let spin_axis = scatter_dir.cross(Vec3::Y).normalize_or_zero();
        let spin_rot = if spin_axis.length_squared() > 0.01 {
            Quat::from_axis_angle(spin_axis, spin_amount)
        } else {
            Quat::from_rotation_y(spin_amount)
        };
        let rot = face.target_rotation * spin_rot;

        // Scale: 0 → 1
        let scale = t.max(0.01);

        transform.translation = pos;
        transform.rotation = rot;
        transform.scale = Vec3::splat(scale);
    }
}

/// When a Proof building is placed, displace the 3x3 grid drones under it.
/// Displaced drones become free-flying (grid_node cleared, random velocity).
pub(crate) fn proof_grid_displacement_system(
    mut commands: Commands,
    mut buf: ResMut<SwarmBuffer>,
    new_buildings: Query<(Entity, &Transform, &Owner), With<NeedsGridDisplacement>>,
    mut game_rng: ResMut<crate::net::GameRng>,
    proof_grid: Res<ProofGridTransform>,
) {
    for (entity, tf, owner) in new_buildings.iter() {
        if owner.0 != 0 { continue; }

        // Convert building world position to grid coords for the 4x4 area
        let grid_center = proof_grid.snap_to_node(Vec2::new(tf.translation.x, tf.translation.z));
        let x0 = grid_center.0 - 2;
        let z0 = grid_center.1 - 2;

        for p in buf.particles.iter_mut() {
            if p.owner != 0 { continue; }
            if let Some((gx, gz)) = p.grid_node {
                if gx >= x0 && gx <= x0 + 3 && gz >= z0 && gz <= z0 + 3 {
                    p.grid_node = None;
                    p.mode = DroneMode::Free;
                    let angle = game_rng.range(0.0, std::f32::consts::TAU);
                    p.vel = Vec3::new(angle.cos(), 0.0, angle.sin()) * SWARM_SPEED;
                }
            }
        }

        // Remove the marker
        commands.entity(entity).remove::<NeedsGridDisplacement>();
    }
}

/// Draws faint glowing grid lines between adjacent Proof grid-settled particles,
/// plus occasional bright pulses traveling from home base to edge nodes.
///
/// LOCKSTEP: This system is purely cosmetic (spawns ProofGridLine and
/// ProofGridPulseEntity visual markers only, no game-state mutation). It runs in
/// Update at variable framerate, so it MUST NOT touch the lockstep GameRng — use
/// thread_rng() for pulse jitter. Pulse timing and destinations can differ
/// between clients without affecting simulation.
pub(crate) fn proof_grid_lines_system(
    buf: Res<SwarmBuffer>,
    time: Res<Time>,
    mut commands: Commands,
    existing_lines: Query<Entity, With<ProofGridLine>>,
    existing_pulses: Query<Entity, With<ProofGridPulseEntity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pulses: ResMut<GridPulses>,
    _bases: Query<(&Transform, &Owner), With<HomeBase>>,
    proof_grid: Res<ProofGridTransform>,
) {
    use rand::Rng;
    let dt = time.delta_secs();
    let mut rng = rand::thread_rng();

    // Despawn old visuals
    for e in existing_lines.iter() { commands.entity(e).despawn(); }
    for e in existing_pulses.iter() { commands.entity(e).despawn(); }

    // Collect occupied grid positions from Proof particles
    let mut grid_set: HashSet<(i32, i32)> = HashSet::new();
    for p in buf.particles.iter() {
        if p.owner == 0 {
            if let Some(node) = p.grid_node {
                grid_set.insert(node);
            }
        }
    }

    if grid_set.is_empty() { return; }

    // Proof home base in grid coords = always (0, 0)
    let home_grid = Some((0i32, 0i32));

    // Create shared materials
    let line_mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.3, 0.5, 0.15),
        emissive: LinearRgba::new(0.0, 0.6, 1.0, 1.0) * 3.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let beam_mesh = meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(0.04, 0.04, 1.0)));

    // Draw static grid lines (adjacent pairs, +X and +Z only)
    for &(x, z) in &grid_set {
        let wa = proof_grid.node_world_pos(x, z);
        let a = Vec3::new(wa.x, LAYER_GRID_LINES, wa.y);
        for &(nx, nz) in &[(x + 1, z), (x, z + 1)] {
            if !grid_set.contains(&(nx, nz)) { continue; }
            let wb = proof_grid.node_world_pos(nx, nz);
            let b = Vec3::new(wb.x, LAYER_GRID_LINES, wb.y);
            let mid = (a + b) * 0.5;
            let diff = b - a;
            let dir = diff.normalize();
            commands.spawn((
                Mesh3d(beam_mesh.clone()),
                MeshMaterial3d(line_mat.clone()),
                Transform::from_translation(mid).looking_to(dir, Vec3::Y),
                ProofGridLine,
            ));
        }
    }

    // === Pulse system ===

    // Spawn new pulse occasionally
    pulses.spawn_timer -= dt;
    if pulses.spawn_timer <= 0.0 && pulses.pulses.len() < 5 {
        pulses.spawn_timer = 1.5 + rng.gen_range(0.0..3.0); // every 1.5-4.5 seconds (visual-only: thread_rng is fine)

        if let Some(home) = home_grid {
            // Find edge nodes (grid nodes with at least one empty cardinal neighbor)
            let edge_nodes: Vec<(i32, i32)> = grid_set.iter()
                .filter(|&&(x, z)| {
                    [(-1,0),(1,0),(0,-1),(0,1)].iter()
                        .any(|&(dx, dz)| !grid_set.contains(&(x + dx, z + dz)))
                })
                .copied()
                .collect();

            if !edge_nodes.is_empty() {
                // Pick a random edge node as destination (visual-only: thread_rng is fine)
                let dest_idx = rng.gen_range(0..edge_nodes.len());
                let dest = edge_nodes[dest_idx];

                // BFS from home to dest along the grid
                let path = bfs_grid_path(home, dest, &grid_set);
                if path.len() >= 2 {
                    pulses.pulses.push(GridPulse {
                        path,
                        progress: 0.0,
                        tail_length: 6.0,
                        dead: false,
                    });
                }
            }
        }
    }

    // Advance and render pulses
    let pulse_speed = 15.0; // grid nodes per second
    let pulse_mat_bright = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.2, 0.8, 1.0, 0.8),
        emissive: LinearRgba::new(0.3, 0.9, 1.0, 1.0) * 15.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    for pulse in pulses.pulses.iter_mut() {
        pulse.progress += pulse_speed * dt;

        let path_len = pulse.path.len() as f32;
        // Fade out after reaching the end
        if pulse.progress > path_len + pulse.tail_length {
            pulse.dead = true;
            continue;
        }

        // Render tail segments
        let head = pulse.progress.min(path_len - 0.01);
        let tail_start = (head - pulse.tail_length).max(0.0);

        let seg_start = tail_start.floor() as usize;
        let seg_end = (head.floor() as usize).min(pulse.path.len() - 2);

        for seg in seg_start..=seg_end {
            if seg + 1 >= pulse.path.len() { break; }
            let (gax, gaz) = pulse.path[seg];
            let (gbx, gbz) = pulse.path[seg + 1];
            let wa = proof_grid.node_world_pos(gax, gaz);
            let wb = proof_grid.node_world_pos(gbx, gbz);
            let a = Vec3::new(wa.x, LAYER_PULSES, wa.y);
            let b = Vec3::new(wb.x, LAYER_PULSES, wb.y);

            // Brightness fades along the tail
            let seg_center = seg as f32 + 0.5;
            let fade = ((seg_center - tail_start) / pulse.tail_length).clamp(0.0, 1.0);
            // Also fade after reaching destination
            let end_fade = if pulse.progress > path_len {
                1.0 - ((pulse.progress - path_len) / pulse.tail_length).clamp(0.0, 1.0)
            } else { 1.0 };
            let brightness = fade * end_fade;
            if brightness < 0.01 { continue; }

            let mid = (a + b) * 0.5;
            let diff = b - a;
            let dir = diff.normalize();
            let scale = 0.06 + brightness * 0.08; // thicker at head

            commands.spawn((
                Mesh3d(beam_mesh.clone()),
                MeshMaterial3d(pulse_mat_bright.clone()),
                Transform::from_translation(mid)
                    .looking_to(dir, Vec3::Y)
                    .with_scale(Vec3::new(scale / 0.04, scale / 0.04, 1.0)),
                ProofGridPulseEntity,
            ));
        }
    }

    // Remove dead pulses
    pulses.pulses.retain(|p| !p.dead);
}

/// BFS shortest path between two grid nodes.
fn bfs_grid_path(start: (i32, i32), end: (i32, i32), grid: &HashSet<(i32, i32)>) -> Vec<(i32, i32)> {
    if !grid.contains(&start) || !grid.contains(&end) { return vec![]; }
    if start == end { return vec![start]; }

    let mut visited: HashMap<(i32, i32), (i32, i32)> = HashMap::new();
    visited.insert(start, start);
    let mut frontier = vec![start];

    while !frontier.is_empty() {
        let mut next_frontier = Vec::new();
        for &current in &frontier {
            for &(dx, dz) in &[(-1i32,0),(1,0),(0,-1),(0,1)] {
                let nb = (current.0 + dx, current.1 + dz);
                if !grid.contains(&nb) || visited.contains_key(&nb) { continue; }
                visited.insert(nb, current);
                if nb == end {
                    // Reconstruct path
                    let mut path = vec![end];
                    let mut node = end;
                    while node != start {
                        node = visited[&node];
                        path.push(node);
                    }
                    path.reverse();
                    return path;
                }
                next_frontier.push(nb);
            }
        }
        frontier = next_frontier;
    }

    vec![] // no path found
}

pub(crate) fn proof_grid_overlay_system(
    overlay: Res<OverlayVisible>,
    buf: Res<SwarmBuffer>,
    mut commands: Commands,
    existing: Query<Entity, With<GridOverlayMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Despawn old markers
    for e in existing.iter() {
        commands.entity(e).despawn();
    }
    if !overlay.0 { return; }

    // Build set of occupied Proof grid nodes
    let mut occupied: HashSet<(i32, i32)> = HashSet::new();
    for p in buf.particles.iter() {
        if p.owner == 0 {
            occupied.insert((p.pos.x.round() as i32, p.pos.z.round() as i32));
        }
    }

    // Show 1 marker per 4x4 grid area (every 4th node)
    let mesh = meshes.add(Cuboid::new(3.8, 0.02, 3.8));

    // 3 pre-created materials for performance:
    // Dim (sparse interior, 4-6 particles in 4x4 cell)
    let mat_dim = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.15, 0.3, 0.10),
        emissive: LinearRgba::new(0.0, 0.4, 0.8, 1.0) * 1.5,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    // Normal (interior, 7-9 particles)
    let mat_normal = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.3, 0.5, 0.15),
        emissive: LinearRgba::new(0.0, 0.4, 0.8, 1.0) * 3.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    // Bright frontier (edge of territory, or dense 10+ particles)
    let mat_frontier = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.0, 0.5, 0.6, 0.20),
        emissive: LinearRgba::new(0.2, 0.8, 1.0, 1.0) * 5.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    // First pass: collect all valid 4x4 cells and their particle counts
    let mut cells: Vec<(i32, i32, u32)> = Vec::new();
    let mut cell_set: HashSet<(i32, i32)> = HashSet::new();
    for &(x, z) in &occupied {
        if x % 4 != 0 || z % 4 != 0 { continue; }
        // Check if this 4x4 area has significant coverage
        let mut count: u32 = 0;
        for dx in 0..4 {
            for dz in 0..4 {
                if occupied.contains(&(x + dx, z + dz)) { count += 1; }
            }
        }
        if count < 4 { continue; } // skip very sparse areas
        cells.push((x, z, count));
        cell_set.insert((x, z));
    }

    // Second pass: spawn markers with appropriate material
    for &(x, z, count) in &cells {
        // Frontier detection: a cell is frontier if any cardinal neighbor cell is empty
        let is_frontier =
            !cell_set.contains(&(x - 4, z)) ||
            !cell_set.contains(&(x + 4, z)) ||
            !cell_set.contains(&(x, z - 4)) ||
            !cell_set.contains(&(x, z + 4));

        let mat = if is_frontier {
            mat_frontier.clone()
        } else if count >= 10 {
            mat_normal.clone()
        } else {
            mat_dim.clone()
        };

        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(x as f32 + 1.5, 0.01, z as f32 + 1.5),
            GridOverlayMarker,
        ));
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// AI opponent system (FixedUpdate, after research_system)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn ai_opponent_system(
    mut commands: Commands,
    active: Res<ActivePlayer>,
    mut bases: Query<(Entity, &Transform, &Owner, &mut HomeBase, Has<SwarmSpawner>)>,
    nodes_q: Query<(&Owner, &NetworkNode, &Health)>,
    buildings: Query<(&Transform, &Owner), With<Building>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bubble_mats: ResMut<Assets<crate::bubble::BubbleMaterial>>,
    mut edge_mats: ResMut<Assets<crate::proof_edge::ProofEdgeMaterial>>,
    mut hunger_mats: ResMut<Assets<crate::hunger_mat::HungerMaterial>>,
    hbar: Res<HealthBarMeshes>,
    mut game_rng: ResMut<crate::net::GameRng>,
    role: Res<crate::net::NetRole>,
    _conn: Res<crate::net::NetConnection>,
    ai_flag: Option<Res<AiEnabled>>,
    proof_grid: Res<ProofGridTransform>,
) {
    // Disabled by scenario or multiplayer
    if ai_flag.as_ref().is_some_and(|f| !f.0) { return; }
    if *role != crate::net::NetRole::Offline {
        return;
    }

    // Collect enemy base data before mutable iteration
    struct AiAction {
        entity: Entity,
        team: u8,
        base_pos: Vec3,
        unlock_flag: Option<u8>,
        unlock_cost: f32,
        add_swarm_spawner: bool,
        should_build: bool,
        build_flag: u8,
        effective_cost: f32,
    }

    let mut actions: Vec<AiAction> = Vec::new();

    for (entity, base_tf, owner, home, has_spawner) in bases.iter() {
        if owner.0 == active.team { continue; } // skip player team

        let team = owner.0;

        // Determine next unlock — pick cheapest affordable locked network
        let mut unlock_flag = None;
        let mut unlock_cost = 0.0;
        let faction_nets = faction_unlock(team);
        for &(flag, cost) in faction_nets {
            if home.unlocked_networks & flag != 0 { continue; }
            if home.resources >= cost && (unlock_flag.is_none() || cost < unlock_cost) {
                unlock_flag = Some(flag);
                unlock_cost = cost;
            }
        }

        let all_unlocked = faction_nets.iter().all(|(flag, _)| home.unlocked_networks & *flag != 0);

        // Should we add SwarmSpawner when SWARM is unlocked?
        let add_swarm = !has_spawner && (home.unlocked_networks & NET_SWARM != 0
            || unlock_flag == Some(NET_SWARM));

        // Determine what to build
        let mut should_build = false;
        let mut build_flag = NET_BUILD;
        let mut effective_cost = NODE_COST;
        if all_unlocked {
            // Count nodes by type
            let mut type_counts: HashMap<u8, usize> = HashMap::new();
            let all_flags = [NET_BUILD, NET_RESEARCH, NET_SWARM, NET_MINING, NET_MILITARY, NET_DEFENSE, NET_FACTORY];
            let mut total_nodes: usize = 0;
            for &f in &all_flags {
                type_counts.insert(f, 0);
            }
            for (c_owner, node, health) in nodes_q.iter() {
                if c_owner.0 != team { continue; }
                if health.current <= 0 { continue; }
                total_nodes += 1;
                for &f in &all_flags {
                    if node.network_flags & f != 0 {
                        *type_counts.entry(f).or_insert(0) += 1;
                    }
                }
            }

            // Bulk discount: 20% cost reduction when AI has >3 nodes
            effective_cost = if total_nodes > 3 {
                NODE_COST * 0.8
            } else {
                NODE_COST
            };

            if home.resources >= effective_cost {
                // Priority-based build order:
                // 1. SWARM first (need swarm pressure) — minimum 2
                // 2. MINING (need economy) — minimum 2
                // 3. FACTORY (need units) — minimum 1
                // 4. DEFENSE (need protection) — minimum 1
                // 5. Fall back to fewest-of logic
                let swarm_count = *type_counts.get(&NET_SWARM).unwrap_or(&0);
                let mining_count = *type_counts.get(&NET_MINING).unwrap_or(&0);
                let factory_count = *type_counts.get(&NET_FACTORY).unwrap_or(&0);
                let military_count = *type_counts.get(&NET_MILITARY).unwrap_or(&0);
                let defense_count = *type_counts.get(&NET_DEFENSE).unwrap_or(&0);

                if swarm_count < 2 {
                    build_flag = NET_SWARM;
                } else if mining_count < 2 {
                    build_flag = NET_MINING;
                } else if factory_count < 1 {
                    build_flag = NET_FACTORY;
                } else if military_count < 1 {
                    build_flag = NET_MILITARY;
                } else if defense_count < 1 {
                    build_flag = NET_DEFENSE;
                } else {
                    // All minimums met — fall back to fewest-of logic
                    let mut min_count = usize::MAX;
                    let mut min_flag = NET_BUILD;
                    for &f in &all_flags {
                        let c = *type_counts.get(&f).unwrap_or(&0);
                        if c < min_count {
                            min_count = c;
                            min_flag = f;
                        }
                    }
                    build_flag = min_flag;
                }
                should_build = true;
            }
        }

        actions.push(AiAction {
            entity,
            team,
            base_pos: base_tf.translation,
            unlock_flag,
            unlock_cost,
            add_swarm_spawner: add_swarm && !has_spawner,
            should_build,
            build_flag,
            effective_cost,
        });
    }

    // Now apply actions with mutable access
    for action in &actions {
        // Auto-unlock
        if let Some(flag) = action.unlock_flag {
            if let Ok((_, _, _, mut home, _)) = bases.get_mut(action.entity) {
                if home.resources >= action.unlock_cost {
                    home.resources -= action.unlock_cost;
                    home.unlocked_networks |= flag;
                }
            }
        }

        // Add SwarmSpawner to home base when SWARM unlocked
        if action.add_swarm_spawner {
            // Find an enemy position to target
            let enemy_pos = bases.iter()
                .find(|(_, _, o, _, _)| o.0 != action.team)
                .map(|(_, t, _, _, _)| t.translation)
                .unwrap_or(Vec3::ZERO);
            commands.entity(action.entity).insert(SwarmSpawner { target: enemy_pos, rate: 3 });
        }

        // Auto-build node
        if action.should_build {
            // Check resources again (might have been spent on unlock)
            let Ok((_, _, _, mut home, _)) = bases.get_mut(action.entity) else { continue };
            if home.resources < action.effective_cost { continue; }
            home.resources -= action.effective_cost;

            // Find a position near an existing building
            let connect_sq = NETWORK_CONNECT_RANGE * NETWORK_CONNECT_RANGE;
            let mut candidate_positions: Vec<Vec3> = Vec::new();
            for (tf, o) in buildings.iter() {
                if o.0 != action.team { continue; }
                candidate_positions.push(tf.translation);
            }
            // Also include home base position
            candidate_positions.push(action.base_pos);

            let anchor = if candidate_positions.is_empty() {
                action.base_pos
            } else {
                candidate_positions[(game_rng.next_f32() * candidate_positions.len() as f32) as usize % candidate_positions.len()]
            };

            // Random offset within NETWORK_CONNECT_RANGE
            let angle: f32 = game_rng.range(0.0, std::f32::consts::TAU);
            let dist: f32 = game_rng.range(5.0, NETWORK_CONNECT_RANGE * 0.8);
            let offset = Vec3::new(angle.cos() * dist, 0.0, angle.sin() * dist);
            let mut pos = Vec3::new(anchor.x + offset.x, 0.5, anchor.z + offset.z);
            // Clamp to circular map
            let d = pos.xz().length();
            if d > MAP_RADIUS {
                let dir = pos.xz().normalize_or_zero();
                pos.x = dir.x * MAP_RADIUS;
                pos.z = dir.y * MAP_RADIUS;
            }

            // Verify placement is within connect range of at least one building
            let in_range = candidate_positions.iter().any(|cp| {
                (Vec3::new(cp.x, 0.5, cp.z) - pos).xz().length_squared() < connect_sq
            });
            if !in_range { continue; }

            let enemy_pos = bases.iter()
                .find(|(_, _, o, _, _)| o.0 != action.team)
                .map(|(_, t, _, _, _)| t.translation)
                .unwrap_or(Vec3::ZERO);

            spawn_node(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut bubble_mats,
                &mut edge_mats,
                &mut hunger_mats,
                &hbar,
                pos,
                action.team,
                action.build_flag,
                enemy_pos,
                proof_grid.angle,
                None,
            );
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Hunger cloud overlay (Update)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn hunger_cloud_overlay_system(
    overlay: Res<OverlayVisible>,
    buf: Res<SwarmBuffer>,
    mut commands: Commands,
    existing: Query<Entity, With<HungerOverlayMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for e in existing.iter() {
        commands.entity(e).despawn();
    }
    if !overlay.0 { return; }

    // Build a coarse density grid (4-unit cells) for Hunger particles (owner 1)
    let cell_size = 4.0_f32;
    let mut density: HashMap<(i32, i32), u32> = HashMap::new();
    for p in buf.particles.iter() {
        if p.owner != 1 { continue; }
        let cx = (p.pos.x / cell_size).floor() as i32;
        let cz = (p.pos.z / cell_size).floor() as i32;
        *density.entry((cx, cz)).or_insert(0) += 1;
    }

    // Where density exceeds threshold, place a faint orange ground marker
    let threshold = 5u32;
    let mesh = meshes.add(Cuboid::new(cell_size - 0.2, 0.02, cell_size - 0.2));
    let mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.5, 0.2, 0.0, 0.12),
        emissive: LinearRgba::new(1.0, 0.5, 0.05, 1.0) * 2.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    for (&(cx, cz), &count) in &density {
        if count < threshold { continue; }
        let world_x = cx as f32 * cell_size + cell_size * 0.5;
        let world_z = cz as f32 * cell_size + cell_size * 0.5;
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(world_x, 0.02, world_z),
            HungerOverlayMarker,
        ));
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Whisper HP field simulation
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Whisper field system: multiple fields can merge and split.
///
/// 1. Find all field nodes, group them by connected field regions
/// 2. Each group's centroid is where all its nodes pump HP
/// 3. No per-cell HP cap; higher HP diffuses outward faster
pub(crate) fn whisper_field_system(
    mut field: ResMut<WhisperField>,
    buildings: Query<(&Transform, &Owner, &Health, Option<&HomeBase>, Option<&SwarmSpawner>), With<Building>>,
    _net_state: Res<NetworkState>,
) {
    let dt = 1.0 / SIM_HZ as f32;

    // Auto-detect origin from Whisper home base if not yet set
    if field.origin == Vec2::ZERO {
        for (tf, owner, _health, home, _spawner) in buildings.iter() {
            if owner.0 == 2 && home.is_some() {
                field.origin = Vec2::new(tf.translation.x, tf.translation.z);
                break;
            }
        }
    }

    // 1. Collect all field node cell positions
    let mut field_nodes: Vec<(i32, i32)> = Vec::new();
    for (tf, owner, health, home, spawner) in buildings.iter() {
        if owner.0 != 2 || health.current <= 0 { continue; }
        let has_field = spawner.is_some()
            || home.is_some_and(|h| h.unlocked_networks & NET_SWARM != 0);
        if !has_field { continue; }
        let (cx, cz) = field.world_to_cell(tf.translation.x, tf.translation.z);
        field_nodes.push((cx, cz));
    }

    if field_nodes.is_empty() {
        field.cells.clear();
        field.total_hp = 0.0;
        return;
    }

    // 2. Group nodes by connected field regions (flood-fill on occupied cells)
    let occupied: HashSet<(i32, i32)> = field.cells.keys()
        .filter(|k| field.cells.get(k).copied().unwrap_or(0.0) >= 0.5)
        .copied()
        .collect();

    // Assign each node to a group via flood fill from node cells through occupied cells
    let mut node_group: Vec<usize> = vec![usize::MAX; field_nodes.len()];
    let mut group_count = 0usize;

    for i in 0..field_nodes.len() {
        if node_group[i] != usize::MAX { continue; }
        // BFS from this node through occupied cells to find all connected nodes
        let gid = group_count;
        group_count += 1;
        node_group[i] = gid;

        let mut frontier: Vec<(i32, i32)> = vec![field_nodes[i]];
        let mut visited: HashSet<(i32, i32)> = HashSet::new();
        visited.insert(field_nodes[i]);

        while let Some(cell) = frontier.pop() {
            // Check if any other unassigned node is at this cell
            for j in 0..field_nodes.len() {
                if node_group[j] == usize::MAX && field_nodes[j] == cell {
                    node_group[j] = gid;
                }
            }
            // Expand to occupied neighbors
            for &(dx, dz) in &[(-1i32,0),(1,0),(0,-1),(0,1)] {
                let nb = (cell.0 + dx, cell.1 + dz);
                if visited.contains(&nb) { continue; }
                if !occupied.contains(&nb) { continue; }
                visited.insert(nb);
                frontier.push(nb);
            }
        }

        // Any nodes found during the flood fill are now in this group
        // Also check nodes that are adjacent (within 2 cells) even without field cells connecting yet
        for j in 0..field_nodes.len() {
            if node_group[j] != usize::MAX { continue; }
            let (nx, nz) = field_nodes[j];
            if visited.contains(&(nx, nz))
                || (nx - field_nodes[i].0).abs() <= 2 && (nz - field_nodes[i].1).abs() <= 2
            {
                node_group[j] = gid;
            }
        }
    }

    // Assign any still-ungrouped nodes to their own single-node groups
    for slot in node_group.iter_mut().take(field_nodes.len()) {
        if *slot == usize::MAX {
            *slot = group_count;
            group_count += 1;
        }
    }

    // 3. For each group, compute centroid and pump HP there
    // Single-node groups pump at themselves (isolated field nodes)
    let node_count = field_nodes.len().min(WHISPER_FIELD_PUMP.len() - 1);
    let pump_per_node = WHISPER_FIELD_PUMP[node_count] / field_nodes.len() as f32;

    for gid in 0..group_count {
        let group_nodes: Vec<(i32, i32)> = field_nodes.iter()
            .enumerate()
            .filter(|(i, _)| node_group[*i] == gid)
            .map(|(_, &n)| n)
            .collect();
        if group_nodes.is_empty() { continue; }

        // Single isolated node: pump at itself. Multi-node group: pump at centroid.
        let pump_target = if group_nodes.len() == 1 {
            group_nodes[0]
        } else {
            let cx_sum: f32 = group_nodes.iter().map(|n| n.0 as f32).sum();
            let cz_sum: f32 = group_nodes.iter().map(|n| n.1 as f32).sum();
            let count = group_nodes.len() as f32;
            (
                (cx_sum / count).round() as i32,
                (cz_sum / count).round() as i32,
            )
        };

        let group_pump = pump_per_node * group_nodes.len() as f32 * dt;
        let pump_radius = WHISPER_FIELD_PUMP_RADIUS;

        // Pump HP centered on the centroid
        let mut total_falloff = 0.0_f32;
        for dx in -pump_radius..=pump_radius {
            for dz in -pump_radius..=pump_radius {
                let dist = ((dx * dx + dz * dz) as f32).sqrt();
                if dist <= pump_radius as f32 {
                    total_falloff += 1.0 - dist / (pump_radius as f32 + 1.0);
                }
            }
        }

        for dx in -pump_radius..=pump_radius {
            for dz in -pump_radius..=pump_radius {
                let dist = ((dx * dx + dz * dz) as f32).sqrt();
                if dist > pump_radius as f32 { continue; }
                let falloff = 1.0 - dist / (pump_radius as f32 + 1.0);
                let key = (pump_target.0 + dx, pump_target.1 + dz);
                let (world_x, world_z) = field.cell_to_world(key.0, key.1);
                if world_x * world_x + world_z * world_z > MAP_RADIUS * MAP_RADIUS { continue; }
                let hp = field.cells.entry(key).or_insert(0.0);
                *hp += group_pump * (falloff / total_falloff);
            }
        }
    }

    // 4. Diffuse: HP flows from high to low cells; flow rate proportional to HP.
    //
    // LOCKSTEP: HashMap iteration order is nondeterministic, and f32 addition
    // is not associative, so iterating `field.cells.iter()` directly would
    // compute different deltas on different clients. Collect keys into a Vec,
    // sort, and iterate in sorted order — same pattern as swarm_collision_system
    // uses for its spatial grid.
    let diffuse_rate = WHISPER_FIELD_DIFFUSE_RATE;
    let mut deltas: HashMap<(i32, i32), f32> = HashMap::new();

    let mut cell_keys: Vec<(i32, i32)> = field.cells.keys().copied().collect();
    cell_keys.sort();

    for &(cx, cz) in &cell_keys {
        let hp = field.cells.get(&(cx, cz)).copied().unwrap_or(0.0);
        if hp <= 0.1 { continue; }
        // Flow rate scales with HP — more HP means faster spread
        let share = hp * diffuse_rate * dt;
        for &(dx, dz) in &[(1i32,0),(-1,0),(0,1),(0,-1)] {
            let nb = (cx + dx, cz + dz);
            let (nb_wx, nb_wz) = field.cell_to_world(nb.0, nb.1);
            if nb_wx * nb_wx + nb_wz * nb_wz > MAP_RADIUS * MAP_RADIUS { continue; }
            let nb_hp = field.cells.get(&nb).copied().unwrap_or(0.0);
            if nb_hp < hp {
                let flow = share * 0.25 * ((hp - nb_hp) / hp.max(1.0)); // proportional to difference
                *deltas.entry(nb).or_insert(0.0) += flow;
                *deltas.entry((cx, cz)).or_insert(0.0) -= flow;
            }
        }
    }

    // Apply deltas in sorted order so the f32 accumulation into field.cells is
    // deterministic across clients.
    let mut delta_keys: Vec<(i32, i32)> = deltas.keys().copied().collect();
    delta_keys.sort();
    for key in delta_keys {
        let delta = deltas[&key];
        *field.cells.entry(key).or_insert(0.0) += delta;
    }

    // 5. Node zone equalization: cells under a field node share HP instantly
    let pump_radius = WHISPER_FIELD_PUMP_RADIUS;
    for &(ncx, ncz) in &field_nodes {
        let mut zone_cells: Vec<(i32, i32)> = Vec::new();
        let mut zone_total = 0.0_f32;
        for dx in -pump_radius..=pump_radius {
            for dz in -pump_radius..=pump_radius {
                if (dx * dx + dz * dz) as f32 > (pump_radius * pump_radius) as f32 { continue; }
                let key = (ncx + dx, ncz + dz);
                if let Some(&hp) = field.cells.get(&key) {
                    zone_total += hp;
                    zone_cells.push(key);
                }
            }
        }
        if !zone_cells.is_empty() {
            let avg = zone_total / zone_cells.len() as f32;
            for key in zone_cells {
                field.cells.insert(key, avg);
            }
        }
    }

    // 6. Clean up dead cells.
    // LOCKSTEP: sum values in sorted-key order so the f32 fold is deterministic.
    field.cells.retain(|_, hp| *hp > 0.01);
    let mut total_keys: Vec<(i32, i32)> = field.cells.keys().copied().collect();
    total_keys.sort();
    field.total_hp = total_keys.iter().map(|k| field.cells[k]).sum();
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Whisper fog overlay
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Scale galaxy visuals based on remaining resources in their patch.
pub(crate) fn galaxy_depletion_system(
    patches: Query<(&Transform, &ResourcePatch)>,
    mut galaxies: Query<(&GalaxyVisual, &mut Transform), Without<ResourcePatch>>,
) {
    for (gv, mut tf) in galaxies.iter_mut() {
        // Find the resource patch at this galaxy's center
        let ratio = patches.iter()
            .find(|(ptf, _)| (ptf.translation - gv.patch_center).length_squared() < 1.0)
            .map(|(_, rp)| if rp.initial > 0.0 { rp.remaining / rp.initial } else { 1.0 })
            .unwrap_or(1.0);

        // Scale: 100% at full → 30% at empty
        let scale = gv.base_scale * (0.3 + ratio.clamp(0.0, 1.0) * 0.7);
        tf.scale = Vec3::splat(scale);
    }
}

pub(crate) fn whisper_fog_overlay_system(
    overlay: Res<OverlayVisible>,
    whisper_field: Res<WhisperField>,
    mut commands: Commands,
    existing: Query<Entity, With<WhisperOverlayMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for e in existing.iter() {
        commands.entity(e).despawn();
    }
    if !overlay.0 { return; }

    let _cell_size = 4.0_f32;
    let density: HashMap<(i32, i32), u32> = whisper_field.cells.iter()
        .filter(|(_, &hp)| hp >= 1.0)
        .map(|(&k, &hp)| (k, hp as u32))
        .collect();

    let threshold = 1u32;
    // Slightly larger marker (4.5) to reflect ethereal, spreading nature
    let mesh = meshes.add(Cuboid::new(4.5, 0.02, 4.5));
    let mat = materials.add(StandardMaterial {
        base_color: Color::linear_rgba(0.4, 0.1, 0.6, 0.2),
        emissive: LinearRgba::new(0.6, 0.2, 1.0, 1.0) * 3.0,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    for (&(cx, cz), &count) in &density {
        if count < threshold { continue; }
        let (world_x, world_z) = whisper_field.cell_to_world(cx, cz);
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(world_x, 0.02, world_z),
            WhisperOverlayMarker,
        ));
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Game result (win/lose detection)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn game_result_system(
    home_bases: Query<(&Owner, &Health), With<HomeBase>>,
    active_player: Res<ActivePlayer>,
    mut game_result: ResMut<GameResult>,
) {
    if game_result.decided { return; }

    let player_team = active_player.team;
    let mut player_alive = false;
    let mut any_enemy = false;
    let mut all_enemies_dead = true;

    for (owner, health) in home_bases.iter() {
        if owner.0 == player_team {
            if health.current > 0 {
                player_alive = true;
            }
        } else {
            any_enemy = true;
            if health.current > 0 {
                all_enemies_dead = false;
            }
        }
    }

    // Player's home base destroyed → defeat
    if !player_alive {
        game_result.decided = true;
        game_result.message = "DEFEAT — Your home base has fallen!".to_string();
        return;
    }

    // All enemy home bases destroyed → victory
    if any_enemy && all_enemies_dead {
        game_result.decided = true;
        game_result.message = "VICTORY — All enemy bases destroyed!".to_string();
    }
}

pub(crate) fn game_result_display_system(
    game_result: Res<GameResult>,
    mut commands: Commands,
    existing: Query<Entity, With<GameResultText>>,
) {
    if !game_result.decided { return; }
    // Only spawn once
    if !existing.is_empty() { return; }

    commands.spawn((
        Text::new(game_result.message.clone()),
        TextFont {
            font_size: 72.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(40.0),
            ..default()
        },
        GameResultText,
    ));
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Selection ring — glowing ground ring under selected entities
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn selection_ring_system(
    mut commands: Commands,
    selected_query: Query<(&GlobalTransform, Has<Building>), With<Selected>>,
    ring_query: Query<Entity, With<SelectionRing>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Despawn old rings
    for ring_entity in ring_query.iter() {
        commands.entity(ring_entity).despawn();
    }

    // Spawn new rings for each selected entity
    for (global_transform, is_building) in selected_query.iter() {
        let pos = global_transform.translation();
        let radius = if is_building { 4.0 } else { 2.0 };

        let ring_mesh = meshes.add(Mesh::from(bevy::math::primitives::Torus::new(radius * 0.85, radius)));
        let ring_mat = materials.add(StandardMaterial {
            base_color: Color::linear_rgba(0.0, 1.0, 0.3, 0.35),
            emissive: LinearRgba::new(0.0, 1.0, 0.3, 1.0) * 8.0,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });

        commands.spawn((
            Mesh3d(ring_mesh),
            MeshMaterial3d(ring_mat),
            Transform::from_xyz(pos.x, 0.05, pos.z)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            SelectionRing,
        ));
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Faction visual polish
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Hunger (owner 1) buildings pulse with an organic breathing animation.
/// HomeBase: uniform breathing. NetworkNode: non-uniform per-axis wobble.
pub(crate) fn hunger_pulse_system(
    time: Res<Time>,
    mut query: Query<(Entity, &Owner, &mut Transform, Has<HomeBase>, Has<NetworkNode>)>,
) {
    let t = time.elapsed_secs();

    for (entity, owner, mut transform, is_home, is_node) in query.iter_mut() {
        if owner.0 != 1 {
            continue;
        }

        if is_home {
            let s = 1.0 + 0.08 * (t * 2.0).sin();
            transform.scale = Vec3::splat(s);
        } else if is_node {
            let seed = entity.index() as f32;
            let sx = 1.0 + 0.06 * (t * 2.5 + seed * 0.1).sin();
            let sy = 0.4 + 0.04 * (t * 1.8 + seed * 0.2).sin();
            let sz = 1.0 + 0.06 * (t * 3.0 + seed * 0.3).sin();
            transform.scale = Vec3::new(sx, sy, sz);
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Balance testing systems
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Balance auto-start: when in balance mode, skip menu and go straight to Playing
/// with the named scenario. Runs once when state is Menu.
pub(crate) fn balance_auto_start(
    config: Res<HeadlessConfig>,
    state: Res<State<GamePhase>>,
    mut next_state: ResMut<NextState<GamePhase>>,
    mut role: ResMut<crate::net::NetRole>,
    mut selected: ResMut<SelectedScenario>,
    mut game_rng: ResMut<crate::net::GameRng>,
    mut metrics: ResMut<BalanceMetrics>,
) {
    if config.balance_scenario.is_empty() { return; }
    if *state.get() != GamePhase::Menu { return; }

    // Find the scenario by name
    let scenarios = crate::scenarios::all_scenarios();
    let idx = scenarios.iter().position(|s| s.name == config.balance_scenario);
    let Some(idx) = idx else {
        eprintln!("ERROR: balance scenario '{}' not found. Available: {}",
            config.balance_scenario,
            scenarios.iter().map(|s| s.name).collect::<Vec<_>>().join(", "));
        std::process::exit(1);
    };

    selected.index = idx;
    *role = crate::net::NetRole::Offline;
    *game_rng = crate::net::GameRng::new(config.balance_seed);

    // Initialize metrics
    metrics.scenario = config.balance_scenario.clone();
    metrics.seed = config.balance_seed;

    info!("[BALANCE] Starting scenario '{}' with seed={} max_ticks={}",
        config.balance_scenario, config.balance_seed, config.max_ticks);

    next_state.set(GamePhase::Playing);
}

/// Samples a BalanceCheckpoint from current game state.
fn sample_balance_checkpoint(
    tick: u64,
    buf: &SwarmBuffer,
    field: &WhisperField,
    bases: &Query<(&Owner, &Health), With<HomeBase>>,
    buildings: &Query<&Owner, With<Building>>,
) -> BalanceCheckpoint {
    let mut teams = [TeamSnapshot::default(), TeamSnapshot::default(), TeamSnapshot::default()];

    // Count swarm particles per team
    for p in &buf.particles {
        let t = p.owner.min(2) as usize;
        teams[t].swarm_count += 1;
    }

    // Whisper field metrics (team 2 only)
    teams[2].field_hp = field.total_hp;
    teams[2].field_cells = field.cells.len();

    // Home base HP per team
    for (owner, health) in bases.iter() {
        let t = owner.0.min(2) as usize;
        teams[t].home_hp = health.current;
    }

    // Building count per team
    for owner in buildings.iter() {
        let t = owner.0.min(2) as usize;
        teams[t].building_count += 1;
    }

    BalanceCheckpoint { tick, teams }
}

/// Periodically samples game state into BalanceMetrics checkpoints.
pub(crate) fn balance_metrics_system(
    config: Res<HeadlessConfig>,
    input_buf: Res<crate::net::InputBuffer>,
    buf: Res<SwarmBuffer>,
    field: Res<WhisperField>,
    bases: Query<(&Owner, &Health), With<HomeBase>>,
    buildings: Query<&Owner, With<Building>>,
    mut metrics: ResMut<BalanceMetrics>,
) {
    if config.balance_scenario.is_empty() { return; }

    let tick = input_buf.current_tick;
    if tick == 0 { return; }
    if !tick.is_multiple_of(300) { return; }

    let checkpoint = sample_balance_checkpoint(tick, &buf, &field, &bases, &buildings);
    metrics.checkpoints.push(checkpoint);
}

/// Exits the app when max_ticks is reached, printing final metrics as JSON.
pub(crate) fn balance_exit_system(
    config: Res<HeadlessConfig>,
    input_buf: Res<crate::net::InputBuffer>,
    buf: Res<SwarmBuffer>,
    field: Res<WhisperField>,
    bases: Query<(&Owner, &Health), With<HomeBase>>,
    buildings: Query<&Owner, With<Building>>,
    mut metrics: ResMut<BalanceMetrics>,
) {
    if config.balance_scenario.is_empty() { return; }
    if config.max_ticks == 0 { return; }

    let tick = input_buf.current_tick;
    if tick < config.max_ticks { return; }

    // Take final checkpoint
    let final_checkpoint = sample_balance_checkpoint(tick, &buf, &field, &bases, &buildings);
    metrics.checkpoints.push(final_checkpoint);

    // Serialize and print to stdout (println, not info!, so it's parseable)
    match serde_json::to_string_pretty(&*metrics) {
        Ok(json) => println!("{}", json),
        Err(e) => eprintln!("ERROR: failed to serialize balance metrics: {}", e),
    }

    std::process::exit(0);
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Return to menu
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Escape returns to menu when not in build/unlock mode.
/// Must run BEFORE build_system so it sees the mode state before Escape cancels it.
pub(crate) fn escape_to_menu_system(
    keys: Res<ButtonInput<KeyCode>>,
    build_mode: Res<BuildMode>,
    mut next_state: ResMut<NextState<GamePhase>>,
) {
    if !keys.just_pressed(KeyCode::Escape) { return; }
    if build_mode.active || build_mode.unlock_mode { return; }
    next_state.set(GamePhase::Menu);
}

/// Despawn all game entities when leaving Playing.
pub(crate) fn cleanup_game_entities(
    mut commands: Commands,
    entities: Query<Entity, (Without<Camera3d>, Without<bevy::window::Window>)>,
) {
    for entity in entities.iter() {
        commands.entity(entity).despawn_recursive();
    }
}

/// Reset all game resources to defaults when leaving Playing.
pub(crate) fn cleanup_game_resources(
    mut swarm_buf: ResMut<SwarmBuffer>,
    mut flash_buf: ResMut<FlashBuffer>,
    mut debris_buf: ResMut<DebrisBuffer>,
    mut gather_buf: ResMut<GatherBuffer>,
    mut spatial: ResMut<SpatialGrid>,
    mut walls: ResMut<SwarmWalls>,
    mut net_state: ResMut<NetworkState>,
    mut field: ResMut<WhisperField>,
    mut rage: ResMut<WhisperRage>,
    mut result: ResMut<GameResult>,
    mut build_mode: ResMut<BuildMode>,
    mut feedback: ResMut<HungerFeedback>,
    mut pulses: ResMut<GridPulses>,
    mut input_buf: ResMut<crate::net::InputBuffer>,
    mut tuner: ResMut<FieldTuner>,
    mut tracker: ResMut<ResourceTracker>,
) {
    *swarm_buf = SwarmBuffer::default();
    *flash_buf = FlashBuffer::default();
    *debris_buf = DebrisBuffer::default();
    *gather_buf = GatherBuffer::default();
    *spatial = SpatialGrid::default();
    *walls = SwarmWalls::default();
    *net_state = NetworkState::default();
    *field = WhisperField::default();
    *rage = WhisperRage::default();
    *result = GameResult::default();
    *build_mode = BuildMode::default();
    *feedback = HungerFeedback::default();
    *pulses = GridPulses::default();
    *input_buf = crate::net::InputBuffer::default();
    *tuner = FieldTuner::default();
    *tracker = ResourceTracker::default();
}
