use bevy::prelude::*;

use crate::constants::*;
use crate::types::{SwarmParticle, WallSlot};
use super::{FactionBehavior, SteerContext, SteerResult};

#[derive(Default)]
pub(crate) struct HungerBehavior {
    /// Approximate positions of friendly (owner==1) buildings, inferred each tick
    /// from the densest clusters of same-team particles.
    friendly_buildings: Vec<Vec3>,
}

impl HungerBehavior {
    fn nearest_building(&self, pos: Vec3) -> Option<Vec3> {
        super::nearest_position(&self.friendly_buildings, pos)
    }
}

impl FactionBehavior for HungerBehavior {
    fn prepare_tick(&mut self, particles: &[SwarmParticle], buildings: &[(Vec3, bool)], _walls: &[WallSlot]) {
        if !buildings.is_empty() {
            self.friendly_buildings.clear();
            self.friendly_buildings.extend(buildings.iter().map(|(pos, _)| *pos));
        } else {
            let fresh_threshold = SWARM_LIFETIME * 0.8;
            super::detect_buildings_from_particles(particles, 1, fresh_threshold, &mut self.friendly_buildings);
        }
    }

    fn steer_particle(&mut self, ctx: &SteerContext<'_>, _particle_index: usize) -> SteerResult {
        // Priority 1: Chase enemy swarm particles that enter our cloud
        if let Some(swarm_target) = ctx.nearest_enemy_swarm {
            let to_swarm = (swarm_target - ctx.pos).normalize_or_zero();
            let steer = to_swarm * SWARM_SPEED;
            let new_vel = (ctx.vel * 0.80 + steer * 0.20).clamp_length_max(SWARM_SPEED * 1.5);
            return SteerResult {
                new_vel,
                grid_node_update: None,
                lifetime_penalty: 0.0,
            };
        }

        // Priority 2: Attack nearby enemy buildings (within aggro range)
        let aggro_sq = SWARM_AGGRO_RANGE * SWARM_AGGRO_RANGE;
        if let Some(target) = ctx.nearest_enemy_target {
            if ctx.nearest_enemy_dist_sq < aggro_sq {
                let to_target = (target - ctx.pos).normalize_or_zero();
                let steer = to_target * SWARM_SPEED;
                let new_vel = (ctx.vel * 0.85 + steer * 0.15).clamp_length_max(SWARM_SPEED * 1.5);
                return SteerResult {
                    new_vel,
                    grid_node_update: None,
                    lifetime_penalty: 0.0,
                };
            }
        }

        // Priority 2.5: Drift toward fight hotspots (where friendlies died recently)
        if !ctx.fight_hotspots.is_empty() {
            // Average hotspot direction, weighted by proximity
            let mut fight_pull = Vec3::ZERO;
            let mut total_weight = 0.0_f32;
            for &hotspot in ctx.fight_hotspots {
                let diff = hotspot - ctx.pos;
                let dist = diff.xz().length().max(1.0);
                let w = 1.0 / dist;
                fight_pull += diff.normalize_or_zero() * w;
                total_weight += w;
            }
            if total_weight > 0.0 {
                fight_pull /= total_weight;
                // Gentle bias toward fights — 5% blend
                let steer = fight_pull * SWARM_SPEED;
                let biased_vel = (ctx.vel * 0.95 + steer * 0.05).clamp_length_max(SWARM_SPEED * 1.5);
                // Don't return — let orbit logic run on top, but seed the velocity
                return SteerResult {
                    new_vel: biased_vel,
                    grid_node_update: None,
                    lifetime_penalty: 0.0,
                };
            }
        }

        // Priority 3: Orbit nearest friendly building — dense protective cloud
        if let Some(building_pos) = self.nearest_building(ctx.pos) {
            let to_building = building_pos - ctx.pos;
            let dist = to_building.xz().length();
            let orbit_range = HUNGER_ORBIT_RANGE;

            // Attraction/repulsion toward the orbit radius
            // - Inside orbit range: gentle attraction outward (spread out)
            // - Near orbit range: tangential orbiting motion
            // - Outside orbit range: stronger attraction inward
            let radial_dir = if dist > 0.1 {
                to_building.normalize_or_zero()
            } else {
                Vec3::X // arbitrary direction when exactly at center
            };

            // Tangential direction — random chirality per particle
            let chirality = if _particle_index.is_multiple_of(2) { 1.0_f32 } else { -1.0 };
            let tangent = Vec3::new(-radial_dir.z * chirality, 0.0, radial_dir.x * chirality);

            let new_vel = if dist > orbit_range * 1.5 {
                // Far outside orbit: strong pull inward
                let inward = radial_dir * SWARM_SPEED;
                (ctx.vel * 0.7 + inward * 0.3).clamp_length_max(SWARM_SPEED)
            } else if dist > orbit_range {
                // Outside orbit range: pull inward with some tangential drift
                let inward_strength = 0.15;
                let tangent_strength = 0.08;
                let steer = radial_dir * inward_strength + tangent * tangent_strength;
                (ctx.vel * 0.85 + steer * SWARM_SPEED * 1.0).clamp_length_max(SWARM_SPEED * 0.8)
            } else if dist > orbit_range * 0.3 {
                // Inside orbit range: gentle tangential orbiting + slight outward push
                let outward_strength = -0.03; // negative = slight outward push
                let tangent_strength = 0.10;
                let steer = radial_dir * outward_strength + tangent * tangent_strength;
                (ctx.vel * 0.88 + steer * SWARM_SPEED * 1.0).clamp_length_max(SWARM_SPEED * 0.6)
            } else {
                // Very close to building center: push outward
                let outward_strength = -0.2;
                let steer = radial_dir * outward_strength;
                (ctx.vel * 0.8 + steer * SWARM_SPEED * 1.0).clamp_length_max(SWARM_SPEED * 0.7)
            };

            return SteerResult {
                new_vel,
                grid_node_update: None,
                lifetime_penalty: 0.0,
            };
        }

        // Fallback: no friendly buildings detected — drift toward nearest enemy
        // so Hunger particles are never static
        if let Some(target) = ctx.nearest_enemy_target {
            let to_target = (target - ctx.pos).normalize_or_zero();
            SteerResult {
                new_vel: (ctx.vel * 0.8 + to_target * SWARM_SPEED * 0.2).clamp_length_max(SWARM_SPEED),
                grid_node_update: None,
                lifetime_penalty: 0.0,
            }
        } else {
            // Truly nothing — spiral outward so we're still moving
            let tangent = Vec3::new(-ctx.pos.z, 0.0, ctx.pos.x).normalize_or_zero();
            SteerResult {
                new_vel: tangent * SWARM_SPEED * 0.5,
                grid_node_update: None,
                lifetime_penalty: 0.0,
            }
        }
    }

    fn spawn_lifetime(&self) -> f32 {
        SWARM_LIFETIME
    }

    fn decay_lifetime(&self) -> bool {
        true
    }

    fn apply_repulsion(&self) -> bool {
        // Enable inter-particle repulsion so the cloud spreads evenly
        // (repulsion is handled by swarm_simulate_system in systems.rs)
        true
    }
}
