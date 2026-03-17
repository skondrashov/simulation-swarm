/// Clash Relay Server — STUN + relay fallback
///
/// Flow:
/// 1. Host creates a room: sends Register { room_code, is_host: true }
/// 2. Joiner joins the room: sends Register { room_code, is_host: false }
/// 3. Server sends PeerInfo to both with the other's public IP:port (STUN)
/// 4. Both try direct P2P connection for 3 seconds
/// 5. If either sends RelayPlease, server starts relaying all traffic
/// 6. All subsequent packets from either client get forwarded to the other

use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize, Debug)]
enum RelayMessage {
    /// Client registers with a room code
    Register { room_code: String, is_host: bool, scenario_name: String, version: String },
    /// Server tells client about their peer's public address
    PeerInfo { peer_addr: String, you_are_host: bool },
    /// Client asks server to relay (hole punch failed)
    RelayPlease,
    /// Server confirms relay mode is active
    RelayActive,
    /// Game data being relayed (opaque bytes inside)
    Relay { data: Vec<u8> },
    /// Client requests list of available rooms
    ListRooms,
    /// Server responds with available rooms
    RoomList { rooms: Vec<(String, String, String)> }, // (room_code, scenario_name, version)
}

struct Room {
    host: Option<SocketAddr>,
    client: Option<SocketAddr>,
    relay_mode: bool,
    created: Instant,
    scenario_name: String,
    version: String,
}

fn main() {
    let port = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(7788);

    let socket = UdpSocket::bind(format!("0.0.0.0:{}", port))
        .expect(&format!("Failed to bind port {}", port));
    socket.set_nonblocking(false).unwrap();
    // Short timeout so we can do cleanup
    socket.set_read_timeout(Some(Duration::from_secs(1))).unwrap();

    println!("Clash relay server listening on port {}", port);

    let mut rooms: HashMap<String, Room> = HashMap::new();
    // Reverse lookup: addr -> room_code for relay forwarding
    let mut addr_to_room: HashMap<SocketAddr, String> = HashMap::new();

    let mut buf = [0u8; 8192];

    loop {
        // Clean up stale rooms (older than 10 minutes)
        rooms.retain(|code, room| {
            let keep = room.created.elapsed() < Duration::from_secs(600);
            if !keep {
                println!("Room {} expired", code);
                if let Some(addr) = room.host { addr_to_room.remove(&addr); }
                if let Some(addr) = room.client { addr_to_room.remove(&addr); }
            }
            keep
        });

        let (len, from) = match socket.recv_from(&mut buf) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                   || e.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(e) => {
                eprintln!("recv error: {}", e);
                continue;
            }
        };

        // Check if this is a relay-mode forwarding (raw game data, not a RelayMessage)
        if let Some(room_code) = addr_to_room.get(&from) {
            if let Some(room) = rooms.get(room_code) {
                if room.relay_mode {
                    // Forward to the other client
                    let peer = if Some(from) == room.host {
                        room.client
                    } else {
                        room.host
                    };
                    if let Some(peer_addr) = peer {
                        // Try to deserialize as RelayMessage first
                        if let Ok(msg) = bincode::deserialize::<RelayMessage>(&buf[..len]) {
                            match msg {
                                RelayMessage::Relay { data } => {
                                    socket.send_to(&data, peer_addr).ok();
                                    continue;
                                }
                                _ => {} // Fall through to handle as control message
                            }
                        } else {
                            // Raw bytes — forward directly
                            socket.send_to(&buf[..len], peer_addr).ok();
                            continue;
                        }
                    }
                }
            }
        }

        // Parse as control message
        let msg = match bincode::deserialize::<RelayMessage>(&buf[..len]) {
            Ok(m) => m,
            Err(_) => {
                // Unknown data from unregistered addr — ignore
                continue;
            }
        };

        match msg {
            RelayMessage::Register { room_code, is_host, scenario_name, version } => {
                println!("{} {} room '{}' (scenario: {}, v{})", from, if is_host { "hosting" } else { "joining" }, room_code, scenario_name, version);

                let room = rooms.entry(room_code.clone()).or_insert(Room {
                    host: None,
                    client: None,
                    relay_mode: false,
                    created: Instant::now(),
                    scenario_name: String::new(),
                    version: String::new(),
                });

                if is_host {
                    room.host = Some(from);
                    room.scenario_name = scenario_name;
                    room.version = version;
                } else {
                    room.client = Some(from);
                }
                addr_to_room.insert(from, room_code.clone());

                // If both players are in the room, send PeerInfo to both
                if let (Some(host_addr), Some(client_addr)) = (room.host, room.client) {
                    println!("Room '{}' full: {} <-> {}", room_code, host_addr, client_addr);

                    // Tell host about client
                    let msg = RelayMessage::PeerInfo {
                        peer_addr: client_addr.to_string(),
                        you_are_host: true,
                    };
                    let data = bincode::serialize(&msg).unwrap();
                    socket.send_to(&data, host_addr).ok();

                    // Tell client about host
                    let msg = RelayMessage::PeerInfo {
                        peer_addr: host_addr.to_string(),
                        you_are_host: false,
                    };
                    let data = bincode::serialize(&msg).unwrap();
                    socket.send_to(&data, client_addr).ok();
                }
            }

            RelayMessage::ListRooms => {
                println!("{} requested room list", from);
                let available: Vec<(String, String, String)> = rooms.iter()
                    .filter(|(_, room)| room.host.is_some() && room.client.is_none())
                    .map(|(code, room)| (code.clone(), room.scenario_name.clone(), room.version.clone()))
                    .collect();
                println!("Sending {} available rooms to {}", available.len(), from);
                let msg = RelayMessage::RoomList { rooms: available };
                let data = bincode::serialize(&msg).unwrap();
                socket.send_to(&data, from).ok();
            }

            RelayMessage::RelayPlease => {
                if let Some(room_code) = addr_to_room.get(&from) {
                    if let Some(room) = rooms.get_mut(room_code) {
                        if !room.relay_mode {
                            println!("Room '{}' switching to relay mode", room_code);
                            room.relay_mode = true;

                            // Notify both clients
                            let msg = bincode::serialize(&RelayMessage::RelayActive).unwrap();
                            if let Some(addr) = room.host { socket.send_to(&msg, addr).ok(); }
                            if let Some(addr) = room.client { socket.send_to(&msg, addr).ok(); }
                        }
                    }
                }
            }

            _ => {} // PeerInfo, RelayActive, Relay are server->client only
        }
    }
}
