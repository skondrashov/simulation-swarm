use bevy::prelude::*;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::window::PrimaryWindow;
use rand::Rng;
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

pub(crate) fn net_flag_name(flag: u8) -> &'static str {
    match flag {
        NET_BUILD => "Build",
        NET_RESEARCH => "Research",
        NET_SWARM => "Swarm",
        NET_MINING => "Mining",
        NET_DEFENSE => "Defense",
        NET_FACTORY => "Factory",
        NET_MILITARY => "Military",
        _ => "???",
    }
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
) {
    // For each unfilled wall slot, find the nearest non-wall particle of same team
    // and redirect it to the slot
    for slot in walls.slots.iter_mut() {
        if slot.filled { continue; }

        let mut best_idx: Option<usize> = None;
        let mut best_dist = f32::MAX;

        for (i, p) in buf.particles.iter().enumerate() {
            if p.owner != slot.owner { continue; }
            if p.is_wall { continue; }
            let d = (p.pos - slot.pos).length_squared();
            if d < best_dist {
                best_dist = d;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            let p = &mut buf.particles[idx];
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
                let dir = to_slot.normalize_or_zero();
                p.vel = dir * SWARM_SPEED;
            }
        }
    }

    // Age unfilled slots and remove expired ones (3s timeout)
    let dt = 1.0 / SIM_HZ as f32;
    for slot in walls.slots.iter_mut() {
        if !slot.filled {
            slot.age += dt;
        }
    }

    // Clean up filled slots whose particle died
    for slot in walls.slots.iter_mut() {
        if !slot.filled { continue; }
        let has_wall_particle = buf.particles.iter().any(|p| {
            p.is_wall && p.owner == slot.owner
                && (p.pos - slot.pos).length_squared() < 1.0
        });
        if !has_wall_particle {
            slot.filled = false;
        }
    }

    // Remove expired unfilled slots
    walls.slots.retain(|s| s.filled || s.age < 3.0);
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

    // Count existing particles per team
    let mut team_particle_count = [0usize; 3];
    for p in &buf.particles {
        let o = p.owner as usize;
        if o < 3 { team_particle_count[o] += 1; }
    }

    let team_cap = [
        team_spawner_count[0] * SWARM_CAP_PER_BUILDING,
        team_spawner_count[1] * SWARM_CAP_PER_BUILDING,
        team_spawner_count[2] * SWARM_CAP_PER_BUILDING * 2, // Whisper: 2x cap for fog
    ];

    for (entity, transform, spawner, owner, health) in spawners.iter() {
        let o = owner.0 as usize;
        if o >= 3 { continue; }
        if health.current <= 0 { continue; }

        // Combo effects on swarm particles
        let base_hp = if owner.0 == 2 { 5 } else { SWARM_HP }; // Whisper: 5 HP, tanky but no damage
        let effective = net_state.combo_map.get(&entity).copied().unwrap_or(0);
        let mut combo_hp = base_hp;
        // SWARM + DEFENSE → tougher particles (+2 HP)
        if effective & NET_SWARM != 0 && effective & NET_DEFENSE != 0 {
            combo_hp += 2;
        }
        // RESEARCH + SWARM → researched particles (+1 HP)
        if effective & NET_RESEARCH != 0 && effective & NET_SWARM != 0 {
            combo_hp += 1;
        }

        let origin = transform.translation;

        // Faction-specific spawn rate adjustments
        let base_rate = match owner.0 {
            1 => {
                // Hunger consume-and-grow: killing boosts spawn rate
                let multiplier = (1 + hunger_feedback.kills_this_tick[1] / 50).min(3) as usize;
                spawner.rate * multiplier
            }
            2 => spawner.rate * 3, // Whisper: 3x spawn rate for fog
            _ => spawner.rate,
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
) {
    let dt = 1.0 / SIM_HZ as f32;
    let half = MAP_SIZE * 0.5;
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

    for (idx, steerer) in faction_behaviors.factions.iter_mut().enumerate() {
        steerer.prepare_tick(&buf.particles, &building_data[idx], &walls.slots);
    }

    // Snapshot Proof territory for territory effects (denial + healing)
    let proof_territory = faction_behaviors.proof_territory().clone();
    // Snapshot Whisper fog density for attrition effects
    let whisper_fog = faction_behaviors.whisper_fog().clone();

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

    let mut i = 0;
    while i < buf.particles.len() {
        // Read particle state into locals (avoids holding &mut across grid lookups)
        let pos = buf.particles[i].pos;
        let vel = buf.particles[i].vel;
        let owner = buf.particles[i].owner;
        let is_wall = buf.particles[i].is_wall;

        // Wall particles: stationary, no lifetime decay, no steering
        if is_wall {
            if buf.particles[i].hp <= 0 {
                buf.particles.swap_remove(i);
                continue;
            }
            i += 1;
            continue;
        }

        // --- Enemy check (all factions need hit detection) ---
        let mut nearest_dist_sq = f32::MAX;
        let mut nearest_pos: Option<Vec3> = None;
        let mut hit_entity: Option<(Entity, bool)> = None;

        for &(entity, t_owner, tpos, shielded) in &target_snapshot {
            if t_owner == owner { continue; }
            let dx = tpos.x - pos.x;
            let dz = tpos.z - pos.z;
            let d_sq = dx * dx + dz * dz;
            if d_sq < nearest_dist_sq {
                nearest_dist_sq = d_sq;
                nearest_pos = Some(tpos);
                if d_sq < hit_sq {
                    hit_entity = Some((entity, shielded));
                }
            }
        }

        // --- Nearby enemy swarm search (shared by all factions) ---
        let pcx = (pos.x / COLLISION_CELL).floor() as i32;
        let pcz = (pos.z / COLLISION_CELL).floor() as i32;
        let mut nearest_swarm_pos: Option<Vec3> = None;

        'swarm_search: for ddx in -1..=1 {
            for ddz in -1..=1 {
                if let Some(indices) = grid.cells.get(&(pcx + ddx, pcz + ddz)) {
                    for &idx in indices {
                        if idx == i { continue; }
                        let (spos, sowner) = swarm_snapshot[idx];
                        if sowner == owner { continue; }
                        nearest_swarm_pos = Some(spos);
                        break 'swarm_search;
                    }
                }
            }
        }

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

        // Apply grid_node_update
        if let Some(node_opt) = result.grid_node_update {
            buf.particles[i].grid_node = node_opt;
        }

        // Apply lifetime penalty
        if result.lifetime_penalty > 0.0 {
            buf.particles[i].lifetime -= dt * result.lifetime_penalty;
        }

        // Snap position if Proof particle arrived at grid node
        if owner == 0 {
            if let Some((gx, gz)) = buf.particles[i].grid_node {
                let target_pos = Vec3::new(gx as f32, pos.y, gz as f32);
                let to_node = target_pos - pos;
                let dist = to_node.xz().length();
                if dist < 0.1 {
                    buf.particles[i].pos.x = gx as f32;
                    buf.particles[i].pos.z = gz as f32;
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

        // Whisper fog attrition: enemy particles in dense fog decay faster
        if owner != 2 {
            let fog_cx = (p.pos.x / 4.0).floor() as i32; // WHISPER_DENSITY_CELL = 4.0
            let fog_cz = (p.pos.z / 4.0).floor() as i32;
            let fog_density = whisper_fog.get(&(fog_cx, fog_cz)).copied().unwrap_or(0);
            if fog_density >= 3 {
                // In Whisper fog: lose lifetime 2x faster + slight speed penalty
                p.lifetime -= dt * 2.0;
                p.vel *= 0.85;
            }
        }

        p.pos += p.vel * dt;
        let do_decay = if o_idx < 3 { faction_behaviors.factions[o_idx].decay_lifetime() } else { true };
        if do_decay { p.lifetime -= dt; }
        p.pos.y = p.pos.y.max(0.15);
        p.pos.x = p.pos.x.clamp(-half, half);
        p.pos.z = p.pos.z.clamp(-half, half);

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
) {
    // Reset per-tick kill counters
    hunger_feedback.kills_this_tick = [0; 3];
    hunger_feedback.fight_hotspots.clear();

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
                        pushback_vel[ib] = pushback_vel[ib] + pushback;
                    } else if b_owner == 2 {
                        // b is Whisper: takes damage but doesn't deal any
                        damage[ib] += 1;
                        damaged_by[ib] |= 1 << team_a_id;
                        let pushback = (pa - pb).normalize_or_zero() * SWARM_SPEED * 0.5;
                        pushback_vel[ia] = pushback_vel[ia] + pushback;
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
            let removed_idx = i;
            buf.particles.swap_remove(removed_idx);
            // Also swap the damaged_by entry to keep indices in sync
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
            p.pos.y = 0.1;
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
    let mut p2_positions: Vec<Vec3> = Vec::new();

    for p in &buf.particles {
        match p.owner {
            0 => p0_data.push((p.pos, p.grid_node)),
            1 => p1_positions.push(p.pos),
            _ => p2_positions.push(p.pos),
        }
    }

    for (sre, mut transform, mut vis) in render_entities.iter_mut() {
        if sre.index < third_pool {
            // Proof particles (owner 0)
            let local = sre.index;
            if local < p0_data.len() {
                let (pos, grid_node) = p0_data[local];
                transform.translation = pos;
                // Task 4: Proof grid particles get slow rotation
                if grid_node.is_some() {
                    transform.rotation = Quat::from_rotation_y(t * 0.5 + pos.x + pos.z);
                } else {
                    transform.rotation = Quat::IDENTITY;
                }
                transform.scale = Vec3::ONE;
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
            // Whisper particles (owner 2)
            let local = sre.index - third_pool * 2;
            if local < p2_positions.len() {
                let pos = p2_positions[local];
                transform.translation = pos;
                // Task 2: Whisper shimmer — firefly twinkle effect
                let phase = pos.x * 3.0 + pos.z * 2.0 + t * 5.0;
                let s = 0.7 + 0.5 * phase.sin().abs();
                transform.scale = Vec3::splat(s);
                // Wispy drift: slight position wobble from phase
                transform.translation += Vec3::new(
                    (phase * 1.3).sin() * 0.1,
                    0.0,
                    (phase * 0.9).cos() * 0.1,
                );
                // Spinning wisps
                transform.rotation = Quat::from_rotation_y(phase * 0.3);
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
    mut scroll_events: EventReader<MouseWheel>,
    time: Res<Time>,
    mut cam: ResMut<CameraController>,
) {
    let dt = time.delta_secs();

    let mut pan = Vec3::ZERO;
    let fwd = Vec3::new(-cam.yaw.sin(), 0.0, -cam.yaw.cos());
    let right = Vec3::new(fwd.z, 0.0, -fwd.x);

    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        pan += fwd;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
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

    let bound = MAP_SIZE * 0.6;
    cam.target_pos.x = cam.target_pos.x.clamp(-bound, bound);
    cam.target_pos.z = cam.target_pos.z.clamp(-bound, bound);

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
                    let wx = pos.x;
                    let wz = pos.z;
                    walls.slots.push(WallSlot {
                        pos: Vec3::new(wx, 0.3, wz),
                        owner: active.team,
                        filled: false,
                        age: 0.0,
                    });
                    new_wall_positions.push((wx, wz));
                }
            }
        }

        // Record command for network sync
        if *role != NetRole::Offline && !new_wall_positions.is_empty() {
            input_buf.pending_commands.push(GameCommand::PlaceWall {
                slots: new_wall_positions,
            });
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
) {
    if keys.just_pressed(KeyCode::Tab) {
        overlay.0 = !overlay.0;
    }
    let mut switched = false;
    if keys.just_pressed(KeyCode::F1) && active.team != 0 {
        active.team = 0;
        switched = true;
    }
    if keys.just_pressed(KeyCode::F2) && active.team != 1 {
        active.team = 1;
        switched = true;
    }
    if switched {
        for e in selected_q.iter() {
            commands.entity(e).remove::<Selected>();
        }
        // Snap camera to active player's base
        cam.target_pos = match active.team {
            0 => Vec3::new(-30.0, 0.0, 28.0),
            _ => Vec3::new(30.0, 0.0, 28.0),
        };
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
        let has_selection = !selected_q.is_empty();
        for (entity, mut unit, _, owner) in units.iter_mut() {
            if owner.0 != active.team { continue; }
            if has_selection && !selected_q.contains(entity) { continue; }
            unit.move_target = Some(ground_pos);
        }
        // Record command for network sync
        if *role != NetRole::Offline {
            input_buf.pending_commands.push(GameCommand::MoveUnits {
                target_x: ground_pos.x,
                target_z: ground_pos.z,
            });
        }
    }
}

pub(crate) fn spawn_colossus(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    hbar: &HealthBarMeshes,
    pos: Vec3,
    owner: u8,
    flag: u8,
    enemy_pos: Vec3,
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

    // Faction-specific mesh: Proof=cuboid, Hunger=flattened sphere, Whisper=thin disc
    let mesh = match owner {
        0 => meshes.add(Mesh::from(bevy::math::primitives::Cuboid::new(3.0, 1.0, 3.0))),
        1 => meshes.add(Mesh::from(bevy::math::primitives::Sphere::new(2.5))),
        _ => meshes.add(Mesh::from(bevy::math::primitives::Cylinder::new(3.0, 0.5))),
    };

    // Faction-specific material: Whisper gets alpha-blended ethereal look
    let mat = if owner == 2 {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgba(r * 0.3, g * 0.3, b * 0.3, 0.5),
            emissive: LinearRgba::new(r, g, b, 1.0) * 10.0,
            perceptual_roughness: 0.6,
            metallic: 0.3,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })
    } else {
        materials.add(StandardMaterial {
            base_color: Color::linear_rgb(r * 0.3, g * 0.3, b * 0.3),
            emissive: LinearRgba::new(r, g, b, 1.0) * 10.0,
            perceptual_roughness: 0.6,
            metallic: 0.3,
            ..default()
        })
    };

    // Hunger gets non-uniform scale to flatten the sphere into a blob
    let transform = if owner == 1 {
        Transform::from_translation(pos).with_scale(Vec3::new(1.0, 0.4, 1.0))
    } else {
        Transform::from_translation(pos)
    };

    let entity = commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        transform,
        Building, Owner(owner),
        Health { current: 800, max: 800 },
        Colossus { network_flags: flag, level: 1 },
    )).id();

    // Add role-specific components
    if flag & NET_SWARM != 0 {
        commands.entity(entity).insert(SwarmSpawner { target: enemy_pos, rate: COLOSSUS_SWARM_RATE });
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

    entity
}

pub(crate) fn build_system(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &Transform), With<Camera3d>>,
    active: Res<ActivePlayer>,
    mut build_mode: ResMut<BuildMode>,
    mut bases: Query<(Entity, &Transform, &Owner, &mut HomeBase)>,
    buildings: Query<(&Transform, &Owner), With<Building>>,
    buf: Res<SwarmBuffer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    hbar: Res<HealthBarMeshes>,
    selected_q: Query<Entity, (With<Selected>, With<HomeBase>)>,
    role: Res<NetRole>,
    mut input_buf: ResMut<InputBuffer>,
) {
    let home_selected = !selected_q.is_empty();

    // Esc: cancel build mode
    if keys.just_pressed(KeyCode::Escape) {
        build_mode.active = false;
    }

    // U: unlock next network type (when home base selected)
    if keys.just_pressed(KeyCode::KeyU) && home_selected {
        // Snapshot enemy pos and home entity before mutable borrow
        let enemy_pos = bases.iter()
            .find(|(_, _, o, _)| o.0 != active.team)
            .map(|(_, t, _, _)| t.translation)
            .unwrap_or(Vec3::ZERO);
        let home_entity = bases.iter()
            .find(|(_, _, o, _)| o.0 == active.team)
            .map(|(e, _, _, _)| e);

        for (_, _, owner, mut home) in bases.iter_mut() {
            if owner.0 != active.team { continue; }
            for &(flag, cost) in &UNLOCK_ORDER {
                if home.unlocked_networks & flag != 0 { continue; }
                if home.resources >= cost {
                    home.resources -= cost;
                    home.unlocked_networks |= flag;
                    if flag == NET_SWARM {
                        if let Some(he) = home_entity {
                            commands.entity(he).insert(SwarmSpawner { target: enemy_pos, rate: 3 });
                        }
                    }
                }
                break;
            }
        }
        // Record command for network sync
        if *role != NetRole::Offline {
            input_buf.pending_commands.push(GameCommand::UnlockNetwork);
        }
    }

    // B: toggle build mode (when home base selected)
    if keys.just_pressed(KeyCode::KeyB) && home_selected {
        build_mode.active = !build_mode.active;
        if build_mode.active && build_mode.selected_flag == 0 {
            // Default to BUILD
            build_mode.selected_flag = NET_BUILD;
        }
    }

    if !build_mode.active { return; }

    // Number keys select colossus type (only unlocked types)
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

    // Left-click: place colossus
    if !mouse_buttons.just_pressed(MouseButton::Left) { return; }
    let Ok(window) = windows.get_single() else { return };
    let Ok((camera, cam_transform)) = camera_q.get_single() else { return };
    let Some(cursor_pos) = window.cursor_position() else { return };
    let Some(ground_pos) = ray_ground_intersect(cam_transform, camera, cursor_pos, window) else {
        return;
    };

    // Check resources
    let Some((_, _, _, mut home)) = bases.iter_mut().find(|(_, _, o, _)| o.0 == active.team) else {
        return;
    };
    if home.resources < COLOSSUS_COST { return; }

    // Check placement validity
    if active.team == 0 {
        // Proof: must place on or adjacent to the swarm grid
        let node = (ground_pos.x.round() as i32, ground_pos.z.round() as i32);
        let mut grid_occupied: HashSet<(i32, i32)> = HashSet::new();
        for p in buf.particles.iter() {
            if p.owner == 0 {
                grid_occupied.insert((p.pos.x.round() as i32, p.pos.z.round() as i32));
            }
        }
        // Also count existing buildings as grid nodes
        for (tf, o) in buildings.iter() {
            if o.0 == 0 {
                grid_occupied.insert((tf.translation.x.round() as i32, tf.translation.z.round() as i32));
            }
        }
        let on_grid = grid_occupied.contains(&node) || (-1..=1_i32).any(|dx| {
            (-1..=1_i32).any(|dz| (dx != 0 || dz != 0) && grid_occupied.contains(&(node.0 + dx, node.1 + dz)))
        });
        if !on_grid { return; }
    } else {
        // Other factions: within connect range of existing building
        let connect_sq = NETWORK_CONNECT_RANGE * NETWORK_CONNECT_RANGE;
        let in_range = buildings.iter().any(|(tf, o)| {
            o.0 == active.team
                && (tf.translation - ground_pos).xz().length_squared() < connect_sq
        });
        if !in_range { return; }
    }

    home.resources -= COLOSSUS_COST;
    let flag = build_mode.selected_flag;

    let enemy_pos = bases.iter()
        .find(|(_, _, o, _)| o.0 != active.team)
        .map(|(_, t, _, _)| t.translation)
        .unwrap_or(Vec3::ZERO);

    let pos = Vec3::new(ground_pos.x, 0.5, ground_pos.z);
    spawn_colossus(&mut commands, &mut meshes, &mut materials, &hbar, pos, active.team, flag, enemy_pos);

    // Record command for network sync
    if *role != NetRole::Offline {
        input_buf.pending_commands.push(GameCommand::PlaceColossus {
            x: pos.x,
            z: pos.z,
            network_flag: flag,
        });
    }
}

pub(crate) fn selection_info_system(
    selected_q: Query<(
        &Health,
        &Owner,
        Option<&HomeBase>,
        Option<&Colossus>,
        Option<&SwarmSpawner>,
        Option<&SwarmClearer>,
        Option<&UnitAttacker>,
        Option<&LineSweeper>,
        Option<&Building>,
    ), With<Selected>>,
    build_mode: Res<BuildMode>,
    mut info_q: Query<&mut Text, With<SelectionInfoText>>,
) {
    let Ok(mut text) = info_q.get_single_mut() else { return };

    // Build mode overlay
    if build_mode.active {
        let type_name = net_flag_name(build_mode.selected_flag);
        **text = format!(
            "BUILD MODE\nPlacing: {} Colossus\nCost: {:.0}\n1-7: Select type\nClick: Place | Esc: Cancel",
            type_name, COLOSSUS_COST,
        );
        return;
    }

    let Ok((health, owner, home, colossus, spawner, clearer, attacker, linesweep, building)) =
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

    if let Some(c) = colossus {
        let mut flags = Vec::new();
        if c.network_flags & NET_BUILD != 0 { flags.push("Build"); }
        if c.network_flags & NET_RESEARCH != 0 { flags.push("Research"); }
        if c.network_flags & NET_SWARM != 0 { flags.push("Swarm"); }
        if c.network_flags & NET_MINING != 0 { flags.push("Mining"); }
        if c.network_flags & NET_MILITARY != 0 { flags.push("Military"); }
        if c.network_flags & NET_DEFENSE != 0 { flags.push("Defense"); }
        if c.network_flags & NET_FACTORY != 0 { flags.push("Factory"); }
        **text = format!(
            "[{}] Colossus ({})\nHP: {}/{}",
            team_name, flags.join("+"),
            health.current, health.max,
        );
        return;
    }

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
        info += &format!("\nResources: {:.0} | Research: {:.0}", home.resources, home.research_progress);
        // Show unlock options
        let mut next_unlock = None;
        for &(flag, cost) in &UNLOCK_ORDER {
            if home.unlocked_networks & flag == 0 {
                next_unlock = Some((flag, cost));
                break;
            }
        }
        if let Some((flag, cost)) = next_unlock {
            info += &format!("\n\nU: Unlock {} ({:.0} res)", net_flag_name(flag), cost);
        } else {
            info += "\n\nAll networks unlocked!";
        }
        info += "\nB: Build Colossus";
    }
    if let Some(a) = attacker {
        info += &format!("\nDmg: {} | Range: {:.0}", a.damage, a.range);
    }

    **text = info;
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Network systems (FixedUpdate)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn network_connectivity_system(
    mut net_state: ResMut<NetworkState>,
    home_bases: Query<(Entity, &Transform, &Owner, &HomeBase, &Health)>,
    colossi: Query<(Entity, &Transform, &Owner, &Colossus, &Health)>,
) {
    net_state.beam_pairs.clear();
    net_state.combo_map.clear();

    let connect_sq = NETWORK_CONNECT_RANGE * NETWORK_CONNECT_RANGE;
    let overlap_sq = COLOSSUS_OVERLAP_RANGE * COLOSSUS_OVERLAP_RANGE;

    for (base_entity, base_tf, base_owner, home, base_health) in home_bases.iter() {
        if base_health.current <= 0 { continue; }
        let base_pos = base_tf.translation;
        net_state.combo_map.insert(base_entity, home.unlocked_networks);

        // Collect alive colossi for this team
        let owned: Vec<(Entity, Vec3, u8)> = colossi.iter()
            .filter(|(_, _, o, _, h)| o.0 == base_owner.0 && h.current > 0)
            .map(|(e, t, _, c, _)| (e, t.translation, c.network_flags))
            .collect();

        // BFS from home base
        let mut connected: Vec<(Entity, Vec3, u8)> = Vec::new();
        let mut frontier: Vec<Vec3> = vec![base_pos];
        let mut visited: Vec<Entity> = vec![base_entity];

        while let Some(front_pos) = frontier.pop() {
            for &(e, pos, flags) in &owned {
                if visited.contains(&e) { continue; }
                if (pos - front_pos).length_squared() < connect_sq {
                    visited.push(e);
                    connected.push((e, pos, flags));
                    frontier.push(pos);
                    net_state.beam_pairs.push((front_pos, pos));
                }
            }
        }

        // Compute effective flags per colossus (union of overlapping neighbors)
        for i in 0..connected.len() {
            let (e, pos, flags) = connected[i];
            let mut effective = flags;
            for j in 0..connected.len() {
                if i == j { continue; }
                let (_, pos2, flags2) = connected[j];
                if (pos - pos2).length_squared() < overlap_sq {
                    effective |= flags2;
                }
            }
            net_state.combo_map.insert(e, effective);
        }
    }
}

pub(crate) fn mining_system(
    net_state: Res<NetworkState>,
    colossi: Query<(Entity, &Transform, &Owner, &Colossus, &Health)>,
    mut patches: Query<(&Transform, &mut ResourcePatch)>,
    mut bases: Query<(&Owner, &mut HomeBase)>,
) {
    let range_sq = COLOSSUS_OVERLAP_RANGE * COLOSSUS_OVERLAP_RANGE;

    for (entity, c_tf, c_owner, _colossus, health) in colossi.iter() {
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
    colossi: Query<(Entity, &Owner, &Colossus, &Health)>,
    mut bases: Query<(&Owner, &mut HomeBase)>,
) {
    // Count research colossi per team
    let mut research_count: [u32; 4] = [0; 4];
    for (entity, c_owner, _colossus, health) in colossi.iter() {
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
    mut factories: Query<(Entity, &Transform, &Owner, &mut FactoryTimer, &Health), With<Colossus>>,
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
    colossi: Query<(Entity, &Transform, &Owner, &Colossus, &Health)>,
    friendlies: Query<(Entity, &Transform, &Owner, &Health), (Without<Colossus>, Without<HomeBase>, Without<Shield>)>,
) {
    for (entity, c_tf, c_owner, _colossus, health) in colossi.iter() {
        if health.current <= 0 { continue; }
        let Some(&effective) = net_state.combo_map.get(&entity) else { continue };
        if effective & NET_DEFENSE == 0 { continue; }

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
    colossi: Query<(Entity, &Transform, &Owner, &Colossus, &Health)>,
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

    // Spawn new gathering particles from Mining+Swarm colossi
    for (entity, c_tf, c_owner, _colossus, health) in colossi.iter() {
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

pub(crate) fn sync_network_beam_pool(
    net_state: Res<NetworkState>,
    mut beams: Query<(&NetworkBeamRenderEntity, &mut Transform, &mut Visibility)>,
) {
    for (beam_re, mut transform, mut vis) in beams.iter_mut() {
        if beam_re.index < net_state.beam_pairs.len() {
            let (a, b) = net_state.beam_pairs[beam_re.index];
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
    mut hud_q: Query<(&mut Text, &mut TextColor), With<HudText>>,
) {
    let p0 = buf.particles.iter().filter(|p| p.owner == 0).count();
    let p1 = buf.particles.iter().filter(|p| p.owner == 1).count();
    let _p2 = buf.particles.iter().filter(|p| p.owner == 2).count();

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

    let tier_label = match tier {
        1 => "Spawners",
        2 => "+Sweepers",
        3 => "+Strikers",
        4 => "+LineSweep",
        _ => "Swarm Only",
    };

    let player_name = match active.team {
        0 => "THE PROOF",
        _ => "THE HUNGER",
    };

    let mode = if control.active { " [WALL]" } else { "" };
    let gather_count = gather_buf.particles.len();
    let wall_count = walls.slots.iter().filter(|s| s.filled).count();

    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let scenarios = all_scenarios();
    let scenario_name = scenarios.get(scenario.index).map(|s| s.name).unwrap_or("???");

    for (mut text, mut color) in hud_q.iter_mut() {
        **text = format!(
            "[F1/F2] {} | FPS: {:.0} | Res: {:.0} (+{:.1}/s) | Research: {:.0} (T{}: {}) | Proof: {} | Hunger: {} | Gather: {} | Walls: {}{} | [F5-F11] {}",
            player_name,
            fps,
            active_res,
            active_income,
            active_research,
            tier, tier_label,
            p0, p1,
            gather_count,
            wall_count,
            mode,
            scenario_name,
        );
        *color = match active.team {
            0 => TextColor(Color::linear_rgb(0.0, 1.0, 1.0)),
            _ => TextColor(Color::linear_rgb(1.0, 0.4, 0.1)),
        };
    }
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
    colossi: Query<(&Owner, &Colossus, &Health)>,
    buildings: Query<(&Transform, &Owner), With<Building>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    hbar: Res<HealthBarMeshes>,
    mut game_rng: ResMut<crate::net::GameRng>,
) {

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

        // Determine next unlock
        let mut unlock_flag = None;
        let mut unlock_cost = 0.0;
        for &(flag, cost) in &UNLOCK_ORDER {
            if home.unlocked_networks & flag != 0 { continue; }
            if home.resources >= cost {
                unlock_flag = Some(flag);
                unlock_cost = cost;
            }
            break; // only consider the next one in sequence
        }

        // Check if all networks are unlocked
        let all_unlocked = UNLOCK_ORDER.iter().all(|(flag, _)| home.unlocked_networks & *flag != 0);

        // Should we add SwarmSpawner when SWARM is unlocked?
        let add_swarm = !has_spawner && (home.unlocked_networks & NET_SWARM != 0
            || unlock_flag == Some(NET_SWARM));

        // Determine what to build
        let mut should_build = false;
        let mut build_flag = NET_BUILD;
        let mut effective_cost = COLOSSUS_COST;
        if all_unlocked {
            // Count colossi by type
            let mut type_counts: HashMap<u8, usize> = HashMap::new();
            let all_flags = [NET_BUILD, NET_RESEARCH, NET_SWARM, NET_MINING, NET_MILITARY, NET_DEFENSE, NET_FACTORY];
            let mut total_colossi: usize = 0;
            for &f in &all_flags {
                type_counts.insert(f, 0);
            }
            for (c_owner, colossus, health) in colossi.iter() {
                if c_owner.0 != team { continue; }
                if health.current <= 0 { continue; }
                total_colossi += 1;
                for &f in &all_flags {
                    if colossus.network_flags & f != 0 {
                        *type_counts.entry(f).or_insert(0) += 1;
                    }
                }
            }

            // Bulk discount: 20% cost reduction when AI has >3 colossi
            effective_cost = if total_colossi > 3 {
                COLOSSUS_COST * 0.8
            } else {
                COLOSSUS_COST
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

        // Auto-build colossus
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
            let pos = Vec3::new(
                (anchor.x + offset.x).clamp(-MAP_SIZE, MAP_SIZE),
                0.5,
                (anchor.z + offset.z).clamp(-MAP_SIZE, MAP_SIZE),
            );

            // Verify placement is within connect range of at least one building
            let in_range = candidate_positions.iter().any(|cp| {
                (Vec3::new(cp.x, 0.5, cp.z) - pos).xz().length_squared() < connect_sq
            });
            if !in_range { continue; }

            let enemy_pos = bases.iter()
                .find(|(_, _, o, _, _)| o.0 != action.team)
                .map(|(_, t, _, _, _)| t.translation)
                .unwrap_or(Vec3::ZERO);

            spawn_colossus(
                &mut commands,
                &mut meshes,
                &mut materials,
                &hbar,
                pos,
                action.team,
                action.build_flag,
                enemy_pos,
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
// Whisper fog overlay
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn whisper_fog_overlay_system(
    overlay: Res<OverlayVisible>,
    buf: Res<SwarmBuffer>,
    mut commands: Commands,
    existing: Query<Entity, With<WhisperOverlayMarker>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for e in existing.iter() {
        commands.entity(e).despawn();
    }
    if !overlay.0 { return; }

    // Build a coarse density grid (4-unit cells) for Whisper particles (owner 2)
    let cell_size = 4.0_f32;
    let mut density: HashMap<(i32, i32), u32> = HashMap::new();
    for p in buf.particles.iter() {
        if p.owner != 2 { continue; }
        let cx = (p.pos.x / cell_size).floor() as i32;
        let cz = (p.pos.z / cell_size).floor() as i32;
        *density.entry((cx, cz)).or_insert(0) += 1;
    }

    // Lower density threshold (>3) since Whisper fog is more diffuse
    let threshold = 3u32;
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
        let world_x = cx as f32 * cell_size + cell_size * 0.5;
        let world_z = cz as f32 * cell_size + cell_size * 0.5;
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
/// HomeBase: uniform breathing. Colossus: non-uniform per-axis wobble.
pub(crate) fn hunger_pulse_system(
    time: Res<Time>,
    mut query: Query<(Entity, &Owner, &mut Transform, Has<HomeBase>, Has<Colossus>)>,
) {
    let t = time.elapsed_secs();

    for (entity, owner, mut transform, is_home, is_colossus) in query.iter_mut() {
        if owner.0 != 1 {
            continue;
        }

        if is_home {
            let s = 1.0 + 0.08 * (t * 2.0).sin();
            transform.scale = Vec3::splat(s);
        } else if is_colossus {
            let seed = entity.index() as f32;
            let sx = 1.0 + 0.06 * (t * 2.5 + seed * 0.1).sin();
            let sy = 0.4 + 0.04 * (t * 1.8 + seed * 0.2).sin();
            let sz = 1.0 + 0.06 * (t * 3.0 + seed * 0.3).sin();
            transform.scale = Vec3::new(sx, sy, sz);
        }
    }
}
