use bevy::color::LinearRgba;

// Render layers — tiny Y offsets for visual stacking, no visible gaps
pub(crate) const LAYER_GRID_LINES: f32 = 0.001;
pub(crate) const LAYER_PULSES: f32 = 0.002;
pub(crate) const LAYER_DRONES: f32 = 0.003;
pub(crate) const LAYER_WALLS: f32 = 0.004;

pub(crate) const SIM_HZ: u64 = 30;
pub(crate) const SWARM_SPEED: f32 = 6.0;
pub(crate) const SWARM_LIFETIME: f32 = 25.0;
pub(crate) const SWARM_NOISE: f32 = 2.0;
pub(crate) const SPAWNS_PER_TICK: usize = 1; // ~30/sec per spawner at 30Hz
// (SWARM_CAP_PER_BUILDING removed — now using per-faction tables PROOF_SWARM_CAP / HUNGER_SWARM_CAP)
pub(crate) const RENDER_POOL_SIZE: usize = 30_000;
pub(crate) const COLLISION_RADIUS: f32 = 0.6;
pub(crate) const COLLISION_CELL: f32 = 1.2; // spatial grid cell size (>= 2*radius)
pub(crate) const SWARM_AGGRO_RANGE: f32 = 12.0; // swarm particles steer toward enemies within this range
pub(crate) const HUNGER_ORBIT_RANGE: f32 = 12.0; // Hunger particles orbit this far from their buildings
pub(crate) const WHISPER_SPEED_MULT: f32 = 0.3;
pub(crate) const WHISPER_LIFETIME_MULT: f32 = 3.0;
pub(crate) const SWARM_HIT_RANGE: f32 = 1.0; // impact/damage range

pub(crate) const FLASH_POOL_SIZE: usize = 800;
pub(crate) const FLASH_LIFETIME: f32 = 0.15;

// Death debris
pub(crate) const DEBRIS_PER_DEATH: usize = 30;
pub(crate) const DEBRIS_POOL_SIZE: usize = 1_000;
pub(crate) const DEBRIS_LIFETIME: f32 = 2.0;
pub(crate) const DEBRIS_SPEED: f32 = 12.0;
pub(crate) const DEBRIS_GRAVITY: f32 = 20.0;

// Striker (combat unit)
pub(crate) const STRIKER_RANGE: f32 = 10.0;
pub(crate) const STRIKER_DAMAGE: i32 = 8;
pub(crate) const STRIKER_COOLDOWN: u32 = 30; // ticks between shots (~1s)

// Sweeper
pub(crate) const SWEEP_RANGE: f32 = 12.0;
pub(crate) const SWEEP_HALF_ANGLE: f32 = 1.05; // ~60 degrees each side (120 total arc)
pub(crate) const SWEEP_COOLDOWN: u32 = 20; // ticks between sweeps (~0.67s at 30Hz)
pub(crate) const SWEEP_DELAY: u32 = 5; // wind-up ticks before sweep fires

// Line Sweeper
pub(crate) const LINESWEEP_CONNECT_RANGE: f32 = 16.0;
pub(crate) const LINESWEEP_BEAM_WIDTH: f32 = 0.8;  // swarm kill zone half-width
pub(crate) const LINESWEEP_SHIELD_COOLDOWN: u32 = 150; // ticks to restore shield (~5s)

// Camera
pub(crate) const CAM_PAN_SPEED: f32 = 80.0;
pub(crate) const CAM_ZOOM_MIN: f32 = 15.0;
pub(crate) const CAM_ZOOM_MAX: f32 = 320.0;
pub(crate) const CAM_ZOOM_STEP: f32 = 8.0;
pub(crate) const CAM_SMOOTH: f32 = 8.0;

// Map (circular) — cosmic scale
pub(crate) const MAP_SIZE: f32 = 256.0;
pub(crate) const MAP_RADIUS: f32 = 128.0;

pub(crate) const SWARM_HP: i32 = 3; // swarm particles survive a few collisions, forming front-line walls

// Swarm walls
pub(crate) const WALL_SLOT_SPACING: f32 = 0.4;
pub(crate) const WALL_PARTICLE_HP: i32 = 2;
pub(crate) const WALL_ARRIVE_DIST: f32 = 0.3;

// Faction colors (r, g, b)
pub(crate) const FACTION_COLORS: [(f32, f32, f32); 3] = [
    (0.0, 0.8, 1.0),   // Proof: cyan
    (1.0, 0.2, 0.1),   // Hunger: orange-red
    (0.7, 0.4, 1.0),   // Whisper: purple
];

