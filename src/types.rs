use bevy::prelude::*;
use std::collections::HashMap;

use crate::constants::*;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Particle buffers (flat Vecs, not ECS)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// What a Proof drone is currently doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[allow(dead_code)]
pub(crate) enum DroneMode {
    /// Free-flying, seeking a grid node to settle on
    #[default]
    Free,
    /// Settled on a grid node, holding position (forms territory)
    Grid,
    /// Attacking enemy targets (swarm combat)
    Combat,
    /// Mining resources at a resource patch
    Mining,
    /// Scouting ahead of the grid frontier
    Scout,
    /// Assigned to build/hold a wall segment
    Wall,
}

#[derive(Clone, Copy)]
pub(crate) struct SwarmParticle {
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    pub(crate) lifetime: f32,
    pub(crate) owner: u8,
    pub(crate) hp: i32,
    pub(crate) building_dmg: i32,
    pub(crate) is_wall: bool,
    pub(crate) grid_node: Option<(i32, i32)>,
    pub(crate) mode: DroneMode,
}

#[derive(Clone, Copy)]
pub(crate) struct FlashParticle {
    pub(crate) pos: Vec3,
    pub(crate) lifetime: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct DebrisParticle {
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    pub(crate) lifetime: f32,
    pub(crate) owner: u8,
}

#[derive(Resource)]
pub(crate) struct SwarmBuffer {
    pub(crate) particles: Vec<SwarmParticle>,
}

impl Default for SwarmBuffer {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(RENDER_POOL_SIZE),
        }
    }
}

#[derive(Resource)]
pub(crate) struct FlashBuffer {
    pub(crate) particles: Vec<FlashParticle>,
}

impl Default for FlashBuffer {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(FLASH_POOL_SIZE),
        }
    }
}

#[derive(Resource)]
pub(crate) struct DebrisBuffer {
    pub(crate) particles: Vec<DebrisParticle>,
}

impl Default for DebrisBuffer {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(DEBRIS_POOL_SIZE),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GatherParticle {
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    #[allow(dead_code)]
    pub(crate) owner: u8,
    #[allow(dead_code)]
    pub(crate) hp: i32,
    pub(crate) carrying: bool,
    pub(crate) target: Vec3,
    pub(crate) home: Vec3,
}

#[derive(Resource)]
pub(crate) struct GatherBuffer {
    pub(crate) particles: Vec<GatherParticle>,
}

impl Default for GatherBuffer {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(GATHER_POOL_SIZE),
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// ECS Components
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Component, Clone, Copy)]
pub(crate) struct Owner(pub(crate) u8);

#[derive(Component)]
#[allow(dead_code)]
pub(crate) struct SwarmSpawner {
    pub(crate) target: Vec3,
    pub(crate) rate: usize,
}

#[derive(Component)]
pub(crate) struct Health {
    pub(crate) current: i32,
    pub(crate) max: i32,
}

#[derive(Component)]
pub(crate) struct UnitAttacker {
    pub(crate) range: f32,
    pub(crate) damage: i32,
    pub(crate) cooldown: u32,
    pub(crate) timer: u32,
    #[allow(dead_code)]
    pub(crate) target: Option<Entity>,
}

#[derive(Component)]
pub(crate) struct AttackBeam {
    pub(crate) timer: f32,
}

#[derive(Component)]
pub(crate) struct Building;

#[derive(Component)]
pub(crate) struct MobileUnit {
    pub(crate) speed: f32,
    pub(crate) move_target: Option<Vec3>,
}

#[derive(Component)]
pub(crate) struct SwarmClearer {
    pub(crate) cooldown_timer: u32,
    pub(crate) windup_timer: u32,
    pub(crate) firing: bool,
}

#[derive(Component)]
pub(crate) struct LineSweeper;

#[derive(Component)]
pub(crate) struct Shield {
    pub(crate) active: bool,
    pub(crate) cooldown: u32,
}

#[derive(Component)]
pub(crate) struct Selected;

#[derive(Component)]
pub(crate) struct HealthBarBg;

