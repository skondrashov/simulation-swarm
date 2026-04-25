use bevy::prelude::*;
use std::collections::HashSet;

use crate::constants::*;
use crate::types::{SwarmParticle, WallSlot};
use super::{FactionBehavior, SteerContext, SteerResult};

pub(crate) struct ProofBehavior {
    proof_occupied: HashSet<(i32, i32)>,
    pub(crate) proof_connected: HashSet<(i32, i32)>,
    proof_claimed: HashSet<(i32, i32)>,
    building_radii: Vec<(Vec3, i32)>,
    pub(crate) grid_origin: Vec2,
    pub(crate) grid_cos: f32,
    pub(crate) grid_sin: f32,
}

impl Default for ProofBehavior {
    fn default() -> Self {
        Self {
            proof_occupied: HashSet::new(),
            proof_connected: HashSet::new(),
            proof_claimed: HashSet::new(),
            building_radii: Vec::new(),
            grid_origin: Vec2::ZERO,
            grid_cos: 1.0, // identity rotation
            grid_sin: 0.0,
        }
    }
}

impl ProofBehavior {
    /// Convert world XZ to grid coordinates
    fn world_to_grid(&self, wx: f32, wz: f32) -> (f32, f32) {
        let rx = wx - self.grid_origin.x;
        let rz = wz - self.grid_origin.y;
        (rx * self.grid_cos + rz * self.grid_sin,
         -rx * self.grid_sin + rz * self.grid_cos)
    }

    /// Convert world XZ to grid node (rounded)
    pub(crate) fn world_to_node(&self, wx: f32, wz: f32) -> (i32, i32) {
        let (gx, gz) = self.world_to_grid(wx, wz);
        (gx.round() as i32, gz.round() as i32)
    }