// Whisper node tint colors — each network type gets a distinct hue
// Used for bubble shader on Whisper buildings. (base_r, base_g, base_b, edge_r, edge_g, edge_b)
/// Returns (base_color, edge_color, ripple_pattern, ripple_strength) for a Whisper node.
/// Patterns: 0=none, 1=breathe, 2=pond, 3=chaos, 4=pulse, 5=spiral, 6=heartbeat
pub(crate) fn whisper_node_style(flag: u8) -> (LinearRgba, LinearRgba, f32, f32) {
    match flag {
        //                base_color                           edge_color                          pattern  strength
        NET_BUILD    => (LinearRgba::new(0.4, 0.2, 0.6, 1.0), LinearRgba::new(0.7, 0.4, 1.0, 1.0), 1.0, 0.4),  // Building: slow breathe
        NET_RESEARCH => (LinearRgba::new(0.2, 0.3, 0.7, 1.0), LinearRgba::new(0.4, 0.5, 1.0, 1.0), 5.0, 0.7),  // Ascension: spiral
        NET_SWARM    => (LinearRgba::new(0.3, 0.1, 0.5, 1.0), LinearRgba::new(0.6, 0.2, 0.9, 1.0), 2.0, 2.0),  // Field: strong top-down ripples
        NET_MINING   => (LinearRgba::new(0.1, 0.4, 0.5, 1.0), LinearRgba::new(0.2, 0.7, 0.8, 1.0), 4.0, 0.6),  // Power: expanding rings
        NET_DEFENSE  => (LinearRgba::new(0.5, 0.3, 0.6, 1.0), LinearRgba::new(0.8, 0.5, 1.0, 1.0), 6.0, 0.8),  // Form: heartbeat
        NET_FACTORY  => (LinearRgba::new(0.5, 0.1, 0.3, 1.0), LinearRgba::new(0.9, 0.3, 0.5, 1.0), 3.0, 1.5),  // Rage: chaos
        NET_MILITARY => (LinearRgba::new(0.2, 0.15, 0.5, 1.0), LinearRgba::new(0.4, 0.3, 0.9, 1.0), 1.0, 0.5), // Gaze: gentle breathe
        _            => (LinearRgba::new(0.3, 0.1, 0.5, 1.0), LinearRgba::new(0.6, 0.3, 0.9, 1.0), 0.0, 0.0),
    }
}

/// Legacy color-only accessor for backward compat
pub(crate) fn whisper_node_color(flag: u8) -> (LinearRgba, LinearRgba) {
    let (base, edge, _, _) = whisper_node_style(flag);
    (base, edge)
}

// Standard base positions
// Bases at ~60% radius, 120° apart
pub(crate) const PROOF_BASE_POS: (f32, f32, f32) = (-66.0, 0.0, 38.0);
pub(crate) const HUNGER_BASE_POS: (f32, f32, f32) = (66.0, 0.0, 38.0);
pub(crate) const WHISPER_BASE_POS: (f32, f32, f32) = (0.0, 0.0, -76.0);

// Network type flags (bitmask) — role slots shared across factions
// Each bit represents a functional role; factions name them differently
pub(crate) const NET_BUILD: u8    = 1 << 0; // Proof:Building,    Hunger:Building,   Whisper:Building
pub(crate) const NET_RESEARCH: u8 = 1 << 1; // Proof:Computation, Hunger:Blueprint,  Whisper:Ascension
pub(crate) const NET_SWARM: u8    = 1 << 2; // Proof:Drone,       Hunger:Hive,       Whisper:Field (+production)
pub(crate) const NET_MINING: u8   = 1 << 3; // Proof:Mining,      Hunger:Ingestion,  Whisper:Power
pub(crate) const NET_DEFENSE: u8  = 1 << 4; // Proof:Defense,     Hunger:Recycling,  Whisper:Form
pub(crate) const NET_FACTORY: u8  = 1 << 5; // Proof:Factory,     Hunger:Secretion,  Whisper:Rage
pub(crate) const NET_MILITARY: u8 = 1 << 6; // Proof:Intelligence, Hunger:Perception, Whisper:Gaze

// Network / Node
pub(crate) const NETWORK_CONNECT_RANGE: f32 = 50.0;
pub(crate) const NODE_OVERLAP_RANGE: f32 = 15.0;
pub(crate) const NETWORK_BEAM_POOL_SIZE: usize = 60;
pub(crate) const GATHER_POOL_SIZE: usize = 500;
pub(crate) const MINING_RATE: f32 = 5.0;
pub(crate) const RESEARCH_RATE: f32 = 1.0;
pub(crate) const FACTORY_COOLDOWN_TICKS: u32 = 300;
pub(crate) const DEFENSE_AURA_RANGE: f32 = 12.0;
pub(crate) const AUTO_TURRET_RANGE: f32 = 15.0;
pub(crate) const AUTO_TURRET_DAMAGE: i32 = 12;
pub(crate) const AUTO_TURRET_COOLDOWN: u32 = 45;
pub(crate) const GATHER_SWARM_SPEED: f32 = 8.0;
pub(crate) const GATHER_SPAWNS_PER_TICK: usize = 1;
pub(crate) const GATHER_PICKUP_DIST: f32 = 3.0;
pub(crate) const GATHER_DEPOSIT_DIST: f32 = 5.0;
pub(crate) const GATHER_CARRY_AMOUNT: f32 = 0.5;
pub(crate) const NODE_SWARM_RATE: usize = 5; // ~150/sec at 30Hz

