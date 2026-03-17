use bevy::prelude::*;
use std::collections::HashSet;

use crate::constants::*;
use crate::types::{SwarmParticle, WallSlot};
use super::{FactionBehavior, SteerContext, SteerResult};

#[derive(Default)]
pub(crate) struct ProofBehavior {
    proof_occupied: HashSet<(i32, i32)>,
    pub(crate) proof_connected: HashSet<(i32, i32)>,
    proof_claimed: HashSet<(i32, i32)>,
    building_radii: Vec<(Vec3, i32)>,
}

impl FactionBehavior for ProofBehavior {
    fn prepare_tick(&mut self, particles: &[SwarmParticle], buildings: &[(Vec3, bool)], _walls: &[WallSlot]) {
        self.proof_occupied.clear();
        self.proof_connected.clear();
        self.proof_claimed.clear();
        self.building_radii.clear();

        // Build occupied set from Proof particles
        for p in particles {
            if p.owner == 0 {
                self.proof_occupied.insert((p.pos.x.round() as i32, p.pos.z.round() as i32));
                if let Some(node) = p.grid_node {
                    self.proof_occupied.insert(node);
                }
            }
        }

        // Home base is the BFS seed — find it from buildings data
        let proof_home = buildings.iter()
            .find(|(_, is_home)| *is_home)
            .map(|(pos, _)| (pos.x.round() as i32, pos.z.round() as i32))
            .unwrap_or((-30, 28)); // fallback
        self.proof_occupied.insert(proof_home);

        // Build claimed set
        for p in particles {
            if p.owner == 0 {
                if let Some(node) = p.grid_node {
                    self.proof_claimed.insert(node);
                }
            }
        }

        // BFS to find all grid nodes connected to home
        self.proof_connected.insert(proof_home);
        let mut bfs_queue = vec![proof_home];
        while let Some(node) = bfs_queue.pop() {
            for dx in -1..=1_i32 {
                for dz in -1..=1_i32 {
                    if dx == 0 && dz == 0 { continue; }
                    let nb = (node.0 + dx, node.1 + dz);
                    if self.proof_occupied.contains(&nb) && !self.proof_connected.contains(&nb) {
                        self.proof_connected.insert(nb);
                        bfs_queue.push(nb);
                    }
                }
            }
        }

        // Building radii: home base = 10, colossi = 8
        for &(pos, is_home) in buildings {
            self.building_radii.push((pos, if is_home { 10 } else { 8 }));
        }
    }