#[derive(Component)]
pub(crate) struct HealthBarFill;

#[derive(Component)]
pub(crate) struct SwarmRenderEntity {
    pub(crate) index: usize,
}

#[derive(Component)]
pub(crate) struct FlashRenderEntity {
    pub(crate) index: usize,
}

#[derive(Component)]
pub(crate) struct DebrisRenderEntity {
    pub(crate) index: usize,
}

#[derive(Component)]
pub(crate) struct BubbleEdgeEntity {
    #[allow(dead_code)]
    pub(crate) index: usize,
}

#[derive(Component)]
pub(crate) struct WhisperBeamEntity;

#[derive(Component)]
pub(crate) struct HungerBeamEntity;

#[derive(Component)]
pub(crate) struct ProofGridLine;

/// Marker: this building needs to displace grid drones on the next tick.
#[derive(Component)]
pub(crate) struct NeedsGridDisplacement;

/// Marker for Proof building edge ring visuals.
#[derive(Component)]
pub(crate) struct ProofEdgeRing;

/// Preview wireframe shown while hovering in build mode.
#[derive(Component)]
pub(crate) struct BuildPreview;

/// Connection line from preview to nearest building.
#[derive(Component)]
pub(crate) struct BuildPreviewConnection;

/// A face (triangle) rotating into place during building assembly.
#[derive(Component)]
pub(crate) struct AssemblyFace {
    /// World-space center of this face when fully assembled
    pub target_center: Vec3,
    /// Rotation from mesh-local to final orientation
    pub target_rotation: Quat,
    /// This face's index (for staggering)
    pub face_index: usize,
    pub total_faces: usize,
    pub duration: f32,
}

/// The glowing probe light that travels along the grid during Probe phase.
#[derive(Component)]
pub(crate) struct ConstructionProbe;

/// A trail beam segment left behind by the construction probe.
#[derive(Component)]
pub(crate) struct ProbeTrailSegment;

/// A building under construction — animates before becoming a real node.
#[derive(Component)]
pub(crate) struct BuildingConstruction {
    pub phase: ConstructionPhase,
    pub target_pos: Vec3,
    pub owner: u8,
    pub flag: u8,
    pub enemy_pos: Vec3,
    pub timer: f32,
    /// Grid path from home to target (for probe animation)
    pub probe_path: Vec<(i32, i32)>,
    pub probe_progress: f32,
    /// World-space waypoints for probe travel (computed once)
    pub probe_waypoints: Vec<Vec3>,
    /// Number of trail segments already spawned behind the probe
    pub probe_trail_count: usize,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ConstructionPhase {
    // Proof phases
    Probe,      // light traveling along grid from home base
    Displace,   // drones at target location exiting grid
    Assemble,   // edges flying in and rotating into place
    // Whisper phases
    Rift,       // spawn with bounce
    // Final
    Done,       // spawn the real building
}

/// Whisper building bounce animation — stores target scale.
#[derive(Component)]
pub(crate) struct WhisperRiftVisual {
    pub target_scale: Vec3,
    pub timer: f32,
}

/// Tag for the Whisper home base tendril — scales XZ to match field radius.
#[derive(Component)]
pub(crate) struct WhisperTendril {
    /// The bottom_radius the mesh was generated with (for scale=1.0)
    pub base_flare_radius: f32,
    /// Current HP ratio of the zone underneath (0.0 = dead, 1.0 = full)
    pub zone_hp_ratio: f32,
    /// Last membrane height used for mesh generation (avoids unnecessary rebuilds)
    pub last_base_y: f32,
}

/// Per-Proof-player grid transform. Computed once at game start.
/// The grid is rotated so opponents sit at 45° (diagonal travel).
#[derive(Resource, Clone)]
pub(crate) struct ProofGridTransform {
    pub origin: Vec2,
    #[allow(dead_code)]
    pub angle: f32,
    pub cos_a: f32,
    pub sin_a: f32,
}

impl Default for ProofGridTransform {
    fn default() -> Self {
        Self { origin: Vec2::ZERO, angle: 0.0, cos_a: 1.0, sin_a: 0.0 }
    }
}

impl ProofGridTransform {
    /// Compute from home base and enemy positions.
    /// Grid Y axis bisects the enemies; each enemy is at 45° from an axis.
    pub fn from_bases(home: Vec2, enemies: &[Vec2]) -> Self {
        let angle = if enemies.is_empty() {
            0.0
        } else if enemies.len() == 1 {
            // Single enemy: rotate so enemy is at 45° (diagonal)
            let to_enemy = enemies[0] - home;
            to_enemy.y.atan2(to_enemy.x) - std::f32::consts::FRAC_PI_4
        } else {
            // Multiple enemies: Y axis bisects them
            let avg_dir: Vec2 = enemies.iter()
                .map(|e| (*e - home).normalize_or_zero())
                .sum::<Vec2>()
                .normalize_or_zero();
            avg_dir.y.atan2(avg_dir.x) - std::f32::consts::FRAC_PI_2
        };
        Self {
            origin: home,
            angle,
            cos_a: angle.cos(),
            sin_a: angle.sin(),
        }
    }

