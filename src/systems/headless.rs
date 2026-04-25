use bevy::prelude::*;

use crate::constants::*;
use crate::types::*;

pub(crate) fn headless_auto_start(
    config: Res<HeadlessConfig>,
    state: Res<State<GamePhase>>,
    mut next_state: ResMut<NextState<GamePhase>>,
    mut role: ResMut<crate::net::NetRole>,
    mut conn: ResMut<crate::net::NetConnection>,
    mut lobby: ResMut<crate::net::LobbyState>,
) {
    if !config.enabled { return; }
    if !config.balance_scenario.is_empty() { return; }

    if *state.get() == GamePhase::Menu {
        if config.host {
            *role = crate::net::NetRole::Host;
            let code: String = (0..4).map(|i| {
                let c = ((config.relay_addr.len() + i * 7) % 26) as u8 + b'A';
                c as char
            }).collect();
            conn.room_code = code;
            info!("[HEADLESS] Hosting room: {}", conn.room_code);
        } else {
            *role = crate::net::NetRole::Client;
            conn.room_code = config.room_code.clone();
            info!("[HEADLESS] Joining room: {}", conn.room_code);
        }
        if !config.relay_addr.is_empty() {
            lobby.relay_override = config.relay_addr.clone();
        }
        next_state.set(GamePhase::Lobby);
    }
}

pub(crate) fn headless_auto_play(
    config: Res<HeadlessConfig>,
    active: Res<ActivePlayer>,
    bases: Query<(&Owner, &HomeBase)>,
    mut input_buf: ResMut<crate::net::InputBuffer>,
    mut game_rng: ResMut<crate::net::GameRng>,
) {
    if !config.enabled { return; }
    if !config.balance_scenario.is_empty() { return; }
    let tick = input_buf.current_tick;

    if !tick.is_multiple_of(300) { return; }

    let team = active.team;
    let Some((_, home)) = bases.iter().find(|(o, _)| o.0 == team) else { return };

    let unlocks = crate::constants::faction_unlock(team);
    for &(flag, _cost) in unlocks {
        if home.unlocked_networks & flag == 0 && home.resources >= _cost {
            input_buf.pending_commands.push(crate::net::GameCommand::UnlockNetwork { flag });
            return;
        }
    }

    if home.resources >= NODE_COST {
        let angle = game_rng.range(0.0_f32, std::f32::consts::TAU);
        let dist = game_rng.range(8.0_f32, 20.0);
        let flags = [NET_BUILD, NET_RESEARCH, NET_SWARM, NET_MINING, NET_DEFENSE, NET_FACTORY, NET_MILITARY];
        let flag = flags[game_rng.next_u64() as usize % flags.len()];

        let home_pos = match team {
            0 => Vec3::new(PROOF_BASE_POS.0, 0.0, PROOF_BASE_POS.2),
            1 => Vec3::new(HUNGER_BASE_POS.0, 0.0, HUNGER_BASE_POS.2),
            _ => Vec3::new(WHISPER_BASE_POS.0, 0.0, WHISPER_BASE_POS.2),
        };
        let pos = home_pos + Vec3::new(angle.cos() * dist, 0.0, angle.sin() * dist);

        input_buf.pending_commands.push(crate::net::GameCommand::PlaceNode {
            x: pos.x, z: pos.z, network_flag: flag,
        });
    }
}

pub(crate) fn headless_tick_logger(
    config: Res<HeadlessConfig>,
    buf: Res<SwarmBuffer>,
    field: Res<WhisperField>,
    rage: Res<WhisperRage>,
    net_state: Res<NetworkState>,
    buildings: Query<(&Owner, &Health), With<Building>>,
    input_buf: Res<crate::net::InputBuffer>,
) {
    if !config.enabled { return; }
    if !config.balance_scenario.is_empty() { return; }
    let tick = input_buf.current_tick;
    if !tick.is_multiple_of(60) { return; }

    let particle_counts: [usize; 3] = [
        buf.particles.iter().filter(|p| p.owner == 0).count(),
        buf.particles.iter().filter(|p| p.owner == 1).count(),
        buf.particles.iter().filter(|p| p.owner == 2).count(),
    ];
    let building_counts: [usize; 3] = [
        buildings.iter().filter(|(o, _)| o.0 == 0).count(),
        buildings.iter().filter(|(o, _)| o.0 == 1).count(),
        buildings.iter().filter(|(o, _)| o.0 == 2).count(),
    ];
    let flags = net_state.team_combo_flags;

    info!(
        "[HEADLESS] tick={} particles=[{},{},{}] buildings=[{},{},{}] field_hp={:.0} cells={} rage={:.1} flags=[{:#04x},{:#04x},{:#04x}]",
        tick,
        particle_counts[0], particle_counts[1], particle_counts[2],
        building_counts[0], building_counts[1], building_counts[2],
        field.total_hp, field.cells.len(),
        rage.amount, flags[0], flags[1], flags[2],
    );
}
