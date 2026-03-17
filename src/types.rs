use bevy::prelude::*;
use std::collections::HashMap;

use crate::constants::*;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Particle buffers (flat Vecs, not ECS)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Clone, Copy)]
pub(crate) struct SwarmParticle {
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    pub(crate) lifetime: f32,
    pub(crate) owner: u8,
    pub(crate) hp: i32,
    pub(crate) building_dmg: i32, // damage dealt to buildings on hit (default 1)
    pub(crate) is_wall: bool,
    pub(crate) grid_node: Option<(i32, i32)>, // Proof particles: assigned grid position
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
    pub(crate) owner: u8,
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
pub(crate) struct SwarmSpawner {
    pub(crate) target: Vec3, // where this spawner's swarm flows toward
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
pub(crate) struct GroundPlane;

#[derive(Component)]
pub(crate) struct GridOverlayMarker;

#[derive(Component)]
pub(crate) struct HungerOverlayMarker;

#[derive(Component)]
pub(crate) struct HudText;

#[derive(Component)]
pub(crate) struct SelectionInfoText;

#[derive(Component)]
pub(crate) struct HomeBase {
    pub(crate) unlocked_networks: u8,
    pub(crate) resources: f32,
    pub(crate) research_progress: f32,
}

#[derive(Component)]
pub(crate) struct Colossus {
    pub(crate) network_flags: u8,
    #[allow(dead_code)]
    pub(crate) level: u8,
}

#[derive(Component)]
pub(crate) struct ResourcePatch {
    pub(crate) remaining: f32,
    pub(crate) richness: f32,
}

#[derive(Component)]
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
}

#[derive(Resource)]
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
}

#[derive(Resource, Default)]
pub(crate) struct SwarmWalls {
    pub(crate) slots: Vec<WallSlot>,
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
    pub(crate) beam_pairs: Vec<(Vec3, Vec3)>,
    pub(crate) combo_map: HashMap<Entity, u8>,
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

#[derive(Component)]
pub(crate) struct MenuUiRoot;

#[derive(Component)]
pub(crate) struct LobbyUiRoot;

/// Tracks sub-mode within the menu screen (normal vs host-picking-scenario).
#[derive(Resource, Default, PartialEq, Eq)]
pub(crate) enum MenuMode {
    #[default]
    Normal,
    HostPicking,
}

#[derive(Resource)]
pub(crate) struct OverlayVisible(pub bool);

#[derive(Resource)]
pub(crate) struct ActivePlayer {
    pub(crate) team: u8,
}

#[derive(Resource, Default)]
pub(crate) struct BuildMode {
    pub(crate) active: bool,
    pub(crate) selected_flag: u8, // which NET_* flag the colossus will have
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

#[derive(Component)]
pub(crate) struct GameResultText;

#[derive(Component)]
pub(crate) struct WhisperOverlayMarker;

#[derive(Component)]
pub(crate) struct SelectionRing;

#[derive(Resource, Default)]
pub(crate) struct ResourceTracker {
    pub(crate) last_resources: [f32; 3], // per team
    pub(crate) income_rate: [f32; 3],    // resources per second (smoothed)
}
