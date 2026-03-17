pub(crate) const SIM_HZ: u64 = 30;
pub(crate) const SWARM_SPEED: f32 = 6.0;
pub(crate) const SWARM_LIFETIME: f32 = 25.0;
pub(crate) const SWARM_NOISE: f32 = 2.0;
pub(crate) const SPAWNS_PER_TICK: usize = 3; // ~90/sec per spawner at 30Hz
pub(crate) const SWARM_CAP_PER_BUILDING: usize = 2_000; // each swarm-network building adds this to team cap
pub(crate) const RENDER_POOL_SIZE: usize = 30_000;
pub(crate) const COLLISION_RADIUS: f32 = 0.6;
pub(crate) const COLLISION_CELL: f32 = 1.2; // spatial grid cell size (>= 2*radius)
pub(crate) const SWARM_AGGRO_RANGE: f32 = 12.0; // swarm particles steer toward enemies within this range
pub(crate) const HUNGER_ORBIT_RANGE: f32 = 12.0; // Hunger particles orbit this far from their buildings
pub(crate) const WHISPER_SPEED_MULT: f32 = 0.3;
pub(crate) const WHISPER_LIFETIME_MULT: f32 = 3.0;
pub(crate) const SWARM_HIT_RANGE: f32 = 1.0; // impact/damage range

pub(crate) const FLASH_POOL_SIZE: usize = 2_000;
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
pub(crate) const CAM_PAN_SPEED: f32 = 30.0;
pub(crate) const CAM_ZOOM_MIN: f32 = 10.0;
pub(crate) const CAM_ZOOM_MAX: f32 = 120.0;
pub(crate) const CAM_ZOOM_STEP: f32 = 3.0;
pub(crate) const CAM_SMOOTH: f32 = 8.0;

// Map
pub(crate) const MAP_SIZE: f32 = 96.0;

pub(crate) const SWARM_HP: i32 = 3; // swarm particles survive a few collisions, forming front-line walls

// Swarm walls
pub(crate) const WALL_SLOT_SPACING: f32 = 0.4;
pub(crate) const WALL_PARTICLE_HP: i32 = 2;
pub(crate) const WALL_ARRIVE_DIST: f32 = 0.3;

// Network type flags (bitmask)
pub(crate) const NET_BUILD: u8    = 1 << 0;
pub(crate) const NET_RESEARCH: u8 = 1 << 1;
pub(crate) const NET_SWARM: u8    = 1 << 2;
pub(crate) const NET_MINING: u8   = 1 << 3;
pub(crate) const NET_DEFENSE: u8  = 1 << 4; // shield aura for nearby friendlies
pub(crate) const NET_FACTORY: u8  = 1 << 5;
pub(crate) const NET_MILITARY: u8 = 1 << 6; // auto-turrets on colossi

// Network / Colossus
pub(crate) const NETWORK_CONNECT_RANGE: f32 = 20.0;
pub(crate) const COLOSSUS_OVERLAP_RANGE: f32 = 15.0;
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
pub(crate) const COLOSSUS_SWARM_RATE: usize = 17; // ~510/sec at 30Hz

// Tech tree thresholds (research_progress required for factory unit tiers)
pub(crate) const TECH_TIER_1: f32 = 50.0;   // Spawner units
pub(crate) const TECH_TIER_2: f32 = 150.0;  // Sweeper units
pub(crate) const TECH_TIER_3: f32 = 300.0;  // Striker units
pub(crate) const TECH_TIER_4: f32 = 500.0;  // Line Sweeper units

// Network unlock costs (resource cost to unlock at home base)
pub(crate) const UNLOCK_ORDER: [(u8, f32); 6] = [
    (NET_RESEARCH, 50.0),
    (NET_SWARM,   100.0),
    (NET_MINING,  150.0),
    (NET_MILITARY, 200.0),
    (NET_DEFENSE, 250.0),
    (NET_FACTORY, 300.0),
];
pub(crate) const COLOSSUS_COST: f32 = 200.0;
