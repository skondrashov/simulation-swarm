use bevy::prelude::*;

use super::{MenuAction, ScreenUi, TitleText};
use super::styles::*;
use crate::types::MenuScreen;

/// Spawn the main menu screen UI.
pub(crate) fn setup_main_screen(mut commands: Commands) {
    // Root container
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

    // Panel card
    let panel = commands.spawn((
        Node {
            width: Val::Px(500.0),
            min_height: Val::Px(400.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(32.0)),
            ..default()
        },
        BackgroundColor(BG_PANEL),
        BorderColor(Color::linear_rgba(0.2, 0.3, 0.5, 0.3)),
    )).id();
    commands.entity(root).add_children(&[panel]);

    // Title
    let title = commands.spawn((
        Text::new("ONE GOOGOL, A.D."),
        TextFont { font_size: FONT_TITLE, ..default() },
        TextColor(ACCENT_PROOF),
        TitleText,
        Node {
            margin: UiRect::bottom(Val::Px(4.0)),
            ..default()
        },
    )).id();
    commands.entity(panel).add_children(&[title]);

    // Separator
    spawn_separator(&mut commands, panel);

    // Spacer
    let spacer = commands.spawn(Node {
        height: Val::Px(12.0),
        ..default()
    }).id();
    commands.entity(panel).add_children(&[spacer]);

    // Primary buttons
    spawn_disabled_button(&mut commands, panel, "CAMPAIGN", ACCENT_NEUTRAL);
    spawn_button(&mut commands, panel, "SKIRMISH", MenuAction::Navigate(MenuScreen::Skirmish), ACCENT_PROOF);
    spawn_button(&mut commands, panel, "MULTIPLAYER", MenuAction::Navigate(MenuScreen::Multiplayer), ACCENT_NEUTRAL);
    spawn_disabled_button(&mut commands, panel, "TUTORIAL", ACCENT_NEUTRAL);

    // Gap
    let spacer2 = commands.spawn(Node {
        height: Val::Px(8.0),
        ..default()
    }).id();
    commands.entity(panel).add_children(&[spacer2]);

    spawn_disabled_button(&mut commands, panel, "SETTINGS", ACCENT_NEUTRAL);

    // Gap before debug
    let spacer3 = commands.spawn(Node {
        height: Val::Px(12.0),
        ..default()
    }).id();
    commands.entity(panel).add_children(&[spacer3]);

    // Debug button — smaller, gold accent
    let debug_btn = commands.spawn((
        Button,
        Node {
            width: Val::Px(160.0),
            height: Val::Px(36.0),
            margin: UiRect::vertical(Val::Px(2.0)),
            padding: UiRect::horizontal(Val::Px(12.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            align_self: AlignSelf::FlexEnd,
            border: UiRect::left(Val::Px(2.0)),
            ..default()
        },
        BorderColor(ACCENT_DEBUG),
        BackgroundColor(BG_BUTTON),
        MenuAction::Navigate(MenuScreen::Debug),
        ButtonStyle {
            accent: ACCENT_DEBUG,
            ..default()
        },
    )).with_children(|parent| {
        parent.spawn((
            Text::new("Debug"),
            TextFont { font_size: FONT_SMALL, ..default() },
            TextColor(ACCENT_DEBUG),
        ));
    }).id();
    commands.entity(panel).add_children(&[debug_btn]);

    // Quit button
    let quit_btn = commands.spawn((
        Button,
        Node {
            width: Val::Px(160.0),
            height: Val::Px(36.0),
            margin: UiRect::top(Val::Px(4.0)),
            padding: UiRect::horizontal(Val::Px(12.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            align_self: AlignSelf::FlexEnd,
            ..default()
        },
        BackgroundColor(Color::NONE),
        MenuAction::Quit,
        ButtonStyle {
            idle_bg: Color::NONE,
            hover_bg: Color::linear_rgba(0.15, 0.05, 0.05, 0.5),
            press_bg: Color::linear_rgba(0.2, 0.05, 0.05, 0.6),
            idle_text: TEXT_MUTED,
            hover_text: Color::linear_rgb(1.0, 0.4, 0.4),
            accent: TEXT_MUTED,
        },
    )).with_children(|parent| {
        parent.spawn((
            Text::new("QUIT"),
            TextFont { font_size: FONT_SMALL, ..default() },
            TextColor(TEXT_MUTED),
        ));
    }).id();
    commands.entity(panel).add_children(&[quit_btn]);

    // Version text
    let version = commands.spawn((
        Text::new("v0.8.0"),
        TextFont { font_size: FONT_SMALL, ..default() },
        TextColor(TEXT_MUTED),
        Node {
            margin: UiRect::top(Val::Px(16.0)),
            ..default()
        },
    )).id();
    commands.entity(panel).add_children(&[version]);
}
