use bevy::prelude::*;

use super::{MenuAction, ScreenUi};
use super::styles::*;
use crate::scenarios::all_scenarios;

/// Spawn the skirmish screen: scenario picker for single-player.
pub(crate) fn setup_skirmish(mut commands: Commands) {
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
    spawn_header(&mut commands, panel, "SKIRMISH", FONT_HEADING, ACCENT_PROOF);
    spawn_separator(&mut commands, panel);

    let scenarios = all_scenarios();
    // Show only the sandbox and any non-balance scenarios (first scenario is Sandbox)
    for (i, scenario) in scenarios.iter().enumerate() {
        // Skip balance battleground scenarios (they go in Debug)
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
            MenuAction::StartSkirmish(i),
            accent,
        );
    }
}
