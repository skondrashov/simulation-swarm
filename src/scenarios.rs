use bevy::prelude::*;

use crate::constants::*;

pub(crate) struct EnemyConfig {
    pub faction: u8,
    pub base_pos: Vec3,
    pub start_networks: u8,
    pub start_resources: f32,
    pub hp: i32,
    pub colossi: Vec<(Vec3, u8, u8)>,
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
    pub enemies: Vec<EnemyConfig>,
    pub resource_patches: Vec<(Vec3, f32, f32, usize)>,
}

fn enemy(faction: u8, pos: Vec3, networks: u8, resources: f32, hp: i32, colossi: Vec<(Vec3, u8, u8)>) -> EnemyConfig {
    EnemyConfig { faction, base_pos: pos, start_networks: networks, start_resources: resources, hp, colossi }
}

fn std_patches_2way() -> Vec<(Vec3, f32, f32, usize)> {
    vec![
        (Vec3::new(-42.0, 0.0, 36.0), 1000.0, 10.0, 16),
        (Vec3::new(-18.0, 0.0, 20.0),  500.0,  5.0, 10),
        (Vec3::new( 42.0, 0.0, 36.0), 1000.0, 10.0, 16),
        (Vec3::new( 18.0, 0.0, 20.0),  500.0,  5.0, 10),
        (Vec3::new(  0.0, 0.0, 10.0),  800.0,  8.0, 14),
    ]
}

fn hunger_6_colossi() -> Vec<(Vec3, u8, u8)> {
    vec![
        (Vec3::new(20.0, 0.0, 28.0), NET_SWARM, 1),
        (Vec3::new(40.0, 0.0, 28.0), NET_SWARM, 1),
        (Vec3::new(30.0, 0.0, 18.0), NET_MINING, 1),
        (Vec3::new(30.0, 0.0, 38.0), NET_DEFENSE, 1),
        (Vec3::new(22.0, 0.0, 20.0), NET_FACTORY, 1),
        (Vec3::new(38.0, 0.0, 20.0), NET_RESEARCH, 1),
    ]
}

fn proof_6_colossi() -> Vec<(Vec3, u8, u8)> {
    vec![
        (Vec3::new(-40.0, 0.0, 28.0), NET_SWARM, 1),
        (Vec3::new(-20.0, 0.0, 28.0), NET_SWARM, 1),
        (Vec3::new(-30.0, 0.0, 18.0), NET_MINING, 1),
        (Vec3::new(-30.0, 0.0, 38.0), NET_DEFENSE, 1),
        (Vec3::new(-38.0, 0.0, 20.0), NET_FACTORY, 1),
        (Vec3::new(-22.0, 0.0, 20.0), NET_RESEARCH, 1),
    ]
}

const ALL_NETS: u8 = NET_BUILD | NET_RESEARCH | NET_SWARM | NET_MINING | NET_MILITARY | NET_DEFENSE | NET_FACTORY;

