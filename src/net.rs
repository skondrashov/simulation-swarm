use bevy::prelude::*;
use serde::{Serialize, Deserialize};
use std::net::UdpSocket;
use std::collections::VecDeque;

use crate::constants::*;
use crate::types::*;
use crate::systems::spawn_colossus;
use crate::scenarios::all_scenarios;

/// Marker component for the lobby status text node (so lobby_update can dynamically update it).
#[derive(Component)]
pub(crate) struct LobbyStatusText;

/// Tracks room-browsing state for the client lobby.
#[derive(Resource, Default)]
pub(crate) struct LobbyState {
    pub available_rooms: Vec<(String, String, String)>, // (room_code, scenario_name, version)
    pub selected_room: Option<usize>,
    pub waiting_for_peer: bool,
    pub relay_active: bool,
    pub hello_retry_timer: u32, // frames since last Hello send
}

pub(crate) const RELAY_SERVER: &str = "136.119.53.19:7788";
pub(crate) const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Relay protocol messages (for room-code matchmaking via relay server)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) enum RelayMessage {
    Register { room_code: String, is_host: bool, scenario_name: String, version: String },
    PeerInfo { peer_addr: String, you_are_host: bool },
    RelayPlease,
    RelayActive,
    Relay { data: Vec<u8> },
    ListRooms,
    RoomList { rooms: Vec<(String, String, String)> }, // (room_code, scenario_name, version)
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Network role
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Resource, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum NetRole {
    #[default]
    Offline,
    Host,
    Client,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Deterministic RNG (xorshift64)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Resource)]
pub(crate) struct GameRng {
    pub seed: u64,
    pub state: u64,
}