    /// World XZ → local grid coordinates
    pub fn world_to_grid(&self, world: Vec2) -> Vec2 {
        let rel = world - self.origin;
        Vec2::new(
            rel.x * self.cos_a + rel.y * self.sin_a,
            -rel.x * self.sin_a + rel.y * self.cos_a,
        )
    }

    /// Local grid → world XZ
    pub fn grid_to_world(&self, grid: Vec2) -> Vec2 {
        Vec2::new(
            grid.x * self.cos_a - grid.y * self.sin_a + self.origin.x,
            grid.x * self.sin_a + grid.y * self.cos_a + self.origin.y,
        )
    }

    /// Snap a world position to the nearest grid node
    pub fn snap_to_node(&self, world: Vec2) -> (i32, i32) {
        let g = self.world_to_grid(world);
        (g.x.round() as i32, g.y.round() as i32)
    }

    /// Snap a world position to the nearest grid line intersection (where lines cross = integer grid coords)
    pub fn snap_to_intersection(&self, world: Vec2) -> Vec2 {
        let g = self.world_to_grid(world);
        let snapped = Vec2::new(g.x.round(), g.y.round());
        self.grid_to_world(snapped)
    }

    /// Get world position of a grid node
    pub fn node_world_pos(&self, gx: i32, gz: i32) -> Vec2 {
        self.grid_to_world(Vec2::new(gx as f32, gz as f32))
    }

