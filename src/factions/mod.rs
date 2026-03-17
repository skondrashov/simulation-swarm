mod proof;
mod hunger;
mod whisper;

use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::types::{SwarmParticle, WallSlot};

pub(crate) use proof::ProofBehavior;
pub(crate) use hunger::HungerBehavior;
pub(crate) use whisper::WhisperBehavior;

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
