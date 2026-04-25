mod proof;
mod hunger;
mod whisper;

use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::types::{SwarmParticle, WallSlot};

pub(crate) use proof::ProofBehavior;
pub(crate) use hunger::HungerBehavior;
pub(crate) use whisper::WhisperBehavior;

/// Detect building positions by clustering fresh same-team particles.
/// Shared by Hunger and Whisper factions.
pub(crate) fn detect_buildings_from_particles(
    particles: &[crate::types::SwarmParticle],
    owner: u8,
    fresh_threshold: f32,
    out: &mut Vec<Vec3>,
) {
    out.clear();

    let mut fresh_positions: Vec<Vec3> = Vec::new();
    for p in particles {
        if p.owner != owner { continue; }
        if p.lifetime >= fresh_threshold {
            fresh_positions.push(p.pos);
        }
    }

    // Fall back to all same-team particles if no fresh ones
    if fresh_positions.is_empty() {
        for p in particles {
            if p.owner != owner { continue; }
            fresh_positions.push(p.pos);
        }
    }

    if fresh_positions.is_empty() {
        return;
    }

    // Greedy clustering: group positions within 8 units of each other
    let cluster_radius_sq = 8.0 * 8.0;
    let mut clusters: Vec<(Vec3, usize)> = Vec::new();

    for &pos in &fresh_positions {
        let mut merged = false;
        for (center_sum, count) in clusters.iter_mut() {
            let center = *center_sum / (*count as f32);
            if (center - pos).length_squared() < cluster_radius_sq {
                *center_sum += pos;
                *count += 1;
                merged = true;
                break;
            }
        }
        if !merged {
            clusters.push((pos, 1));
        }
    }

    for (sum, count) in &clusters {
        if *count >= 3 {
            let center = *sum / (*count as f32);
            out.push(Vec3::new(center.x, 0.0, center.z));
        }
    }

    // If clustering filtered everything out, use the largest cluster
    if out.is_empty() && !clusters.is_empty() {
        let (sum, count) = clusters.iter()
            .max_by_key(|(_, c)| *c)
            .unwrap();
        let center = *sum / (*count as f32);
        out.push(Vec3::new(center.x, 0.0, center.z));
    }
}

/// Find the nearest position from a list to the given point.
pub(crate) fn nearest_position(positions: &[Vec3], pos: Vec3) -> Option<Vec3> {
    positions.iter()
        .min_by(|a, b| {
            let da = (pos - **a).length_squared();
            let db = (pos - **b).length_squared();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied()
}

#[allow(dead_code)]
pub(crate) struct SteerContext<'a> {
    pub pos: Vec3,
    pub vel: Vec3,
    pub owner: u8,
    pub grid_node: Option<(i32, i32)>,
    pub nearest_enemy_target: Option<Vec3>,
    pub nearest_enemy_dist_sq: f32,
    pub nearest_enemy_swarm: Option<Vec3>,
    pub fight_hotspots: &'a [Vec3],
    pub all_enemy_bases: &'a [Vec3],
}

pub(crate) struct SteerResult {
    pub new_vel: Vec3,
    pub grid_node_update: Option<Option<(i32, i32)>>, // Some(Some(node))=set, Some(None)=clear, None=keep
    pub lifetime_penalty: f32,
}

#[allow(dead_code)]
pub(crate) trait FactionBehavior {
    fn prepare_tick(&mut self, particles: &[SwarmParticle], buildings: &[(Vec3, bool)], walls: &[WallSlot]);
    fn steer_particle(&mut self, ctx: &SteerContext<'_>, particle_index: usize) -> SteerResult;
    fn spawn_lifetime(&self) -> f32;
    fn decay_lifetime(&self) -> bool;
    fn apply_repulsion(&self) -> bool;
}

pub(crate) enum FactionSteerer {
    Proof(ProofBehavior),
    Hunger(HungerBehavior),
    Whisper(WhisperBehavior),
}

impl FactionBehavior for FactionSteerer {
    fn prepare_tick(&mut self, particles: &[SwarmParticle], buildings: &[(Vec3, bool)], walls: &[WallSlot]) {
        match self {
            FactionSteerer::Proof(b) => b.prepare_tick(particles, buildings, walls),
            FactionSteerer::Hunger(b) => b.prepare_tick(particles, buildings, walls),
            FactionSteerer::Whisper(b) => b.prepare_tick(particles, buildings, walls),
        }
    }

    fn steer_particle(&mut self, ctx: &SteerContext<'_>, particle_index: usize) -> SteerResult {
        match self {
            FactionSteerer::Proof(b) => b.steer_particle(ctx, particle_index),
            FactionSteerer::Hunger(b) => b.steer_particle(ctx, particle_index),
            FactionSteerer::Whisper(b) => b.steer_particle(ctx, particle_index),
        }
    }

    fn spawn_lifetime(&self) -> f32 {
        match self {
            FactionSteerer::Proof(b) => b.spawn_lifetime(),
            FactionSteerer::Hunger(b) => b.spawn_lifetime(),
            FactionSteerer::Whisper(b) => b.spawn_lifetime(),
        }
    }

    fn decay_lifetime(&self) -> bool {
        match self {
            FactionSteerer::Proof(b) => b.decay_lifetime(),
            FactionSteerer::Hunger(b) => b.decay_lifetime(),
            FactionSteerer::Whisper(b) => b.decay_lifetime(),
        }
    }

    fn apply_repulsion(&self) -> bool {
        match self {
            FactionSteerer::Proof(b) => b.apply_repulsion(),
            FactionSteerer::Hunger(b) => b.apply_repulsion(),
            FactionSteerer::Whisper(b) => b.apply_repulsion(),
        }
    }
}

#[derive(Resource)]
pub(crate) struct FactionBehaviors {
    pub(crate) factions: [FactionSteerer; 3],
}

impl FactionBehaviors {
    /// Returns the set of grid cells connected to Proof home base (Proof territory).
    pub(crate) fn proof_territory(&self) -> &HashSet<(i32, i32)> {
        match &self.factions[0] {
            FactionSteerer::Proof(b) => &b.proof_connected,
            _ => unreachable!("Faction 0 must be Proof"),
        }
    }

    /// Returns Whisper fog density grid: (cell_x, cell_z) at 4-unit resolution → particle count.
    #[allow(dead_code)]
    pub(crate) fn whisper_fog(&self) -> &HashMap<(i32, i32), u32> {
        match &self.factions[2] {
            FactionSteerer::Whisper(b) => &b.density_grid,
            _ => unreachable!("Faction 2 must be Whisper"),
        }
    }
}

impl Default for FactionBehaviors {
    fn default() -> Self {
        Self {
            factions: [
                FactionSteerer::Proof(ProofBehavior::default()),
                FactionSteerer::Hunger(HungerBehavior::default()),
                FactionSteerer::Whisper(WhisperBehavior::default()),
            ],
        }
    }
}
