use bevy::prelude::*;

use super::{MenuAction, ScreenUi};
use super::styles::*;
use crate::types::MenuScreen;
use crate::scenarios::all_scenarios;

/// Spawn the multiplayer screen: Host / Join buttons.
pub(crate) fn setup_multiplayer(mut commands: Commands) {
    let root = commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::NONE),
        ScreenUi,
    )).id();

    let panel = commands.spawn((
        Node {
            width: Val::Px(500.0),
            min_height: Val::Px(250.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(32.0)),
            ..default()
        },
        BackgroundColor(BG_PANEL),
    )).id();
    commands.entity(root).add_children(&[panel]);

    spawn_back_button(&mut commands, panel);
    spawn_header(&mut commands, panel, "MULTIPLAYER", FONT_HEADING, ACCENT_NEUTRAL);
    spawn_separator(&mut commands, panel);

    spawn_button(
        &mut commands,
        panel,
        "HOST GAME",
        MenuAction::Navigate(MenuScreen::HostPicking),
        ACCENT_PROOF,
    );
    spawn_button(
        &mut commands,
        panel,
        "JOIN GAME",
        MenuAction::JoinGame,
        ACCENT_HUNGER,
    );
}

/// Spawn the host-picking screen: scenario list for hosting.
pub(crate) fn setup_host_picking(mut commands: Commands) {
    let root = commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::NONE),
        ScreenUi,
    )).id();

    let panel = commands.spawn((
        Node {
            width: Val::Px(500.0),
            min_height: Val::Px(300.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(32.0)),
            ..default()
        },
        BackgroundColor(BG_PANEL),
    )).id();
    commands.entity(root).add_children(&[panel]);

    spawn_back_button(&mut commands, panel);
    spawn_header(&mut commands, panel, "HOST — PICK SCENARIO", FONT_HEADING, ACCENT_PROOF);
    spawn_separator(&mut commands, panel);

    let scenarios = all_scenarios();
    for (i, scenario) in scenarios.iter().enumerate() {
        // Skip balance scenarios for hosting
        if scenario.name.starts_with("swarm_") {
            continue;
        }

        let accent = match scenario.player_faction {
            0 => ACCENT_PROOF,
            1 => ACCENT_HUNGER,
            _ => ACCENT_WHISPER,
        };

        spawn_button_with_desc(
            &mut commands,
            panel,
            scenario.name,
            scenario.description,
            MenuAction::HostWithScenario(i),
            accent,
        );
    }
}