    /// Compute an L-shaped path between two world positions along grid lines.
    /// Returns line segments (start, end) that follow grid-X first, then grid-Z.
    /// Convention: always route from the point with smaller grid-X first.
    pub fn grid_l_path(&self, a: Vec3, b: Vec3) -> Vec<(Vec3, Vec3)> {
        let ga = self.world_to_grid(Vec2::new(a.x, a.z));
        let gb = self.world_to_grid(Vec2::new(b.x, b.z));
        // Always route: first along grid-X to align with b's grid-X, then along grid-Z
        let corner_grid = Vec2::new(gb.x, ga.y);
        let corner_world = self.grid_to_world(corner_grid);
        let corner = Vec3::new(corner_world.x, (a.y + b.y) * 0.5, corner_world.y);

        let seg1_len = (corner - a).xz().length();
        let seg2_len = (b - corner).xz().length();
        if seg1_len > 0.1 && seg2_len > 0.1 {
            vec![(a, corner), (corner, b)]
        } else {
            vec![(a, b)]
        }
    }
}

#[derive(Component)]
pub(crate) struct ProofGridPulseEntity;

/// A single light pulse traveling along the Proof grid from home base to an edge node.
pub(crate) struct GridPulse {
    pub path: Vec<(i32, i32)>,  // grid nodes from home to edge
    pub progress: f32,          // 0.0 = at start, path.len() = at end
    pub tail_length: f32,       // how many nodes the glowing tail covers
    pub dead: bool,
}

#[derive(Resource, Default)]
pub(crate) struct GridPulses {
    pub pulses: Vec<GridPulse>,
    pub spawn_timer: f32,
}

#[derive(Component)]
pub(crate) struct GridOverlayMarker;

#[derive(Component)]
pub(crate) struct HungerOverlayMarker;

#[derive(Component)]
pub(crate) struct HudText;

#[derive(Component)]
pub(crate) struct BuildMenuText;

/// An animated lumpy sphere on a Hunger building — mesh deformed each frame.
#[derive(Component)]
pub(crate) struct HungerBulge {
    pub base_radius: f32,
    pub blobs: Vec<HungerBlobDef>,
}

pub(crate) struct HungerBlobDef {
    pub dir: Vec3,
    pub orbit_freq: Vec3,
    pub orbit_phase: Vec3,
    pub orbit_amount: f32,
    pub strength: f32,
    pub size: f32,
    pub pulse_speed: f32,
    pub pulse_phase: f32,
}

#[derive(Component)]
pub(crate) struct SelectionInfoText;

#[derive(Component)]
pub(crate) struct HomeBase {
    pub(crate) unlocked_networks: u8,
    pub(crate) resources: f32,
    pub(crate) research_progress: f32,
}

#[derive(Component)]
pub(crate) struct NetworkNode {
    pub(crate) network_flags: u8,
    #[allow(dead_code)]
    pub(crate) level: u8,
}

/// Fixed connections set when a node is placed. Each entry is the entity it connects to.
#[derive(Component, Default)]
pub(crate) struct NetworkConnections {
    pub(crate) links: Vec<Entity>,
}

#[derive(Component)]
pub(crate) struct ResourcePatch {
    pub(crate) remaining: f32,
    pub(crate) initial: f32,
    #[allow(dead_code)]
    pub(crate) richness: f32,
}

/// Tags a galaxy visual entity with its resource patch center for scale tracking.
#[derive(Component)]
pub(crate) struct GalaxyVisual {
    pub(crate) patch_center: Vec3,
    pub(crate) base_scale: f32,
}

#[derive(Component)]
#[allow(dead_code)]
pub(crate) struct ResourceTile;

#[derive(Component)]
pub(crate) struct NetworkBeamRenderEntity {
    pub(crate) index: usize,
}

#[derive(Component)]
pub(crate) struct GatherRenderEntity {
    pub(crate) index: usize,
}

#[derive(Component)]
pub(crate) struct FactoryTimer {
    pub(crate) timer: u32,
    pub(crate) spawn_count: u32,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Resources
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Resource, Default)]
pub(crate) struct CameraController {
    pub(crate) pos: Vec3,
    pub(crate) target_pos: Vec3,
    pub(crate) yaw: f32,
    pub(crate) target_yaw: f32,
    pub(crate) zoom: f32,
    pub(crate) target_zoom: f32,
    pub(crate) pitch: f32,
    pub(crate) target_pitch: f32,
    pub(crate) dragging: bool,
    pub(crate) last_mouse: Vec2,
}

#[derive(Resource, Clone)]
pub(crate) struct HealthBarMeshes {
    pub(crate) bg_mesh: Handle<Mesh>,
    pub(crate) fill_mesh: Handle<Mesh>,
    pub(crate) bg_mat: Handle<StandardMaterial>,
    pub(crate) fill_mat: Handle<StandardMaterial>,
}

#[derive(Clone, Copy)]
pub(crate) struct WallSlot {
    pub(crate) pos: Vec3,
    pub(crate) owner: u8,
    pub(crate) filled: bool,
    pub(crate) age: f32,
    /// Index of the drone assigned to this slot (into SwarmBuffer.particles)
    pub(crate) assigned_drone: Option<usize>,
    /// Timeout: if assigned drone dies, slot expires after this many seconds (0 = no timeout)
    pub(crate) timeout: f32,
}

#[derive(Resource, Default)]
pub(crate) struct SwarmWalls {
    pub(crate) slots: Vec<WallSlot>,
    /// If true, dead drone's wall slot auto-reassigns to next nearest drone
    pub(crate) auto_reassign: bool,
}

