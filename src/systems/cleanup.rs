use bevy::prelude::*;

use crate::types::*;

/// Escape returns to menu when not in build/unlock mode.
/// Must run BEFORE build_system so it sees the mode state before Escape cancels it.
pub(crate) fn escape_to_menu_system(
    keys: Res<ButtonInput<KeyCode>>,
    build_mode: Res<BuildMode>,
    mut next_state: ResMut<NextState<GamePhase>>,
) {
    if !keys.just_pressed(KeyCode::Escape) { return; }
    if build_mode.active || build_mode.unlock_mode { return; }
    next_state.set(GamePhase::Menu);
}

pub(crate) fn cleanup_game_entities(
    mut commands: Commands,
    entities: Query<Entity, (Without<Camera3d>, Without<bevy::window::Window>)>,
) {
    for entity in entities.iter() {
        commands.entity(entity).despawn_recursive();
    }
}

pub(crate) fn cleanup_game_resources(
    mut swarm_buf: ResMut<SwarmBuffer>,
    mut flash_buf: ResMut<FlashBuffer>,
    mut debris_buf: ResMut<DebrisBuffer>,
    mut gather_buf: ResMut<GatherBuffer>,
    mut spatial: ResMut<SpatialGrid>,
    mut walls: ResMut<SwarmWalls>,
    mut net_state: ResMut<NetworkState>,
    mut field: ResMut<WhisperField>,
    mut rage: ResMut<WhisperRage>,
    mut result: ResMut<GameResult>,
    mut build_mode: ResMut<BuildMode>,
    mut feedback: ResMut<HungerFeedback>,
    mut pulses: ResMut<GridPulses>,
    mut input_buf: ResMut<crate::net::InputBuffer>,
    mut tuner: ResMut<FieldTuner>,
    mut tracker: ResMut<ResourceTracker>,
) {
    *swarm_buf = SwarmBuffer::default();
    *flash_buf = FlashBuffer::default();
    *debris_buf = DebrisBuffer::default();
    *gather_buf = GatherBuffer::default();
    *spatial = SpatialGrid::default();
    *walls = SwarmWalls::default();
    *net_state = NetworkState::default();
    *field = WhisperField::default();
    *rage = WhisperRage::default();
    *result = GameResult::default();
    *build_mode = BuildMode::default();
    *feedback = HungerFeedback::default();
    *pulses = GridPulses::default();
    *input_buf = crate::net::InputBuffer::default();
    *tuner = FieldTuner::default();
    *tracker = ResourceTracker::default();
}