// Tech tree thresholds (research_progress required for factory unit tiers)
pub(crate) const TECH_TIER_1: f32 = 50.0;   // Spawner units
pub(crate) const TECH_TIER_2: f32 = 150.0;  // Sweeper units
pub(crate) const TECH_TIER_3: f32 = 300.0;  // Striker units
pub(crate) const TECH_TIER_4: f32 = 500.0;  // Line Sweeper units

// Per-faction network names (indexed by bit position 0-6)
pub(crate) const PROOF_NET_NAMES: [&str; 7] = [
    "Building", "Computation", "Drone", "Mining", "Defense", "Factory", "Intelligence",
];
pub(crate) const HUNGER_NET_NAMES: [&str; 7] = [
    "Building", "Blueprint", "Hive", "Ingestion", "Recycling", "Secretion", "Perception",
];
pub(crate) const WHISPER_NET_NAMES: [&str; 7] = [
    "Building", "Ascension", "Field", "Integration", "Form", "Rage", "Gaze",
];
pub(crate) const FACTION_NET_NAMES: [[&str; 7]; 3] = [PROOF_NET_NAMES, HUNGER_NET_NAMES, WHISPER_NET_NAMES];

/// Get the faction-specific name for a network flag.
pub(crate) fn net_name(flag: u8, faction: u8) -> &'static str {
    let bit = flag.trailing_zeros() as usize;
    if bit < 7 && (faction as usize) < 3 {
        FACTION_NET_NAMES[faction as usize][bit]
    } else {
        "???"
    }
}

/// Whether a faction has defense aura from the given flags.
/// Hunger's bit 4 (Recycling) does NOT provide defense — they eat faster instead.
pub(crate) fn has_defense(flags: u8, faction: u8) -> bool {
    flags & NET_DEFENSE != 0 && faction != 1
}

/// Whether a faction has production capability from the given flags.
/// Whisper's Field (bit 2/Swarm slot) also provides production.
#[allow(dead_code)]
pub(crate) fn has_production(flags: u8, faction: u8) -> bool {
    if flags & NET_FACTORY != 0 { return true; }
    faction == 2 && flags & NET_SWARM != 0
}

/// Network unlock costs — player picks any network in any order.
/// Each entry: (flag, cost). All 6 are available from the start; BUILD is always free.
///
///                                        1:Research  2:Pressure  3:Economy  4:SpecA    5:Production  6:SpecB
pub(crate) const PROOF_UNLOCK: [(u8, f32); 6] = [
    (NET_RESEARCH, 100.0), // Computation
    (NET_SWARM,    100.0), // Drone
    (NET_MINING,   100.0), // Mining
    (NET_DEFENSE,  150.0), // Defense
    (NET_FACTORY,  200.0), // Factory
    (NET_MILITARY, 150.0), // Intelligence
];
pub(crate) const HUNGER_UNLOCK: [(u8, f32); 6] = [
    (NET_RESEARCH, 100.0), // Blueprint
    (NET_SWARM,    100.0), // Hive
    (NET_MINING,   100.0), // Ingestion
    (NET_DEFENSE,  150.0), // Recycling
    (NET_FACTORY,  200.0), // Secretion
    (NET_MILITARY, 150.0), // Perception
];
pub(crate) const WHISPER_UNLOCK: [(u8, f32); 6] = [
    (NET_RESEARCH, 100.0), // Ascension
    (NET_SWARM,    100.0), // Field
    (NET_MINING,   100.0), // Power
    (NET_DEFENSE,  150.0), // Form
    (NET_FACTORY,  200.0), // Rage
    (NET_MILITARY, 150.0), // Gaze
];
pub(crate) const FACTION_UNLOCK: [&[(u8, f32)]; 3] = [&PROOF_UNLOCK, &HUNGER_UNLOCK, &WHISPER_UNLOCK];

pub(crate) const NODE_COST: f32 = 200.0;