pub(crate) fn proof_sandbox() -> ScenarioConfig {
    ScenarioConfig {
        name: "Proof Sandbox",
        description: "Test Proof grid mechanics vs dummy",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 2000.0,
        player_start_units: vec![],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), NET_BUILD, 0.0, 999_999_999, vec![])],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn proof_vs_hunger() -> ScenarioConfig {
    ScenarioConfig {
        name: "Proof vs Hunger",
        description: "Proof vs Hunger with 6 colossi",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 500.0,
        player_start_units: vec![],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 500.0, 2000, hunger_6_colossi())],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn hunger_sandbox() -> ScenarioConfig {
    ScenarioConfig {
        name: "Hunger Sandbox",
        description: "Test Hunger swarm mechanics vs dummy",
        player_faction: 1,
        player_base_pos: Vec3::new(30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 2000.0,
        player_start_units: vec![],
        enemies: vec![enemy(0, Vec3::new(-30.0, 0.0, 28.0), NET_BUILD, 0.0, 999_999_999, vec![])],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn mirror_proof_vs_proof() -> ScenarioConfig {
    ScenarioConfig {
        name: "Mirror: Proof vs Proof",
        description: "Symmetric Proof match, BUILD only",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 500.0,
        player_start_units: vec![],
        enemies: vec![enemy(0, Vec3::new(30.0, 0.0, 28.0), NET_BUILD, 500.0, 2000, vec![])],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn whisper_sandbox() -> ScenarioConfig {
    ScenarioConfig {
        name: "Whisper Sandbox",
        description: "Test Whisper fog mechanics vs dummy",
        player_faction: 2,
        player_base_pos: Vec3::new(0.0, 0.0, -35.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 2000.0,
        player_start_units: vec![],
        enemies: vec![enemy(0, Vec3::new(-30.0, 0.0, 28.0), NET_BUILD, 0.0, 999_999_999, vec![])],
        resource_patches: vec![
            (Vec3::new(-12.0, 0.0, -28.0), 1000.0, 10.0, 16),
            (Vec3::new( 12.0, 0.0, -28.0),  500.0,  5.0, 10),
            (Vec3::new(-42.0, 0.0,  36.0), 1000.0, 10.0, 16),
            (Vec3::new(  0.0, 0.0,   0.0),  800.0,  8.0, 14),
        ],
    }
}

pub(crate) fn whisper_vs_hunger() -> ScenarioConfig {
    ScenarioConfig {
        name: "Whisper vs Hunger",
        description: "Whisper vs Hunger with 6 colossi",
        player_faction: 2,
        player_base_pos: Vec3::new(0.0, 0.0, -35.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 500.0,
        player_start_units: vec![],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 500.0, 2000, hunger_6_colossi())],
        resource_patches: vec![
            (Vec3::new(-12.0, 0.0, -28.0), 1000.0, 10.0, 16),
            (Vec3::new( 12.0, 0.0, -28.0),  500.0,  5.0, 10),
            (Vec3::new( 42.0, 0.0,  36.0), 1000.0, 10.0, 16),
            (Vec3::new(  0.0, 0.0,   0.0),  800.0,  8.0, 14),
        ],
    }
}

pub(crate) fn hunger_vs_proof() -> ScenarioConfig {
    ScenarioConfig {
        name: "Hunger vs Proof",
        description: "Hunger vs Proof with 6 colossi",
        player_faction: 1,
        player_base_pos: Vec3::new(30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 500.0,
        player_start_units: vec![],
        enemies: vec![enemy(0, Vec3::new(-30.0, 0.0, 28.0), ALL_NETS, 500.0, 2000, proof_6_colossi())],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn rush() -> ScenarioConfig {
    ScenarioConfig {
        name: "Rush",
        description: "Both start with SWARM, 300 res, fast action",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD | NET_SWARM,
        player_start_resources: 300.0,
        player_start_units: vec![],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), NET_BUILD | NET_SWARM, 300.0, 2000, vec![])],
        resource_patches: vec![(Vec3::new(0.0, 0.0, 28.0), 1200.0, 12.0, 20)],
    }
}

pub(crate) fn full_tech() -> ScenarioConfig {
    ScenarioConfig {
        name: "Full Tech",
        description: "All networks, 1000 res, enemy has 6 colossi",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: ALL_NETS,
        player_start_resources: 1000.0,
        player_start_units: vec![],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 1000.0, 2000, hunger_6_colossi())],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn gauntlet() -> ScenarioConfig {
    ScenarioConfig {
        name: "Gauntlet",
        description: "Proof vs 8-colossus Hunger fortress",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD,
        player_start_resources: 500.0,
        player_start_units: vec![],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 800.0, 2000, vec![
            (Vec3::new(20.0, 0.0, 28.0), NET_SWARM, 1),
            (Vec3::new(40.0, 0.0, 28.0), NET_SWARM, 1),
            (Vec3::new(30.0, 0.0, 18.0), NET_MINING, 1),
            (Vec3::new(30.0, 0.0, 38.0), NET_DEFENSE, 1),
            (Vec3::new(22.0, 0.0, 20.0), NET_FACTORY, 1),
            (Vec3::new(38.0, 0.0, 20.0), NET_RESEARCH, 1),
            (Vec3::new(25.0, 0.0, 34.0), NET_DEFENSE, 1),
            (Vec3::new(35.0, 0.0, 34.0), NET_SWARM, 1),
        ])],
        resource_patches: std_patches_2way(),
    }
}

/// 3-way swarm battle: all factions, triangular map, SWARM unlocked
pub(crate) fn three_way_swarm() -> ScenarioConfig {
    ScenarioConfig {
        name: "Three-Way Swarm",
        description: "3 factions, triangular map, all have SWARM. Pure swarm battle.",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD | NET_SWARM,
        player_start_resources: 500.0,
        player_start_units: vec![],
        enemies: vec![
            enemy(1, Vec3::new(30.0, 0.0, 28.0), NET_BUILD | NET_SWARM, 500.0, 2000, vec![]),
            enemy(2, Vec3::new(0.0, 0.0, -35.0), NET_BUILD | NET_SWARM, 500.0, 2000, vec![]),
        ],
        resource_patches: vec![
            // Near each base
            (Vec3::new(-40.0, 0.0, 36.0), 800.0, 8.0, 12),
            (Vec3::new( 40.0, 0.0, 36.0), 800.0, 8.0, 12),
            (Vec3::new(  0.0, 0.0,-28.0), 800.0, 8.0, 12),
            // Contested centers between each pair
            (Vec3::new(  0.0, 0.0, 28.0), 600.0, 7.0, 10),
            (Vec3::new(-15.0, 0.0, -5.0), 600.0, 7.0, 10),
            (Vec3::new( 15.0, 0.0, -5.0), 600.0, 7.0, 10),
        ],
    }
}

/// 3-way with full tech and resources — late-game chaos
pub(crate) fn three_way_full() -> ScenarioConfig {
    ScenarioConfig {
        name: "Three-Way Full",
        description: "3 factions, all networks, 1500 res. Build empires and clash.",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: ALL_NETS,
        player_start_resources: 1500.0,
        player_start_units: vec![],
        enemies: vec![
            enemy(1, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 1500.0, 2000, vec![]),
            enemy(2, Vec3::new(0.0, 0.0, -35.0), ALL_NETS, 1500.0, 2000, vec![]),
        ],
        resource_patches: vec![
            (Vec3::new(-40.0, 0.0, 36.0), 1000.0, 10.0, 16),
            (Vec3::new( 40.0, 0.0, 36.0), 1000.0, 10.0, 16),
            (Vec3::new(  0.0, 0.0,-28.0), 1000.0, 10.0, 16),
            (Vec3::new(  0.0, 0.0, 28.0),  600.0,  7.0, 10),
            (Vec3::new(-15.0, 0.0, -5.0),  600.0,  7.0, 10),
            (Vec3::new( 15.0, 0.0, -5.0),  600.0,  7.0, 10),
        ],
    }
}

/// Proof grid vs Whisper fog — structured order meets chaotic expansion
pub(crate) fn proof_vs_whisper() -> ScenarioConfig {
    ScenarioConfig {
        name: "Proof vs Whisper",
        description: "Grid territory vs fog field. Order vs chaos.",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD | NET_SWARM,
        player_start_resources: 800.0,
        player_start_units: vec![],
        enemies: vec![enemy(2, Vec3::new(30.0, 0.0, -28.0), NET_BUILD | NET_SWARM, 800.0, 2000, vec![])],
        resource_patches: vec![
            (Vec3::new(-42.0, 0.0, 36.0), 1000.0, 10.0, 16),
            (Vec3::new(-18.0, 0.0, 20.0),  500.0,  5.0, 10),
            (Vec3::new( 42.0, 0.0,-20.0), 1000.0, 10.0, 16),
            (Vec3::new( 18.0, 0.0,-20.0),  500.0,  5.0, 10),
            (Vec3::new(  0.0, 0.0,  0.0),  800.0,  8.0, 14),
        ],
    }
}

/// Proof with full tech vs Hunger with just swarm — test all Proof units against a swarm tide
pub(crate) fn proof_full_vs_hunger_swarm() -> ScenarioConfig {
    ScenarioConfig {
        name: "Whisper Army vs Hunger Swarm",
        description: "Full Whisper tech + starting army vs Hunger swarm.",
        player_faction: 2,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: ALL_NETS,
        player_start_resources: 1500.0,
        player_start_units: vec![
            (Vec3::new(-26.0, 0.5, 20.0), 1), // Sweeper
            (Vec3::new(-22.0, 0.5, 20.0), 1), // Sweeper
            (Vec3::new(-18.0, 0.5, 20.0), 1), // Sweeper
        ],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), NET_BUILD | NET_SWARM, 0.0, 2000, vec![])],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn proof_army_vs_hunger() -> ScenarioConfig {
    ScenarioConfig {
        name: "Proof Army vs Hunger Swarm",
        description: "Full Proof tech + starting army vs Hunger swarm.",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: ALL_NETS,
        player_start_resources: 1500.0,
        player_start_units: vec![
            (Vec3::new(-26.0, 0.5, 20.0), 1), // Sweeper
            (Vec3::new(-22.0, 0.5, 20.0), 1), // Sweeper
            (Vec3::new(-18.0, 0.5, 20.0), 1), // Sweeper
        ],
        enemies: vec![enemy(1, Vec3::new(30.0, 0.0, 28.0), NET_BUILD | NET_SWARM, 0.0, 2000, vec![])],
        resource_patches: std_patches_2way(),
    }
}

/// Proof starts with established territory (4 swarm colossi + military turret)
/// vs aggressive Hunger with full tech and multiple swarm spawners.
/// Tests territory denial (enemy slowdown) and territory healing.
fn proof_territory_defense() -> ScenarioConfig {
    ScenarioConfig {
        name: "Territory Defense",
        description: "Established Proof territory vs Hunger swarm rush",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD | NET_RESEARCH | NET_SWARM | NET_MINING | NET_MILITARY,
        player_start_resources: 800.0,
        player_start_units: vec![],
        enemies: vec![
            enemy(1, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 500.0, 2000, vec![
                (Vec3::new(20.0, 0.0, 28.0), NET_SWARM, 1),
                (Vec3::new(40.0, 0.0, 28.0), NET_SWARM, 1),
                (Vec3::new(30.0, 0.0, 18.0), NET_SWARM, 1),
                (Vec3::new(30.0, 0.0, 38.0), NET_FACTORY, 1),
            ]),
        ],
        resource_patches: std_patches_2way(),
    }
}

pub(crate) fn all_scenarios() -> Vec<ScenarioConfig> {
    vec![
        proof_sandbox(),       // 1
        proof_vs_hunger(),     // 2
        hunger_sandbox(),      // 3
        mirror_proof_vs_proof(), // 4
        whisper_sandbox(),     // 5
        whisper_vs_hunger(),   // 6
        hunger_vs_proof(),     // 7
        rush(),                // 8
        full_tech(),           // 9
        gauntlet(),            // 0
        three_way_swarm(),     // A
        three_way_full(),      // B
        proof_vs_whisper(),    // C
        proof_full_vs_hunger_swarm(), // D
        proof_army_vs_hunger(),       // E
        proof_territory_defense(),    // F
        hunger_feeding_frenzy(),      // G
        combo_lab(),                  // H
        whisper_fog_wall(),           // I
    ]
}

/// Hunger starts with swarm pressure and must consume enemy particles to snowball.
/// Tests consume mechanic (HP gain on kill) and density damage.
fn hunger_feeding_frenzy() -> ScenarioConfig {
    ScenarioConfig {
        name: "Feeding Frenzy",
        description: "Hunger consume-and-grow vs entrenched Proof",
        player_faction: 1,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD | NET_RESEARCH | NET_SWARM | NET_MINING,
        player_start_resources: 600.0,
        player_start_units: vec![],
        enemies: vec![
            enemy(0, Vec3::new(30.0, 0.0, 28.0), NET_BUILD | NET_RESEARCH | NET_SWARM | NET_MILITARY | NET_DEFENSE, 800.0, 2000, vec![
                (Vec3::new(20.0, 0.0, 28.0), NET_SWARM, 1),
                (Vec3::new(40.0, 0.0, 28.0), NET_SWARM, 1),
                (Vec3::new(30.0, 0.0, 38.0), NET_MILITARY, 1),
            ]),
        ],
        resource_patches: std_patches_2way(),
    }
}

/// All networks unlocked, high resources. Sandbox for testing combo effects.
fn combo_lab() -> ScenarioConfig {
    ScenarioConfig {
        name: "Combo Lab",
        description: "All networks + 5000 resources — test network combos",
        player_faction: 0,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: ALL_NETS,
        player_start_resources: 5000.0,
        player_start_units: vec![],
        enemies: vec![
            enemy(1, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 5000.0, 3000, vec![]),
        ],
        resource_patches: vec![
            (Vec3::new(-42.0, 0.0, 36.0), 10000.0, 20.0, 20),
            (Vec3::new(-18.0, 0.0, 20.0), 10000.0, 20.0, 20),
            (Vec3::new( 42.0, 0.0, 36.0), 10000.0, 20.0, 20),
            (Vec3::new( 18.0, 0.0, 20.0), 10000.0, 20.0, 20),
            (Vec3::new(  0.0, 0.0,  0.0), 10000.0, 20.0, 20),
        ],
    }
}

/// Whisper starts with heavy fog coverage (4 swarm colossi) vs aggressive Proof.
/// Tests fog attrition (enemy lifetime drain) and pushback denial.
fn whisper_fog_wall() -> ScenarioConfig {
    ScenarioConfig {
        name: "Fog Wall",
        description: "Whisper fog attrition vs Proof grid advance",
        player_faction: 2,
        player_base_pos: Vec3::new(-30.0, 0.0, 28.0),
        player_start_networks: NET_BUILD | NET_RESEARCH | NET_SWARM | NET_DEFENSE,
        player_start_resources: 800.0,
        player_start_units: vec![],
        enemies: vec![
            enemy(0, Vec3::new(30.0, 0.0, 28.0), ALL_NETS, 600.0, 2000, vec![
                (Vec3::new(20.0, 0.0, 28.0), NET_SWARM, 1),
                (Vec3::new(40.0, 0.0, 28.0), NET_SWARM, 1),
                (Vec3::new(30.0, 0.0, 18.0), NET_MINING, 1),
                (Vec3::new(30.0, 0.0, 38.0), NET_MILITARY, 1),
            ]),
        ],
        resource_patches: std_patches_2way(),
    }
}