#[derive(Resource, Default)]
pub(crate) struct SwarmControlState {
    pub(crate) active: bool,
    pub(crate) drawing: bool,
    pub(crate) draw_points: Vec<Vec3>,
}

#[derive(Component)]
pub(crate) struct WallPreviewLine;

#[derive(Component)]
pub(crate) struct WallGhostMarker;

#[derive(Resource)]
pub(crate) struct BeamAssets {
    pub(crate) mesh: Handle<Mesh>,
    pub(crate) player_mat: Handle<StandardMaterial>,
    pub(crate) enemy_mat: Handle<StandardMaterial>,
    pub(crate) whisper_mat: Handle<StandardMaterial>,
}

// Reusable spatial grid to avoid per-frame allocation
#[derive(Resource)]
pub(crate) struct SpatialGrid {
    pub(crate) cells: HashMap<(i32, i32), Vec<usize>>,
}

impl Default for SpatialGrid {
    fn default() -> Self {
        Self {
            cells: HashMap::with_capacity(4096),
        }
    }
}

#[derive(Resource, Default)]
pub(crate) struct NetworkState {
    /// (pos_a, pos_b, owner, flags_a, flags_b)
    pub(crate) beam_pairs: Vec<(Vec3, Vec3, u8, u8, u8)>,
    pub(crate) combo_map: HashMap<Entity, u8>,
    /// Union of all effective flags per team (aggregated from all connected nodes).
    /// Index by team: 0=Proof, 1=Hunger, 2=Whisper.
    pub(crate) team_combo_flags: [u8; 3],
}

/// Whisper's rage resource — generated by Gaze seeing enemies, spent by Rage nodes.
#[derive(Resource, Default)]
pub(crate) struct WhisperRage {
    pub amount: f32,
    pub generation_rate: f32, // rage/sec currently being generated
}

#[derive(Resource)]
pub(crate) struct FactoryAssets {
    pub(crate) spawner_mesh: Handle<Mesh>,
    pub(crate) sweeper_mesh: Handle<Mesh>,
    pub(crate) striker_mesh: Handle<Mesh>,
    pub(crate) linesweeper_mesh: Handle<Mesh>,
    pub(crate) player_mat: Handle<StandardMaterial>,
    pub(crate) enemy_mat: Handle<StandardMaterial>,
    pub(crate) whisper_mat: Handle<StandardMaterial>,
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum GamePhase {
    #[default]
    Menu,
    Lobby,
    Playing,
}

/// CLI launch mode — set from command-line args before app starts.
#[derive(Resource, Default, Clone)]
pub(crate) struct HeadlessConfig {
    pub enabled: bool,
    pub host: bool,          // true = host, false = join
    pub room_code: String,   // for join mode
    pub relay_addr: String,  // override relay server address
    pub balance_scenario: String, // non-empty = balance mode; scenario name to run
    pub max_ticks: u64,           // auto-exit after N ticks (0 = no limit)
    pub balance_seed: u64,        // explicit RNG seed for determinism
}

#[derive(Component)]
pub(crate) struct LobbyUiRoot;

/// Which screen is showing within the main menu.
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(GamePhase = GamePhase::Menu)]
pub(crate) enum MenuScreen {
    #[default]
    Main,
    Skirmish,
    Multiplayer,
    HostPicking,
    Campaign,
    Tutorial,
    Settings,
    Debug,
}

#[derive(Resource)]
pub(crate) struct OverlayVisible(pub bool);

#[derive(Resource, Default)]
pub(crate) struct FieldTuner {
    pub active: bool,
    pub target_hp: f32,
}

#[derive(Component)]
pub(crate) struct FieldTunerText;

#[derive(Resource)]
pub(crate) struct ActivePlayer {
    pub(crate) team: u8,
}

#[derive(Resource)]
pub(crate) struct AiEnabled(pub bool);

impl Default for AiEnabled {
    fn default() -> Self { Self(true) }
}

#[derive(Resource, Default)]
pub(crate) struct BuildMode {
    pub(crate) active: bool,
    pub(crate) selected_flag: u8, // which NET_* flag the node will have
    pub(crate) unlock_mode: bool, // true = showing unlock menu, 1-6 to pick
}