/// Get the unlock table for a faction (unordered — player picks).
pub(crate) fn faction_unlock(faction: u8) -> &'static [(u8, f32)] {
    if (faction as usize) < 3 { FACTION_UNLOCK[faction as usize] } else { &PROOF_UNLOCK }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// FACTION BALANCE TABLES — edit these to tune gameplay
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Swarm spawn rates per faction.
/// Each entry: (particles_per_tick_per_spawner, cap_per_node)
///
/// Proof (Drone network):  Steady, reliable stream
/// Hunger (Hive network):  Base rate + consume-and-grow multiplier (see HUNGER_KILL_RATE_BONUS)
/// Whisper (Field network): No particles; uses field HP pump instead
///
/// Swarm scaling tables — indexed by number of swarm/pressure nodes (0 = none, 1 = base, etc.)
/// Proof (Drone network): spawn rate per tick, particle cap
///                                         0      1      2      3      4      5      6      7      8
pub(crate) const PROOF_SPAWN_RATE: [usize; 9] = [0,     2,     3,     4,     5,     6,     7,     8,     9];
pub(crate) const PROOF_SWARM_CAP:  [usize; 9] = [0,  1000,  2000,  3000,  4000,  5000,  6000,  7000,  8000];

/// Hunger (Hive network): spawn rate per tick, particle cap
///                                          0      1      2      3      4      5      6      7      8
pub(crate) const HUNGER_SPAWN_RATE: [usize; 9] = [0,     1,     2,     3,     4,     5,     6,     7,     8];
pub(crate) const HUNGER_SWARM_CAP:  [usize; 9] = [0,   400,   700,  1000,  1300,  1600,  1900,  2200,  2500];

/// Hunger consume-and-grow: kills boost spawn rate by this factor per 50 kills/tick, up to max
pub(crate) const HUNGER_KILL_RATE_BONUS: u32 = 50;  // kills per +1x multiplier
pub(crate) const HUNGER_KILL_RATE_MAX: u32 = 3;     // max multiplier

/// Whisper field HP
pub(crate) const WHISPER_FIELD_PUMP_RADIUS: i32 = 3;     // cells around each node that get pumped
pub(crate) const WHISPER_FIELD_DIFFUSE_RATE: f32 = 0.15; // fraction of HP shared to neighbors/sec

/// Whisper field scaling tables — indexed by number of Field nodes
/// Map = 96x96, cell = 4x4, 576 total cells
/// 1 node ≈ 1/16 map (36 cells), 2 ≈ 1/8, 3 ≈ 1/4, 4 ≈ 1/2, 5 ≈ full
///
/// Total HP cap for the entire field network
///                                   0       1       2       3        4        5        6        7        8
pub(crate) const WHISPER_FIELD_CAP: [f32; 9] = [
                                   0.0,  200.0,  400.0,  800.0,  1600.0,  3200.0,  4200.0,  5000.0,  5800.0,
];
/// HP pumped per second (total across all nodes)
/// Tier 1 fills in 30s, others fill in 60s
///                                    0      1      2      3       4       5       6       7       8
pub(crate) const WHISPER_FIELD_PUMP: [f32; 9] = [
                                    0.0,   6.7,   6.7,  13.3,   26.7,   53.3,   70.0,   83.3,   96.7,
];

/// Damage table — what each faction's swarm deals and takes per collision
///
///                              | deal_to_swarm | deal_to_field | take_from_swarm | take_from_field |
pub(crate) const PROOF_DAMAGE:  [i32; 4] = [1, 1, 1, 1]; // [deal_swarm, deal_field, take_swarm, take_field]
pub(crate) const HUNGER_DAMAGE: [i32; 4] = [1, 1, 1, 1];
pub(crate) const WHISPER_DAMAGE: [i32; 4] = [0, 0, 1, 1]; // field takes damage but particles deal 0

/// Swarm particle HP per faction (how many hits before death)
pub(crate) const PROOF_SWARM_HP: i32 = 3;
pub(crate) const HUNGER_SWARM_HP: i32 = 3;

// Turret and unit stats are defined via AUTO_TURRET_*, STRIKER_*, SWEEP_*, LINESWEEP_* above

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// NETWORK COMBO MECHANICS
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Hunger: Hive + Ingestion — chance to spawn a new swarmling on kill
pub(crate) const CONSUMPTION_SPAWN_CHANCE: f32 = 0.2;

/// Hunger: Hive + Recycling — dead swarmlings split into 2 weaker ones
pub(crate) const FISSION_HP: i32 = 1;

/// Whisper: Field + Rage — membrane damage = cell HP / this divisor
pub(crate) const BURNING_BOUNDARY_DIVISOR: f32 = 5.0;

/// Whisper: Rage + Gaze — rage generated per enemy particle seen per second
pub(crate) const RAGE_PER_ENEMY_SEEN: f32 = 0.5;
/// Whisper: base rage from just having Gaze (slower without enemies)
pub(crate) const RAGE_PASSIVE_RATE: f32 = 0.1;

/// Proof: Defense — damage per second to enemies on defense grid cells
pub(crate) const DEFENSE_GRID_DPS: f32 = 2.0;
