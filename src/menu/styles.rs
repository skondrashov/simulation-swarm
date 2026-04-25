use bevy::prelude::*;

use super::MenuAction;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Color constants
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) const BG_PANEL: Color = Color::linear_rgba(0.02, 0.03, 0.06, 0.85);
pub(crate) const BG_BUTTON: Color = Color::linear_rgba(0.04, 0.05, 0.08, 0.9);
pub(crate) const BG_BUTTON_HOVER: Color = Color::linear_rgba(0.08, 0.10, 0.15, 0.95);
pub(crate) const BG_BUTTON_PRESS: Color = Color::linear_rgba(0.12, 0.15, 0.20, 1.0);
pub(crate) const TEXT_PRIMARY: Color = Color::linear_rgb(0.9, 0.92, 0.95);
pub(crate) const TEXT_MUTED: Color = Color::linear_rgb(0.4, 0.42, 0.48);
pub(crate) const TEXT_DISABLED: Color = Color::linear_rgb(0.25, 0.25, 0.3);
pub(crate) const ACCENT_PROOF: Color = Color::linear_rgb(0.0, 0.8, 1.0);
pub(crate) const ACCENT_HUNGER: Color = Color::linear_rgb(1.0, 0.4, 0.1);
pub(crate) const ACCENT_WHISPER: Color = Color::linear_rgb(0.7, 0.4, 1.0);
pub(crate) const ACCENT_NEUTRAL: Color = Color::linear_rgb(0.3, 0.5, 0.7);
pub(crate) const ACCENT_DEBUG: Color = Color::linear_rgb(0.9, 0.8, 0.2);

pub(crate) const FONT_TITLE: f32 = 72.0;
pub(crate) const FONT_HEADING: f32 = 32.0;
pub(crate) const FONT_BUTTON: f32 = 24.0;
pub(crate) const FONT_BODY: f32 = 18.0;
pub(crate) const FONT_SMALL: f32 = 14.0;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// UI builder helpers
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Marker for button style feedback (idle/hover/press colors).
#[derive(Component)]
pub(crate) struct ButtonStyle {
    pub idle_bg: Color,
    pub hover_bg: Color,
    pub press_bg: Color,
    pub idle_text: Color,
    pub hover_text: Color,
    pub accent: Color,
}

impl Default for ButtonStyle {
    fn default() -> Self {
        Self {
            idle_bg: BG_BUTTON,
            hover_bg: BG_BUTTON_HOVER,
            press_bg: BG_BUTTON_PRESS,
            idle_text: TEXT_PRIMARY,
            hover_text: Color::WHITE,
            accent: ACCENT_NEUTRAL,
        }
    }
}