#[derive(Resource, Default)]
pub(crate) struct HungerFeedback {
    pub(crate) kills_this_tick: [u32; 3],
    pub(crate) fight_hotspots: Vec<Vec3>, // positions where friendly particles died recently
}

#[derive(Resource)]
pub(crate) struct SelectedScenario {
    pub index: usize,
}

#[derive(Resource, Default)]
pub(crate) struct GameResult {
    pub decided: bool,
    pub message: String,
}

/// Whisper continuous HP field — replaces particle-based fog.
/// Each cell holds an HP value. Field grows outward from buildings,
/// shrinks when damaged at specific locations.
#[derive(Resource, Default)]
pub(crate) struct WhisperField {
    /// Cell HP: (grid_x, grid_z) → HP float. Cell size = 4.0 units.
    pub cells: HashMap<(i32, i32), f32>,
    /// Total field HP (sum of all cells, drives overall growth rate).
    pub total_hp: f32,
    /// Grid origin in world XZ — the Whisper home base position.
    /// Cell (0,0) is centered on this point.
    pub origin: Vec2,
}

impl WhisperField {
    pub const CELL_SIZE: f32 = 4.0;

    /// World position → cell coordinates (centered on origin)
    pub fn world_to_cell(&self, wx: f32, wz: f32) -> (i32, i32) {
        let rx = wx - self.origin.x;
        let rz = wz - self.origin.y;
        (
            (rx / Self::CELL_SIZE).round() as i32,
            (rz / Self::CELL_SIZE).round() as i32,
        )
    }

    /// Cell coordinates → world center position
    pub fn cell_to_world(&self, cx: i32, cz: i32) -> (f32, f32) {
        (
            cx as f32 * Self::CELL_SIZE + self.origin.x,
            cz as f32 * Self::CELL_SIZE + self.origin.y,
        )
    }

    /// Grid corner → world position (corners sit between cells, offset by half-cell)
    pub fn corner_to_world(&self, cx: i32, cz: i32) -> (f32, f32) {
        (
            cx as f32 * Self::CELL_SIZE + self.origin.x - Self::CELL_SIZE * 0.5,
            cz as f32 * Self::CELL_SIZE + self.origin.y - Self::CELL_SIZE * 0.5,
        )
    }
}

#[derive(Component)]
pub(crate) struct GameResultText;

#[derive(Component)]
pub(crate) struct WhisperOverlayMarker;

#[derive(Component)]
pub(crate) struct SelectionRing;

#[derive(Resource)]
pub(crate) struct SelectionRingAssets {
    pub(crate) mesh: Handle<Mesh>,
    pub(crate) material: Handle<StandardMaterial>,
}

impl FromWorld for SelectionRingAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world.resource_mut::<Assets<Mesh>>()
            .add(Mesh::from(bevy::math::primitives::Torus::new(0.85, 1.0)));
        let material = world.resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::linear_rgba(0.0, 1.0, 0.3, 0.35),
                emissive: LinearRgba::new(0.0, 1.0, 0.3, 1.0) * 8.0,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            });
        Self { mesh, material }
    }
}

#[derive(Resource, Default)]
pub(crate) struct ResourceTracker {
    pub(crate) last_resources: [f32; 3], // per team
    pub(crate) income_rate: [f32; 3],    // resources per second (smoothed)
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Balance testing metrics
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Resource, Default, Clone, serde::Serialize)]
pub(crate) struct BalanceMetrics {
    pub scenario: String,
    pub seed: u64,
    pub checkpoints: Vec<BalanceCheckpoint>,
}

#[derive(Clone, serde::Serialize)]
pub(crate) struct BalanceCheckpoint {
    pub tick: u64,
    pub teams: [TeamSnapshot; 3],
}

#[derive(Clone, Default, serde::Serialize)]
pub(crate) struct TeamSnapshot {
    pub swarm_count: usize,
    pub field_hp: f32,
    pub field_cells: usize,
    pub home_hp: i32,
    pub building_count: usize,
}
