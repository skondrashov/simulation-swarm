use bevy::prelude::*;

use crate::constants::*;

const PBP: Vec3 = Vec3::new(PROOF_BASE_POS.0, PROOF_BASE_POS.1, PROOF_BASE_POS.2);
const HBP: Vec3 = Vec3::new(HUNGER_BASE_POS.0, HUNGER_BASE_POS.1, HUNGER_BASE_POS.2);
const WBP: Vec3 = Vec3::new(WHISPER_BASE_POS.0, WHISPER_BASE_POS.1, WHISPER_BASE_POS.2);

pub(crate) struct EnemyConfig {
    pub faction: u8,
    pub base_pos: Vec3,
    pub start_networks: u8,
    pub start_resources: f32,
    pub hp: i32,
    pub nodes: Vec<(Vec3, u8, u8)>,
}

/// Starting unit: (position, kind) where kind: 0=Spawner, 1=Sweeper, 2=Striker, 3=LineSweeper
pub(crate) type StartUnit = (Vec3, u8);

pub(crate) struct ScenarioConfig {
    pub name: &'static str,
    pub description: &'static str,
    pub player_faction: u8,
    pub player_base_pos: Vec3,
    pub player_start_networks: u8,
    pub player_start_resources: f32,
    pub player_start_units: Vec<StartUnit>,
    /// Pre-placed player buildings: (position, network_flag, level)
    pub player_start_nodes: Vec<(Vec3, u8, u8)>,
    pub enemies: Vec<EnemyConfig>,
    pub resource_patches: Vec<(Vec3, f32, f32, usize)>,
    pub ai_enabled: bool,
}

fn enemy(faction: u8, pos: Vec3, networks: u8, resources: f32, hp: i32, nodes: Vec<(Vec3, u8, u8)>) -> EnemyConfig {
    EnemyConfig { faction, base_pos: pos, start_networks: networks, start_resources: resources, hp, nodes }
}

pub(crate) fn all_scenarios() -> Vec<ScenarioConfig> {
    vec![
        sandbox(),
        swarm_proof_vs_hunger(),
        swarm_proof_vs_whisper(),
        swarm_hunger_vs_whisper(),
    ]
}

/// 3-faction sandbox: all bases, high resources, nothing happens unless you act.
/// F1/F2/F3 to switch factions.
fn sandbox() -> ScenarioConfig {
    ScenarioConfig {
        name: "Sandbox",
        description: "3 factions, F1/F2/F3 to switch. Build freely.",
        player_faction: 0,
        player_base_pos: PBP,
        player_start_networks: NET_BUILD,
        player_start_resources: 5000.0,
        player_start_units: vec![],
        player_start_nodes: vec![],
        enemies: vec![
            enemy(1, HBP, NET_BUILD, 5000.0, 5000, vec![]),
            enemy(2, WBP, NET_BUILD | NET_SWARM, 5000.0, 5000, vec![]),
        ],
        resource_patches: vec![
            // Near each base
            (Vec3::new(-85.0, 0.0, 60.0), 200000.0, 20.0, 16),
            (Vec3::new(-40.0, 0.0, 30.0), 200000.0, 20.0, 12),
            (Vec3::new( 85.0, 0.0, 60.0), 200000.0, 20.0, 16),
            (Vec3::new( 40.0, 0.0, 30.0), 200000.0, 20.0, 12),
            (Vec3::new(-20.0, 0.0,-60.0), 200000.0, 20.0, 16),
            (Vec3::new( 20.0, 0.0,-60.0), 200000.0, 20.0, 12),
            // Center
            (Vec3::new(  0.0, 0.0,  0.0), 200000.0, 20.0, 20),
        ],
        ai_enabled: false,
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Balance battleground scenarios (swarm-only, no building/AI)
// 2-player scenarios place bases on opposite sides of a diameter, not on
// triangle vertices, so both sides have equal map access.
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

const DUEL_NORTH: Vec3 = Vec3::new(0.0, 0.0, -35.0);
const DUEL_SOUTH: Vec3 = Vec3::new(0.0, 0.0, 35.0);

fn swarm_proof_vs_hunger() -> ScenarioConfig {
    ScenarioConfig {
        name: "swarm_proof_vs_hunger",
        description: "Proof vs Hunger: swarm-only, no building",
        player_faction: 0,
        player_base_pos: DUEL_NORTH,
        player_start_networks: NET_BUILD | NET_SWARM,
        player_start_resources: 99999.0,
        player_start_units: vec![],
        player_start_nodes: vec![],
        enemies: vec![
            enemy(1, DUEL_SOUTH, NET_BUILD | NET_SWARM, 99999.0, 5000, vec![]),
        ],
        resource_patches: vec![],
        ai_enabled: false,
    }
}

fn swarm_proof_vs_whisper() -> ScenarioConfig {
    ScenarioConfig {
        name: "swarm_proof_vs_whisper",
        description: "Proof vs Whisper: swarm-only, no building",
        player_faction: 0,
        player_base_pos: DUEL_NORTH,
        player_start_networks: NET_BUILD | NET_SWARM,
        player_start_resources: 99999.0,
        player_start_units: vec![],
        player_start_nodes: vec![],
        enemies: vec![
            enemy(2, DUEL_SOUTH, NET_BUILD | NET_SWARM, 99999.0, 5000, vec![]),
        ],
        resource_patches: vec![],
        ai_enabled: false,
    }
}

fn swarm_hunger_vs_whisper() -> ScenarioConfig {
    ScenarioConfig {
        name: "swarm_hunger_vs_whisper",
        description: "Hunger vs Whisper: swarm-only, no building",
        player_faction: 1,
        player_base_pos: DUEL_NORTH,
        player_start_networks: NET_BUILD | NET_SWARM,
        player_start_resources: 99999.0,
        player_start_units: vec![],
        player_start_nodes: vec![],
        enemies: vec![
            enemy(2, DUEL_SOUTH, NET_BUILD | NET_SWARM, 99999.0, 5000, vec![]),
        ],
        resource_patches: vec![],
        ai_enabled: false,
    }
}