    fn steer_particle(&mut self, ctx: &SteerContext<'_>, _particle_index: usize) -> SteerResult {
        let my_node = (ctx.pos.x.round() as i32, ctx.pos.z.round() as i32);

        if !self.proof_connected.contains(&my_node)
            && ctx.grid_node.map_or(true, |n| !self.proof_connected.contains(&n))
        {
            // Cut off from home -- stranded, die fast
            return SteerResult {
                new_vel: Vec3::ZERO,
                grid_node_update: None,
                lifetime_penalty: 4.0,
            };
        }

        if let Some((gx, gz)) = ctx.grid_node {
            // Already claimed a node -- travel to it and hold
            let target_pos = Vec3::new(gx as f32, ctx.pos.y, gz as f32);
            let to_node = target_pos - ctx.pos;
            let dist = to_node.xz().length();
            if dist < 0.1 {
                // Arrived -- hold position (snap done by caller)
                return SteerResult {
                    new_vel: Vec3::ZERO,
                    grid_node_update: None,
                    lifetime_penalty: 0.0,
                };
            } else {
                return SteerResult {
                    new_vel: to_node.normalize_or_zero() * SWARM_SPEED,
                    grid_node_update: None,
                    lifetime_penalty: 0.0,
                };
            }
        }

        // No node claimed -- find one
        // First check for unfilled wall slots (unclaimed only)
        // NOTE: wall slot checking is handled in swarm_simulate_system before calling this,
        //       but we also search for unclaimed grid nodes here.

        // Pick expansion direction — each particle targets a specific enemy base
        // determined by its index, so the grid expands toward all enemies
        let enemy_dir = if ctx.all_enemy_bases.len() > 1 {
            let target_base = ctx.all_enemy_bases[_particle_index % ctx.all_enemy_bases.len()];
            (target_base - ctx.pos).normalize_or_zero()
        } else {
            ctx.nearest_enemy_target
                .map(|t| (t - ctx.pos).normalize_or_zero())
                .unwrap_or(Vec3::Z)
        };

        // Search radius: 10 within 10u of home base, 8 within 8u of colossi, else 2
        let mut search_radius = 2_i32;
        for &(bpos, bradius) in &self.building_radii {
            let d_sq = (bpos - ctx.pos).xz().length_squared();
            let r_sq = bradius as f32 * bradius as f32;
            if d_sq < r_sq && bradius > search_radius {
                search_radius = bradius;
            }
        }

        let mut best_node: Option<(i32, i32)> = None;
        let mut best_dist_sq = f32::MAX;
        let cx = ctx.pos.x.round() as i32;
        let cz = ctx.pos.z.round() as i32;

        for r in 0..search_radius {
            let mut found_any = false;
            for gx in (cx - r)..=(cx + r) {
                for gz in (cz - r)..=(cz + r) {
                    // Circular distance check instead of square ring
                    let dx = (gx - cx) as f32;
                    let dz = (gz - cz) as f32;
                    let dist_sq = dx * dx + dz * dz;
                    if dist_sq > (r as f32 + 0.5) * (r as f32 + 0.5) { continue; }
                    if r > 0 && dist_sq < ((r - 1) as f32 + 0.5) * ((r - 1) as f32 + 0.5) { continue; }

                    let node = (gx, gz);
                    if self.proof_claimed.contains(&node) { continue; }

                    // Must be connected or adjacent to connected
                    let valid = self.proof_connected.contains(&node) || {
                        (-1..=1_i32).any(|ddx| (-1..=1_i32).any(|ddz|
                            (ddx != 0 || ddz != 0) && self.proof_connected.contains(&(gx + ddx, gz + ddz))
                        ))
                    };
                    if !valid { continue; }

                    // Score: Euclidean distance biased toward enemy direction
                    let node_pos = Vec3::new(gx as f32, 0.0, gz as f32);
                    let to_node = node_pos - ctx.pos;
                    let to_node_norm = to_node.normalize_or_zero();
                    // Lower score = better. Penalize nodes away from enemy.
                    let score = dist_sq - enemy_dir.dot(to_node_norm) * 4.0;
                    if score < best_dist_sq {
                        best_dist_sq = score;
                        best_node = Some(node);
                        found_any = true;
                    }
                }
            }
            if found_any { break; }
        }

        if let Some(node) = best_node {
            self.proof_claimed.insert(node); // block others from claiming
            let target_pos = Vec3::new(node.0 as f32, ctx.pos.y, node.1 as f32);
            SteerResult {
                new_vel: (target_pos - ctx.pos).normalize_or_zero() * SWARM_SPEED,
                grid_node_update: Some(Some(node)),
                lifetime_penalty: 0.0,
            }
        } else {
            // No valid node found -- flow toward enemy base anyway
            if let Some(target) = ctx.nearest_enemy_target {
                let to_target = (target - ctx.pos).normalize_or_zero();
                SteerResult {
                    new_vel: to_target * SWARM_SPEED * 0.5,
                    grid_node_update: None,
                    lifetime_penalty: 0.0,
                }
            } else {
                SteerResult {
                    new_vel: ctx.vel,
                    grid_node_update: None,
                    lifetime_penalty: 0.0,
                }
            }
        }
    }

    fn spawn_lifetime(&self) -> f32 {
        f32::MAX
    }

    fn decay_lifetime(&self) -> bool {
        false
    }

    fn apply_repulsion(&self) -> bool {
        true
    }
}