/// Spawn a button with an accent left border, label text, and action.
pub(crate) fn spawn_button(
    commands: &mut Commands,
    parent: Entity,
    label: &str,
    action: MenuAction,
    accent: Color,
) {
    let button = commands.spawn((
        Button,
        Node {
            width: Val::Px(400.0),
            height: Val::Px(48.0),
            margin: UiRect::vertical(Val::Px(3.0)),
            padding: UiRect::horizontal(Val::Px(16.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexStart,
            border: UiRect::left(Val::Px(3.0)),
            ..default()
        },
        BorderColor(accent),
        BackgroundColor(BG_BUTTON),
        action,
        ButtonStyle {
            accent,
            ..default()
        },
    )).with_children(|parent| {
        parent.spawn((
            Text::new(label),
            TextFont { font_size: FONT_BUTTON, ..default() },
            TextColor(TEXT_PRIMARY),
        ));
    }).id();
    commands.entity(parent).add_children(&[button]);
}

/// Spawn a disabled button (coming soon placeholder).
pub(crate) fn spawn_disabled_button(
    commands: &mut Commands,
    parent: Entity,
    label: &str,
    accent: Color,
) {
    let button = commands.spawn((
        Node {
            width: Val::Px(400.0),
            height: Val::Px(48.0),
            margin: UiRect::vertical(Val::Px(3.0)),
            padding: UiRect::horizontal(Val::Px(16.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexStart,
            border: UiRect::left(Val::Px(3.0)),
            ..default()
        },
        BorderColor(accent.with_alpha(0.3)),
        BackgroundColor(BG_BUTTON.with_alpha(0.5)),
    )).with_children(|parent| {
        parent.spawn((
            Text::new(format!("{}  Coming Soon", label)),
            TextFont { font_size: FONT_BUTTON, ..default() },
            TextColor(TEXT_DISABLED),
        ));
    }).id();
    commands.entity(parent).add_children(&[button]);
}

/// Spawn a button with a description line below the label.
pub(crate) fn spawn_button_with_desc(
    commands: &mut Commands,
    parent: Entity,
    label: &str,
    description: &str,
    action: MenuAction,
    accent: Color,
) {
    let button = commands.spawn((
        Button,
        Node {
            width: Val::Px(400.0),
            min_height: Val::Px(56.0),
            margin: UiRect::vertical(Val::Px(3.0)),
            padding: UiRect {
                left: Val::Px(16.0),
                right: Val::Px(16.0),
                top: Val::Px(8.0),
                bottom: Val::Px(8.0),
            },
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            justify_content: JustifyContent::Center,
            border: UiRect::left(Val::Px(3.0)),
            ..default()
        },
        BorderColor(accent),
        BackgroundColor(BG_BUTTON),
        action,
        ButtonStyle {
            accent,
            ..default()
        },
    )).with_children(|parent| {
        parent.spawn((
            Text::new(label),
            TextFont { font_size: FONT_BUTTON, ..default() },
            TextColor(TEXT_PRIMARY),
        ));
        parent.spawn((
            Text::new(description),
            TextFont { font_size: FONT_SMALL, ..default() },
            TextColor(TEXT_MUTED),
            Node {
                margin: UiRect::top(Val::Px(2.0)),
                ..default()
            },
        ));
    }).id();
    commands.entity(parent).add_children(&[button]);
}

/// Spawn a heading text.
pub(crate) fn spawn_header(
    commands: &mut Commands,
    parent: Entity,
    text: &str,
    font_size: f32,
    color: Color,
) {
    let header = commands.spawn((
        Text::new(text),
        TextFont { font_size, ..default() },
        TextColor(color),
        Node {
            margin: UiRect::bottom(Val::Px(8.0)),
            ..default()
        },
    )).id();
    commands.entity(parent).add_children(&[header]);
}

/// Spawn a thin separator line.
pub(crate) fn spawn_separator(commands: &mut Commands, parent: Entity) {
    let sep = commands.spawn(
        Node {
            width: Val::Px(300.0),
            height: Val::Px(1.0),
            margin: UiRect::vertical(Val::Px(8.0)),
            ..default()
        },
    ).insert(BackgroundColor(Color::linear_rgba(0.3, 0.35, 0.5, 0.3)))
    .id();
    commands.entity(parent).add_children(&[sep]);
}

/// Spawn a "BACK" button at the top.
pub(crate) fn spawn_back_button(commands: &mut Commands, parent: Entity) {
    let btn = commands.spawn((
        Button,
        Node {
            width: Val::Px(120.0),
            height: Val::Px(36.0),
            margin: UiRect::bottom(Val::Px(16.0)),
            padding: UiRect::horizontal(Val::Px(12.0)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexStart,
            align_self: AlignSelf::FlexStart,
            ..default()
        },
        BackgroundColor(Color::NONE),
        MenuAction::BackToMain,
        ButtonStyle {
            idle_bg: Color::NONE,
            hover_bg: Color::linear_rgba(0.1, 0.1, 0.15, 0.5),
            press_bg: Color::linear_rgba(0.15, 0.15, 0.2, 0.6),
            idle_text: TEXT_MUTED,
            hover_text: TEXT_PRIMARY,
            accent: TEXT_MUTED,
        },
    )).with_children(|parent| {
        parent.spawn((
            Text::new("\u{2190} BACK"),
            TextFont { font_size: FONT_BODY, ..default() },
            TextColor(TEXT_MUTED),
        ));
    }).id();
    commands.entity(parent).add_children(&[btn]);
}

/// Spawn a section label (small uppercase).
pub(crate) fn spawn_section_label(commands: &mut Commands, parent: Entity, text: &str) {
    let label = commands.spawn((
        Text::new(text),
        TextFont { font_size: FONT_SMALL, ..default() },
        TextColor(TEXT_MUTED),
        Node {
            margin: UiRect {
                top: Val::Px(12.0),
                bottom: Val::Px(4.0),
                left: Val::Px(4.0),
                ..default()
            },
            align_self: AlignSelf::FlexStart,
            ..default()
        },
    )).id();
    commands.entity(parent).add_children(&[label]);
}
