use bevy::prelude::*;
use rand::Rng;

use crate::net::{NetRole, NetConnection};
use crate::types::*;
use crate::scenarios::all_scenarios;

pub(crate) fn menu_setup(mut commands: Commands, mut menu_mode: ResMut<MenuMode>) {
    *menu_mode = MenuMode::Normal;

    let scenarios = all_scenarios();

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
        MenuUiRoot,
    )).id();

    // Title
    let title = commands.spawn((
        Text::new("CLASH"),
        TextFont { font_size: 64.0, ..default() },
        TextColor(Color::linear_rgb(0.0, 0.8, 1.0)),
        Node {
            margin: UiRect::bottom(Val::Px(10.0)),
            ..default()
        },
    )).id();
    commands.entity(root).add_children(&[title]);

    let subtitle = commands.spawn((
        Text::new("Select a scenario"),
        TextFont { font_size: 20.0, ..default() },
        TextColor(Color::linear_rgb(0.4, 0.4, 0.5)),
        Node {
            margin: UiRect::bottom(Val::Px(20.0)),
            ..default()
        },
    )).id();
    commands.entity(root).add_children(&[subtitle]);

    // Multiplayer options
    let mp_color = Color::linear_rgb(0.9, 0.9, 0.2);
    for (label, _) in [
        ("[H] Host Game", 0),
        ("[J] Join Game (browse rooms)", 1),
        ("[S] Single Player (pick scenario below)", 2),
    ] {
        let entry = commands.spawn((
            Text::new(label),
            TextFont { font_size: 18.0, ..default() },
            TextColor(mp_color),
            Node {
                margin: UiRect::vertical(Val::Px(3.0)),
                ..default()
            },
        )).id();
        commands.entity(root).add_children(&[entry]);
    }

    // Spacer
    let spacer = commands.spawn(Node {
        height: Val::Px(15.0),
        ..default()
    }).id();
    commands.entity(root).add_children(&[spacer]);

    // Scenario list
    for (i, scenario) in scenarios.iter().enumerate() {
        let key_label = if i < 9 {
            format!("[{}]", i + 1)
        } else if i == 9 {
            "[0]".to_string()
        } else {
            format!("[{}]", (b'A' + (i - 10) as u8) as char)
        };

        let faction_name = match scenario.player_faction {
            0 => "Proof",
            1 => "Hunger",
            _ => "Whisper",
        };

        let line = format!(
            "{} {} — {} (as {})",
            key_label, scenario.name, scenario.description, faction_name
        );

        let color = match scenario.player_faction {
            0 => Color::linear_rgb(0.0, 0.7, 1.0),
            1 => Color::linear_rgb(1.0, 0.4, 0.1),
            _ => Color::linear_rgb(0.7, 0.4, 1.0),
        };

        let entry = commands.spawn((
            Text::new(line),
            TextFont { font_size: 16.0, ..default() },
            TextColor(color),
            Node {
                margin: UiRect::vertical(Val::Px(3.0)),
                ..default()
            },
        )).id();
        commands.entity(root).add_children(&[entry]);
    }
}

pub(crate) fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut selected: ResMut<SelectedScenario>,
    mut next_state: ResMut<NextState<GamePhase>>,
    mut role: ResMut<NetRole>,
    mut menu_mode: ResMut<MenuMode>,
    mut conn: ResMut<NetConnection>,
) {
    let key_map = [
        (KeyCode::Digit1, 0),
        (KeyCode::Digit2, 1),
        (KeyCode::Digit3, 2),
        (KeyCode::Digit4, 3),
        (KeyCode::Digit5, 4),
        (KeyCode::Digit6, 5),
        (KeyCode::Digit7, 6),
        (KeyCode::Digit8, 7),
        (KeyCode::Digit9, 8),
        (KeyCode::Digit0, 9),
        (KeyCode::KeyA, 10),
        (KeyCode::KeyB, 11),
        (KeyCode::KeyC, 12),
        (KeyCode::KeyD, 13),
        (KeyCode::KeyE, 14),
        (KeyCode::KeyF, 15),
    ];

    // H — enter host-picking sub-mode
    if keys.just_pressed(KeyCode::KeyH) && *menu_mode == MenuMode::Normal {
        *menu_mode = MenuMode::HostPicking;
        info!("Host mode: pick a scenario with 1-9/A-F...");
        return;
    }

    // J — client, go straight to lobby
    if keys.just_pressed(KeyCode::KeyJ) && *menu_mode == MenuMode::Normal {
        *role = NetRole::Client;
        next_state.set(GamePhase::Lobby);
        return;
    }

    // Scenario keys
    let scenarios = all_scenarios();
    for (key, idx) in key_map {
        if keys.just_pressed(key) && idx < scenarios.len() {
            selected.index = idx;
            match *menu_mode {
                MenuMode::HostPicking => {
                    // Host picked a scenario — generate room code and go to lobby
                    let code: String = (0..4)
                        .map(|_| (b'A' + rand::thread_rng().gen_range(0..26u8)) as char)
                        .collect();
                    info!("Room code: {}", code);
                    conn.room_code = code;
                    *role = NetRole::Host;
                    next_state.set(GamePhase::Lobby);
                }
                MenuMode::Normal => {
                    // Single player (S not required, just pick a scenario directly)
                    *role = NetRole::Offline;
                    next_state.set(GamePhase::Playing);
                }
            }
            return;
        }
    }
}

pub(crate) fn menu_cleanup(
    mut commands: Commands,
    menu_q: Query<Entity, With<MenuUiRoot>>,
) {
    for e in menu_q.iter() {
        commands.entity(e).despawn_recursive();
    }
}