    /// Convert grid node to world XZ
    fn node_to_world(&self, gx: i32, gz: i32) -> (f32, f32) {
        let gxf = gx as f32;
        let gzf = gz as f32;
        (gxf * self.grid_cos - gzf * self.grid_sin + self.grid_origin.x,
         gxf * self.grid_sin + gzf * self.grid_cos + self.grid_origin.y)
    }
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
                self.proof_occupied.insert(self.world_to_node(p.pos.x, p.pos.z));
                if let Some(node) = p.grid_node {
                    self.proof_occupied.insert(node);
                }
            }
        }

        // Buildings occupy a 4x4 grid area each (centered on grid intersection)
        for &(pos, _) in buildings {
            let (gcx, gcz) = self.world_to_grid(pos.x, pos.z);
            let x0 = (gcx + 0.5).floor() as i32 - 2;
            let z0 = (gcz + 0.5).floor() as i32 - 2;
            for dx in 0..4 {
                for dz in 0..4 {
                    self.proof_occupied.insert((x0 + dx, z0 + dz));
                    self.proof_claimed.insert((x0 + dx, z0 + dz));
                }
            }
        }

        // Home base is at grid origin (0, 0)
        let proof_home = (0i32, 0i32);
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

        // Building radii: home base = 10, nodes = 8
        for &(pos, is_home) in buildings {
            self.building_radii.push((pos, if is_home { 10 } else { 8 }));
        }
    }

    fn steer_particle(&mut self, ctx: &SteerContext<'_>, _particle_index: usize) -> SteerResult {
        let my_node = self.world_to_node(ctx.pos.x, ctx.pos.z);

        let grid_node_connected = match ctx.grid_node {
            Some(n) => self.proof_connected.contains(&n),
            None => false,
        };
        if !self.proof_connected.contains(&my_node) && !grid_node_connected
        {
            // Cut off from home -- stranded, die fast
            return SteerResult {
                new_vel: Vec3::ZERO,
                grid_node_update: None,
                lifetime_penalty: 4.0,
            };
        }

        // ── Priority 1: attack enemies inside our grid territory ──
        // Any drone (grid or free) chases nearby enemy swarm/buildings within the grid.
        let in_territory = self.proof_connected.contains(&my_node);
        if in_territory {
            // Chase enemy swarm particles that entered our territory
            if let Some(swarm_target) = ctx.nearest_enemy_swarm {
                let enemy_node = self.world_to_node(swarm_target.x, swarm_target.z);
                if self.proof_connected.contains(&enemy_node) {
                    let to_enemy = (swarm_target - ctx.pos).normalize_or_zero();
                    return SteerResult {
                        new_vel: to_enemy * SWARM_SPEED * 1.2,
                        grid_node_update: if ctx.grid_node.is_some() { Some(None) } else { None },
                        lifetime_penalty: 0.0,
                    };
                }
            }
            // Attack enemy buildings inside our territory
            if let Some(target) = ctx.nearest_enemy_target {
                let enemy_node = self.world_to_node(target.x, target.z);
                if self.proof_connected.contains(&enemy_node) && ctx.nearest_enemy_dist_sq < 15.0 * 15.0 {
                    let to_target = (target - ctx.pos).normalize_or_zero();
                    return SteerResult {
                        new_vel: to_target * SWARM_SPEED,
                        grid_node_update: if ctx.grid_node.is_some() { Some(None) } else { None },
                        lifetime_penalty: 0.0,
                    };
                }
            }
        }

        // ── Grid mode: already claimed a node, hold position ──
        if let Some((gx, gz)) = ctx.grid_node {
            let (wx, wz) = self.node_to_world(gx, gz);
            let target_pos = Vec3::new(wx, ctx.pos.y, wz);
            let to_node = target_pos - ctx.pos;
            let dist = to_node.xz().length();
            if dist < 0.1 {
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

        // ── Free mode: try to claim a grid node ──

        // Pick expansion direction toward enemy bases
        let enemy_dir = if ctx.all_enemy_bases.len() > 1 {
            let target_base = ctx.all_enemy_bases[_particle_index % ctx.all_enemy_bases.len()];
            (target_base - ctx.pos).normalize_or_zero()
        } else {
            ctx.nearest_enemy_target
                .map(|t| (t - ctx.pos).normalize_or_zero())
                .unwrap_or(Vec3::Z)
        };

        // Search radius: 10 within 10u of home base, 8 within 8u of nodes, else 2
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
        let (cx, cz) = self.world_to_node(ctx.pos.x, ctx.pos.z);

        for r in 0..search_radius {
            let mut found_any = false;
            for gx in (cx - r)..=(cx + r) {
                for gz in (cz - r)..=(cz + r) {
                    let dx = (gx - cx) as f32;
                    let dz = (gz - cz) as f32;
                    let dist_sq = dx * dx + dz * dz;
                    if dist_sq > (r as f32 + 0.5) * (r as f32 + 0.5) { continue; }
                    if r > 0 && dist_sq < ((r - 1) as f32 + 0.5) * ((r - 1) as f32 + 0.5) { continue; }

                    let node = (gx, gz);
                    let (wx, wz) = self.node_to_world(gx, gz);
                    if wx * wx + wz * wz > crate::constants::MAP_RADIUS * crate::constants::MAP_RADIUS { continue; }
                    if self.proof_claimed.contains(&node) { continue; }

                    let valid = self.proof_connected.contains(&node) || {
                        (-1..=1_i32).any(|ddx| (-1..=1_i32).any(|ddz|
                            (ddx != 0 || ddz != 0) && self.proof_connected.contains(&(gx + ddx, gz + ddz))
                        ))
                    };
                    if !valid { continue; }

                    let node_pos = Vec3::new(wx, 0.0, wz);
                    let to_node = node_pos - ctx.pos;
                    let to_node_norm = to_node.normalize_or_zero();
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
            self.proof_claimed.insert(node);
            let (wx, wz) = self.node_to_world(node.0, node.1);
            let target_pos = Vec3::new(wx, ctx.pos.y, wz);
            SteerResult {
                new_vel: (target_pos - ctx.pos).normalize_or_zero() * SWARM_SPEED,
                grid_node_update: Some(Some(node)),
                lifetime_penalty: 0.0,
            }
        } else {
            // No valid node found -- flow toward enemy
            if let Some(target) = ctx.nearest_enemy_target {
                let to_target = (target - ctx.pos).normalize_or_zero();
                SteerResult {
                    new_vel: to_target * SWARM_SPEED,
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
