use std::collections::HashMap;

use bevy::prelude::*;

use crate::constants::*;
use crate::types::{SwarmParticle, WallSlot};
use super::{FactionBehavior, SteerContext, SteerResult};

/// Whisper faction: influence field that slowly expands from buildings.
///
/// Particles behave like expanding gas — slow, persistent, dense near buildings,
/// thinning at the edges. They never chase enemies; they just *exist* as a field.
/// Eventually this should be a proper influence field, not particles, but for now
/// we use the particle system with very different steering.
#[derive(Default)]
pub(crate) struct WhisperBehavior {
    /// Friendly building positions, detected each tick (same approach as Hunger).
    friendly_buildings: Vec<Vec3>,
    /// Per-particle spawn lifetime, snapshotted each tick so we can compute age.
    particle_lifetimes: Vec<f32>,
    /// Coarse spatial density grid of same-team particles, for gap-finding.
    /// Key: (cell_x, cell_z) at 4-unit resolution. Value: count of Whisper particles.
    pub(crate) density_grid: HashMap<(i32, i32), u32>,
    /// Tick counter used to seed per-particle randomness.
    tick: u64,
}


/// Cell size for the Whisper density grid (coarser than collision grid).
const WHISPER_DENSITY_CELL: f32 = 4.0;

impl WhisperBehavior {
    fn nearest_building(&self, pos: Vec3) -> Option<Vec3> {
        super::nearest_position(&self.friendly_buildings, pos)
    }

    /// Build density grid from Whisper (owner==2) particles.
    fn build_density_grid(&mut self, particles: &[SwarmParticle]) {
        self.density_grid.clear();
        for p in particles {
            if p.owner != 2 { continue; }
            let cx = (p.pos.x / WHISPER_DENSITY_CELL).floor() as i32;
            let cz = (p.pos.z / WHISPER_DENSITY_CELL).floor() as i32;
            *self.density_grid.entry((cx, cz)).or_insert(0) += 1;
        }
    }

    /// Find the direction (one of 8 cardinal+diagonal) with the fewest friendly
    /// particles in adjacent density cells. Returns a unit-length Vec3 on XZ plane,
    /// or Vec3::ZERO if all directions are equally dense.
    fn gap_direction(&self, pos: Vec3) -> Vec3 {
        let cx = (pos.x / WHISPER_DENSITY_CELL).floor() as i32;
        let cz = (pos.z / WHISPER_DENSITY_CELL).floor() as i32;

        let dirs: [(i32, i32); 8] = [
            (1, 0), (-1, 0), (0, 1), (0, -1),
            (1, 1), (1, -1), (-1, 1), (-1, -1),
        ];

        let mut min_count = u32::MAX;
        let mut best_dir = Vec3::ZERO;

        for &(dx, dz) in &dirs {
            let count = self.density_grid.get(&(cx + dx, cz + dz)).copied().unwrap_or(0);
            if count < min_count {
                min_count = count;
                best_dir = Vec3::new(dx as f32, 0.0, dz as f32).normalize_or_zero();
            }
        }

        best_dir
    }
}

impl FactionBehavior for WhisperBehavior {
    fn prepare_tick(&mut self, particles: &[SwarmParticle], buildings: &[(Vec3, bool)], _walls: &[WallSlot]) {
        if !buildings.is_empty() {
            self.friendly_buildings.clear();
            self.friendly_buildings.extend(buildings.iter().map(|(pos, _)| *pos));
        } else {
            let whisper_lifetime = SWARM_LIFETIME * WHISPER_LIFETIME_MULT;
            super::detect_buildings_from_particles(particles, 2, whisper_lifetime * 0.9, &mut self.friendly_buildings);
        }
        self.build_density_grid(particles);

        // Snapshot lifetimes so steer_particle can compute particle age.
        self.particle_lifetimes.clear();
        self.particle_lifetimes.reserve(particles.len());
        for p in particles {
            self.particle_lifetimes.push(p.lifetime);
        }

        self.tick = self.tick.wrapping_add(1);
    }

    fn steer_particle(&mut self, ctx: &SteerContext<'_>, particle_index: usize) -> SteerResult {
        let max_speed = SWARM_SPEED * WHISPER_SPEED_MULT;
        let whisper_lifetime = SWARM_LIFETIME * WHISPER_LIFETIME_MULT;

        // Compute particle age from snapshotted lifetime.
        let current_lifetime = self.particle_lifetimes
            .get(particle_index)
            .copied()
            .unwrap_or(whisper_lifetime);
        let age = whisper_lifetime - current_lifetime;

        // --- 1. Gentle deterministic drift ---
        // Hash tick + particle index for reproducible randomness (critical for
        // lockstep multiplayer — thread_rng would cause desync).
        let hash_seed = self.tick.wrapping_mul(2654435761).wrapping_add(particle_index as u64);
        let h1 = hash_seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let h2 = h1.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let dx = (h1 >> 33) as f32 / (1u64 << 31) as f32 - 1.0; // [-1, 1)
        let dz = (h2 >> 33) as f32 / (1u64 << 31) as f32 - 1.0;
        let drift = Vec3::new(dx, 0.0, dz) * SWARM_NOISE * 0.3;

        // --- 2. Home-pull toward nearest friendly building ---
        let home_pull = if let Some(building_pos) = self.nearest_building(ctx.pos) {
            let to_building = building_pos - ctx.pos;
            let dist = to_building.xz().length().max(0.1);
            // Strength = 0.5 / distance — strong near building, fades with distance
            let strength = (0.5 / dist).min(0.5); // cap so it doesn't explode at d<1
            to_building.normalize_or_zero() * strength * max_speed
        } else {
            Vec3::ZERO
        };

        // --- 3. Gap-seeking (branching) for old particles ---
        let gap_bias = if age > 5.0 {
            let gap_dir = self.gap_direction(ctx.pos);
            // Strength ramps up from 0 at 5s to full at 10s
            let t = ((age - 5.0) / 5.0).min(1.0);
            gap_dir * max_speed * 0.4 * t
        } else {
            Vec3::ZERO
        };

        // --- Combine forces ---
        // No enemy chasing at all — Whisper particles are passive.
        let desired = drift + home_pull + gap_bias;

        // Blend: heavy inertia (0.9) + gentle steering (0.1) for slow, drifting motion
        let new_vel = (ctx.vel * 0.90 + desired * 0.10).clamp_length_max(max_speed);

        SteerResult {
            new_vel,
            grid_node_update: None,
            lifetime_penalty: 0.0,
        }
    }

    fn spawn_lifetime(&self) -> f32 {
        SWARM_LIFETIME * WHISPER_LIFETIME_MULT
    }

    fn decay_lifetime(&self) -> bool {
        true
    }

    fn apply_repulsion(&self) -> bool {
        true
    }
}