impl GameRng {
    pub fn new(seed: u64) -> Self {
        Self { seed, state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        self.state
    }

    pub fn next_f32(&mut self) -> f32 {
        // Use upper 23 bits for mantissa to get [0, 1) range
        let val = self.next_u64();
        (val >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + self.next_f32() * (max - min)
    }

    pub fn range_usize(&mut self, min: usize, max_exclusive: usize) -> usize {
        if max_exclusive <= min { return min; }
        let span = (max_exclusive - min) as u64;
        min + (self.next_u64() % span) as usize
    }
}

impl Default for GameRng {
    fn default() -> Self {
        Self::new(42)
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Lockstep commands (sent over the network)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) enum GameCommand {
    // Unit movement
    MoveUnits { target_x: f32, target_z: f32 },
    // Building
    UnlockNetwork,
    PlaceColossus { x: f32, z: f32, network_flag: u8 },
    // Wall
    PlaceWall { slots: Vec<(f32, f32)> },
}

// A tick's worth of commands from one player
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub(crate) struct TickInput {
    pub tick: u64,
    pub commands: Vec<GameCommand>,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Network messages
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Serialize, Deserialize, Debug, Clone)]
pub(crate) enum NetMessage {
    // Handshake
    Hello { seed: u64, scenario_index: usize },
    Welcome { your_team: u8 },
    StartGame,
    // Lockstep
    Input(TickInput),
    // Sync check
    Checksum { tick: u64, hash: u64 },
    // TODO: state snapshot for desync correction
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Connection state
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Resource)]
pub(crate) struct NetConnection {
    pub socket: Option<UdpSocket>,
    pub peer_addr: Option<String>,
    pub connected: bool,
    pub local_team: u8,
    pub remote_team: u8,
    pub room_code: String,
}

impl Default for NetConnection {
    fn default() -> Self {
        Self {
            socket: None,
            peer_addr: None,
            connected: false,
            local_team: 0,
            remote_team: 1,
            room_code: String::new(),
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Input buffer (lockstep)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[derive(Resource, Default)]
pub(crate) struct InputBuffer {
    pub local_inputs: VecDeque<TickInput>,
    pub remote_inputs: VecDeque<TickInput>,
    pub current_tick: u64,
    pub pending_commands: Vec<GameCommand>,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Checksum for sync verification
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn compute_checksum(/* params */) -> u64 {
    // TODO: hash key game state (entity positions, health, resources)
    0
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Lobby setup (runs once on entering Lobby state)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn lobby_setup(
    role: Res<NetRole>,
    mut conn: ResMut<NetConnection>,
    selected: Res<SelectedScenario>,
    mut lobby_state: ResMut<LobbyState>,
) {
    // Reset lobby state
    *lobby_state = LobbyState::default();

    match *role {
        NetRole::Host => {
            let socket = UdpSocket::bind("0.0.0.0:0").expect("Failed to bind UDP socket");
            socket.set_nonblocking(true).unwrap();

            // Determine scenario name for the room listing
            let scenarios = all_scenarios();
            let scenario_name = scenarios.get(selected.index)
                .map(|s| s.name.to_string())
                .unwrap_or_else(|| "Unknown".to_string());

            // Register with relay server
            let reg = RelayMessage::Register {
                room_code: conn.room_code.clone(),
                is_host: true,
                scenario_name,
                version: GAME_VERSION.to_string(),
            };
            let data = bincode::serialize(&reg).unwrap();
            socket.send_to(&data, RELAY_SERVER).ok();

            info!("Registered room '{}' with relay server, waiting for opponent...", conn.room_code);
            conn.socket = Some(socket);
            conn.local_team = 0;
            conn.remote_team = 1;
            lobby_state.waiting_for_peer = true;
        }
        NetRole::Client => {
            let socket = UdpSocket::bind("0.0.0.0:0").expect("Failed to bind UDP socket");
            socket.set_nonblocking(true).unwrap();

            // Request room list from relay server
            let msg = RelayMessage::ListRooms;
            let data = bincode::serialize(&msg).unwrap();
            socket.send_to(&data, RELAY_SERVER).ok();

            info!("Requesting room list from relay server...");
            conn.socket = Some(socket);
            conn.local_team = 1;
            conn.remote_team = 0;
        }
        _ => {}
    }
}

pub(crate) fn lobby_ui_setup(mut commands: Commands, role: Res<NetRole>, conn: Res<NetConnection>) {
    let label = match *role {
        NetRole::Host => format!(
            "Room: {} — v{} — Waiting for opponent...",
            if conn.room_code.is_empty() { "????" } else { &conn.room_code },
            GAME_VERSION,
        ),
        NetRole::Client => "Fetching rooms...".to_string(),
        _ => "Lobby".to_string(),
    };

    let root = commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::linear_rgba(0.01, 0.01, 0.03, 0.95)),
        LobbyUiRoot,
    )).id();

    let title = commands.spawn((
        Text::new("CLASH"),
        TextFont { font_size: 64.0, ..default() },
        TextColor(Color::linear_rgb(0.0, 0.8, 1.0)),
        Node {
            margin: UiRect::bottom(Val::Px(20.0)),
            ..default()
        },
    )).id();
    commands.entity(root).add_children(&[title]);

    let status = commands.spawn((
        Text::new(label),
        TextFont { font_size: 24.0, ..default() },
        TextColor(Color::linear_rgb(0.9, 0.9, 0.2)),
        LobbyStatusText,
    )).id();
    commands.entity(root).add_children(&[status]);
}

pub(crate) fn lobby_ui_cleanup(
    mut commands: Commands,
    lobby_q: Query<Entity, With<LobbyUiRoot>>,
) {
    for e in lobby_q.iter() {
        commands.entity(e).despawn_recursive();
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Lobby update (runs every frame while in Lobby state)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn lobby_update(
    role: Res<NetRole>,
    mut conn: ResMut<NetConnection>,
    mut next_state: ResMut<NextState<GamePhase>>,
    mut selected: ResMut<SelectedScenario>,
    mut game_rng: ResMut<GameRng>,
    mut active_player: ResMut<ActivePlayer>,
    mut lobby_state: ResMut<LobbyState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut status_q: Query<&mut Text, With<LobbyStatusText>>,
) {
    // Drain all pending packets from the socket
    let mut relay_msgs: Vec<RelayMessage> = Vec::new();
    let mut net_msgs: Vec<(NetMessage, std::net::SocketAddr)> = Vec::new();

    if let Some(socket) = &conn.socket {
        let mut buf = [0u8; 8192];
        loop {
            match socket.recv_from(&mut buf) {
                Ok((len, addr)) => {
                    // Try relay message first, then net message
                    if let Ok(rmsg) = bincode::deserialize::<RelayMessage>(&buf[..len]) {
                        relay_msgs.push(rmsg);
                    } else if let Ok(nmsg) = bincode::deserialize::<NetMessage>(&buf[..len]) {
                        net_msgs.push((nmsg, addr));
                    }
                }
                Err(_) => break, // Non-blocking, no more data
            }
        }
    }

    // ── HOST flow ────────────────────────────────────────────────────────
    if *role == NetRole::Host {
        // Process relay messages (looking for PeerInfo / RelayActive)
        for rmsg in &relay_msgs {
            match rmsg {
                RelayMessage::PeerInfo { peer_addr, .. } => {
                    info!("Host got PeerInfo: peer at {}. Requesting relay mode.", peer_addr);
                    // Use relay for all traffic (avoids NAT issues)
                    conn.peer_addr = Some(RELAY_SERVER.to_string());
                    lobby_state.waiting_for_peer = true;
                    if let Some(socket) = &conn.socket {
                        let relay_req = RelayMessage::RelayPlease;
                        let data = bincode::serialize(&relay_req).unwrap();
                        socket.send_to(&data, RELAY_SERVER).ok();
                    }
                }
                RelayMessage::RelayActive => {
                    info!("Host: relay mode active");
                    lobby_state.relay_active = true;
                }
                _ => {}
            }
        }

        // Process game messages from peer (Hello handshake)
        for (msg, addr) in &net_msgs {
            match msg {
                NetMessage::Hello { seed, scenario_index } => {
                    conn.peer_addr = Some(addr.to_string());
                    conn.connected = true;
                    *game_rng = GameRng::new(*seed);
                    selected.index = *scenario_index;

                    if let Some(socket) = &conn.socket {
                        let welcome = NetMessage::Welcome { your_team: 1 };
                        let data = bincode::serialize(&welcome).unwrap();
                        socket.send_to(&data, addr.to_string().as_str()).ok();

                        let start = NetMessage::StartGame;
                        let data = bincode::serialize(&start).unwrap();
                        socket.send_to(&data, addr.to_string().as_str()).ok();
                    }

                    active_player.team = conn.local_team;
                    info!("Client connected from {}!", addr);
                    next_state.set(GamePhase::Playing);
                    return;
                }
                _ => {}
            }
        }
    }

    // ── CLIENT flow ──────────────────────────────────────────────────────
    if *role == NetRole::Client {
        // Process relay messages
        for rmsg in relay_msgs {
            match rmsg {
                RelayMessage::RoomList { rooms } => {
                    info!("Received room list: {} rooms available", rooms.len());
                    lobby_state.available_rooms = rooms;
                    // Update UI text
                    if let Ok(mut text) = status_q.get_single_mut() {
                        if lobby_state.available_rooms.is_empty() {
                            *text = Text::new("No rooms available. Press R to refresh.");
                        } else {
                            let mut lines = String::from("Available rooms:\n");
                            for (i, (code, scenario, ver)) in lobby_state.available_rooms.iter().enumerate() {
                                if i < 9 {
                                    lines.push_str(&format!("  [{}] {} — {} (v{})\n", i + 1, code, scenario, ver));
                                }
                            }
                            lines.push_str("\nPress 1-9 to join. R to refresh.");
                            *text = Text::new(lines);
                        }
                    }
                }
                RelayMessage::PeerInfo { peer_addr, .. } => {
                    info!("Client got PeerInfo: peer (host) at {}. Requesting relay mode.", peer_addr);
                    // Use relay for all traffic (avoids NAT issues)
                    conn.peer_addr = Some(RELAY_SERVER.to_string());
                    lobby_state.waiting_for_peer = true;

                    if let Some(socket) = &conn.socket {
                        // Request relay mode
                        let relay_req = RelayMessage::RelayPlease;
                        let data = bincode::serialize(&relay_req).unwrap();
                        socket.send_to(&data, RELAY_SERVER).ok();

                        // Send Hello through relay (will be forwarded to host)
                        let hello = NetMessage::Hello { seed: 42, scenario_index: selected.index };
                        let data = bincode::serialize(&hello).unwrap();
                        socket.send_to(&data, RELAY_SERVER).ok();
                        info!("Sent Hello via relay to host");
                    }
                    lobby_state.hello_retry_timer = 0;

                    if let Ok(mut text) = status_q.get_single_mut() {
                        *text = Text::new("Connecting to host via relay...");
                    }
                }
                RelayMessage::RelayActive => {
                    info!("Client: relay mode active");
                    lobby_state.relay_active = true;
                }
                _ => {}
            }
        }

        // Handle room selection via number keys (1-9)
        if lobby_state.selected_room.is_none() && !lobby_state.waiting_for_peer {
            let key_map = [
                (KeyCode::Digit1, 0usize),
                (KeyCode::Digit2, 1),
                (KeyCode::Digit3, 2),
                (KeyCode::Digit4, 3),
                (KeyCode::Digit5, 4),
                (KeyCode::Digit6, 5),
                (KeyCode::Digit7, 6),
                (KeyCode::Digit8, 7),
                (KeyCode::Digit9, 8),
            ];

            for (key, idx) in key_map {
                if keys.just_pressed(key) && idx < lobby_state.available_rooms.len() {
                    let room_code = lobby_state.available_rooms[idx].0.clone();
                    info!("Joining room '{}'", room_code);
                    lobby_state.selected_room = Some(idx);
                    conn.room_code = room_code.clone();

                    // Register with relay server to join this room
                    if let Some(socket) = &conn.socket {
                        let reg = RelayMessage::Register {
                            room_code: room_code.clone(),
                            is_host: false,
                            scenario_name: String::new(),
                            version: GAME_VERSION.to_string(),
                        };
                        let data = bincode::serialize(&reg).unwrap();
                        socket.send_to(&data, RELAY_SERVER).ok();
                    }

                    // Update UI
                    if let Ok(mut text) = status_q.get_single_mut() {
                        *text = Text::new(format!("Joining room {}... waiting for host info...", room_code));
                    }
                    break;
                }
            }

            // R to refresh room list
            if keys.just_pressed(KeyCode::KeyR) {
                if let Some(socket) = &conn.socket {
                    let msg = RelayMessage::ListRooms;
                    let data = bincode::serialize(&msg).unwrap();
                    socket.send_to(&data, RELAY_SERVER).ok();
                    info!("Refreshing room list...");
                    if let Ok(mut text) = status_q.get_single_mut() {
                        *text = Text::new("Fetching rooms...");
                    }
                }
            }
        }

        // If waiting for peer, retry Hello and listen for Welcome/StartGame
        if lobby_state.waiting_for_peer {
            // Retry Hello every 60 frames (~1 second at 60fps) in case it was lost
            lobby_state.hello_retry_timer += 1;
            if lobby_state.hello_retry_timer % 60 == 0 && !conn.connected {
                if let Some(socket) = &conn.socket {
                    let hello = NetMessage::Hello { seed: 42, scenario_index: selected.index };
                    let data = bincode::serialize(&hello).unwrap();
                    socket.send_to(&data, RELAY_SERVER).ok();
                    info!("Retrying Hello via relay (attempt {})", lobby_state.hello_retry_timer / 60);
                }
            }

            for (msg, _addr) in &net_msgs {
                match msg {
                    NetMessage::Welcome { your_team } => {
                        conn.local_team = *your_team;
                        conn.connected = true;
                        active_player.team = *your_team;
                        info!("Connected! Playing as team {}", your_team);
                    }
                    NetMessage::StartGame => {
                        next_state.set(GamePhase::Playing);
                        return;
                    }
                    _ => {}
                }
            }
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Input exchange (runs each FixedUpdate tick during Playing, for networked games)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn net_exchange_inputs(
    role: Res<NetRole>,
    conn: Res<NetConnection>,
    mut input_buf: ResMut<InputBuffer>,
) {
    if *role == NetRole::Offline { return; }
    let Some(socket) = &conn.socket else { return };
    let Some(peer) = &conn.peer_addr else { return };

    // Send our pending commands for this tick
    let tick_input = TickInput {
        tick: input_buf.current_tick,
        commands: input_buf.pending_commands.drain(..).collect(),
    };
    let msg = NetMessage::Input(tick_input.clone());
    if let Ok(data) = bincode::serialize(&msg) {
        socket.send_to(&data, peer.as_str()).ok();
    }
    input_buf.local_inputs.push_back(tick_input);

    // Receive remote inputs
    let mut buf = [0u8; 4096];
    while let Ok((len, _)) = socket.recv_from(&mut buf) {
        if let Ok(NetMessage::Input(remote_input)) = bincode::deserialize(&buf[..len]) {
            input_buf.remote_inputs.push_back(remote_input);
        }
    }

    input_buf.current_tick += 1;
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Apply remote inputs (lockstep — converts GameCommands into world mutations)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) fn apply_remote_inputs_system(
    mut input_buf: ResMut<InputBuffer>,
    role: Res<NetRole>,
    conn: Res<NetConnection>,
    mut commands: Commands,
    mut units: Query<(Entity, &mut MobileUnit, &Transform, &Owner), Without<Camera3d>>,
    mut bases: Query<(Entity, &Transform, &Owner, &mut HomeBase)>,
    _buildings: Query<(&Transform, &Owner), With<Building>>,
    _buf: Res<SwarmBuffer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    hbar: Res<HealthBarMeshes>,
    mut walls: ResMut<SwarmWalls>,
) {
    if *role == NetRole::Offline { return; }

    let remote_team = conn.remote_team;

    // Drain all queued remote inputs
    while let Some(tick_input) = input_buf.remote_inputs.pop_front() {
        for cmd in tick_input.commands {
            match cmd {
                GameCommand::MoveUnits { target_x, target_z } => {
                    let target = Vec3::new(target_x, 0.0, target_z);
                    for (_, mut unit, _, owner) in units.iter_mut() {
                        if owner.0 != remote_team { continue; }
                        unit.move_target = Some(target);
                    }
                }
                GameCommand::UnlockNetwork => {
                    // Snapshot data before mutable iteration (same pattern as build_system)
                    let enemy_pos = bases.iter()
                        .find(|(_, _, o, _)| o.0 != remote_team)
                        .map(|(_, t, _, _)| t.translation)
                        .unwrap_or(Vec3::ZERO);
                    let home_entity = bases.iter()
                        .find(|(_, _, o, _)| o.0 == remote_team)
                        .map(|(e, _, _, _)| e);

                    for (_, _, owner, mut home) in bases.iter_mut() {
                        if owner.0 != remote_team { continue; }
                        for &(flag, cost) in &UNLOCK_ORDER {
                            if home.unlocked_networks & flag != 0 { continue; }
                            if home.resources >= cost {
                                home.resources -= cost;
                                home.unlocked_networks |= flag;
                                if flag == NET_SWARM {
                                    if let Some(he) = home_entity {
                                        commands.entity(he).insert(SwarmSpawner {
                                            target: enemy_pos,
                                            rate: 3,
                                        });
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
                GameCommand::PlaceColossus { x, z, network_flag } => {
                    let pos = Vec3::new(x, 0.0, z);

                    // Snapshot: check resources and find enemy pos before mutating
                    let has_resources = bases.iter()
                        .find(|(_, _, o, _)| o.0 == remote_team)
                        .map(|(_, _, _, h)| h.resources >= COLOSSUS_COST)
                        .unwrap_or(false);
                    if !has_resources { continue; }

                    let enemy_pos = bases.iter()
                        .find(|(_, _, o, _)| o.0 != remote_team)
                        .map(|(_, t, _, _)| t.translation)
                        .unwrap_or(Vec3::ZERO);

                    // Deduct resources
                    for (_, _, owner, mut home) in bases.iter_mut() {
                        if owner.0 == remote_team {
                            home.resources -= COLOSSUS_COST;
                            break;
                        }
                    }

                    spawn_colossus(
                        &mut commands, &mut meshes, &mut materials, &hbar,
                        pos, remote_team, network_flag, enemy_pos,
                    );
                }
                GameCommand::PlaceWall { slots } => {
                    for (wx, wz) in slots {
                        walls.slots.push(WallSlot {
                            pos: Vec3::new(wx, 0.3, wz),
                            owner: remote_team,
                            filled: false,
                            age: 0.0,
                        });
                    }
                }
            }
        }
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Tests
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_rng_deterministic() {
        let mut rng1 = GameRng::new(12345);
        let mut rng2 = GameRng::new(12345);
        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
        }
    }

    #[test]
    fn game_rng_range_bounded() {
        let mut rng = GameRng::new(99);
        for _ in 0..1000 {
            let v = rng.range(-5.0, 5.0);
            assert!(v >= -5.0 && v < 5.0, "range value {} out of bounds", v);
        }
    }

    #[test]
    fn game_rng_range_usize_bounded() {
        let mut rng = GameRng::new(77);
        for _ in 0..1000 {
            let v = rng.range_usize(0, 10);
            assert!(v < 10, "range_usize value {} out of bounds", v);
        }
    }

    #[test]
    fn net_message_roundtrip() {
        let msg = NetMessage::Hello { seed: 42, scenario_index: 3 };
        let bytes = bincode::serialize(&msg).unwrap();
        let decoded: NetMessage = bincode::deserialize(&bytes).unwrap();
        match decoded {
            NetMessage::Hello { seed, scenario_index } => {
                assert_eq!(seed, 42);
                assert_eq!(scenario_index, 3);
            }
            _ => panic!("Wrong variant after roundtrip"),
        }
    }

    #[test]
    fn tick_input_roundtrip() {
        let input = TickInput {
            tick: 100,
            commands: vec![
                GameCommand::MoveUnits { target_x: 1.0, target_z: 2.0 },
                GameCommand::PlaceColossus { x: 3.0, z: 4.0, network_flag: 0b101 },
            ],
        };
        let bytes = bincode::serialize(&input).unwrap();
        let decoded: TickInput = bincode::deserialize(&bytes).unwrap();
        assert_eq!(decoded.tick, 100);
        assert_eq!(decoded.commands.len(), 2);
    }
}
