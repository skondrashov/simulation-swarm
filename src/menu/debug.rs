use bevy::prelude::*;

use super::{MenuAction, ScreenUi};
use super::styles::*;
use crate::scenarios::all_scenarios;

/// Spawn the debug screen: all scenarios + tools section.
pub(crate) fn setup_debug(mut commands: Commands) {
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
            max_height: Val::Percent(90.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(32.0)),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(BG_PANEL),
    )).id();
    commands.entity(root).add_children(&[panel]);

    spawn_back_button(&mut commands, panel);
    spawn_header(&mut commands, panel, "DEBUG", FONT_HEADING, ACCENT_DEBUG);
    spawn_separator(&mut commands, panel);

    // Scenarios section
    spawn_section_label(&mut commands, panel, "SCENARIOS");

    let scenarios = all_scenarios();
    for (i, scenario) in scenarios.iter().enumerate() {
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

    // Tools section
    spawn_section_label(&mut commands, panel, "TOOLS");

    let tools_info = commands.spawn((
        Node {
            width: Val::Px(400.0),
            height: Val::Px(40.0),
            margin: UiRect::vertical(Val::Px(3.0)),
            padding: UiRect::horizontal(Val::Px(16.0)),
            align_items: AlignItems::Center,
            border: UiRect::left(Val::Px(3.0)),
            ..default()
        },
        BorderColor(ACCENT_DEBUG.with_alpha(0.5)),
        BackgroundColor(BG_BUTTON.with_alpha(0.5)),
    )).with_children(|parent| {
        parent.spawn((
            Text::new("Field Tuner — press F9 in-game"),
            TextFont { font_size: FONT_SMALL, ..default() },
            TextColor(TEXT_MUTED),
        ));
    }).id();
    commands.entity(panel).add_children(&[tools_info]);
}
