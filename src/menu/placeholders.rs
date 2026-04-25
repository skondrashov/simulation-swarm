use bevy::prelude::*;

use super::ScreenUi;
use super::styles::*;

/// Generic "Coming Soon" screen factory.
fn setup_coming_soon(commands: &mut Commands, title: &str) {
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
            min_height: Val::Px(200.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(32.0)),
            ..default()
        },
        BackgroundColor(BG_PANEL),
    )).id();
    commands.entity(root).add_children(&[panel]);

    spawn_back_button(commands, panel);
    spawn_header(commands, panel, title, FONT_HEADING, ACCENT_NEUTRAL);
    spawn_separator(commands, panel);

    let msg = commands.spawn((
        Text::new("Coming Soon"),
        TextFont { font_size: FONT_BODY, ..default() },
        TextColor(TEXT_MUTED),
        Node {
            margin: UiRect::top(Val::Px(20.0)),
            ..default()
        },
    )).id();
    commands.entity(panel).add_children(&[msg]);
}

pub(crate) fn setup_campaign(mut commands: Commands) {
    setup_coming_soon(&mut commands, "CAMPAIGN");
}

pub(crate) fn setup_tutorial(mut commands: Commands) {
    setup_coming_soon(&mut commands, "TUTORIAL");
}

pub(crate) fn setup_settings(mut commands: Commands) {
    setup_coming_soon(&mut commands, "SETTINGS");
}
