mod styles;
mod backdrop;
mod main_screen;
mod skirmish;
mod multiplayer;
mod debug;
mod placeholders;

use bevy::prelude::*;
use rand::Rng;

use crate::types::*;
use crate::net::{NetRole, NetConnection};

pub(crate) use styles::ButtonStyle;

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Shared components
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Marker for all screen-specific UI entities. Despawned on screen transition.
#[derive(Component)]
pub(crate) struct ScreenUi;

/// Marker for 3D backdrop entities. Despawned when leaving GamePhase::Menu.
#[derive(Component)]
pub(crate) struct MenuBackdrop;

/// Marker for the animated title text.
#[derive(Component)]
pub(crate) struct TitleText;

/// Action carried by each interactive button.
#[derive(Component, Clone)]
pub(crate) enum MenuAction {
    Navigate(MenuScreen),
    StartSkirmish(usize),
    HostWithScenario(usize),
    JoinGame,
    BackToMain,
    Quit,
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Plugin
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

pub(crate) struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app
            .add_sub_state::<MenuScreen>()
            // Backdrop: tied to GamePhase::Menu (persists across screen transitions)
            .add_systems(OnEnter(GamePhase::Menu), backdrop::spawn_backdrop)
            .add_systems(OnExit(GamePhase::Menu), backdrop::despawn_backdrop)
            .add_systems(Update, backdrop::animate_backdrop.run_if(in_state(GamePhase::Menu)))
            // Screen setup/cleanup
            .add_systems(OnEnter(MenuScreen::Main), main_screen::setup_main_screen)
            .add_systems(OnExit(MenuScreen::Main), cleanup_screen)
            .add_systems(OnEnter(MenuScreen::Skirmish), skirmish::setup_skirmish)
            .add_systems(OnExit(MenuScreen::Skirmish), cleanup_screen)
            .add_systems(OnEnter(MenuScreen::Multiplayer), multiplayer::setup_multiplayer)
            .add_systems(OnExit(MenuScreen::Multiplayer), cleanup_screen)
            .add_systems(OnEnter(MenuScreen::HostPicking), multiplayer::setup_host_picking)
            .add_systems(OnExit(MenuScreen::HostPicking), cleanup_screen)
            .add_systems(OnEnter(MenuScreen::Campaign), placeholders::setup_campaign)
            .add_systems(OnExit(MenuScreen::Campaign), cleanup_screen)
            .add_systems(OnEnter(MenuScreen::Tutorial), placeholders::setup_tutorial)
            .add_systems(OnExit(MenuScreen::Tutorial), cleanup_screen)
            .add_systems(OnEnter(MenuScreen::Settings), placeholders::setup_settings)
            .add_systems(OnExit(MenuScreen::Settings), cleanup_screen)
            .add_systems(OnEnter(MenuScreen::Debug), debug::setup_debug)
            .add_systems(OnExit(MenuScreen::Debug), cleanup_screen)
            // Interaction + visual feedback
            .add_systems(Update, (
                menu_button_interaction,
                button_visual_feedback,
                title_color_cycle,
            ).run_if(in_state(GamePhase::Menu)));
    }
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Systems
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

/// Despawn all screen-specific UI entities.
fn cleanup_screen(
    mut commands: Commands,
    screen_q: Query<Entity, With<ScreenUi>>,
) {
    for e in screen_q.iter() {
        commands.entity(e).despawn_recursive();
    }
}

/// Handle button presses: read MenuAction and dispatch.
fn menu_button_interaction(
    interaction_q: Query<(&Interaction, &MenuAction), Changed<Interaction>>,
    mut next_screen: ResMut<NextState<MenuScreen>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
    mut selected: ResMut<SelectedScenario>,
    mut role: ResMut<NetRole>,
    mut conn: ResMut<NetConnection>,
    mut exit: EventWriter<AppExit>,
) {
    for (interaction, action) in interaction_q.iter() {
        if *interaction != Interaction::Pressed {
            continue;
        }

        match action {
            MenuAction::Navigate(screen) => {
                next_screen.set(*screen);
            }
            MenuAction::StartSkirmish(idx) => {
                selected.index = *idx;
                *role = NetRole::Offline;
                next_phase.set(GamePhase::Playing);
            }
            MenuAction::HostWithScenario(idx) => {
                selected.index = *idx;
                // Generate room code
                let code: String = (0..4)
                    .map(|_| (b'A' + rand::thread_rng().gen_range(0..26u8)) as char)
                    .collect();
                info!("Room code: {}", code);
                conn.room_code = code;
                *role = NetRole::Host;
                next_phase.set(GamePhase::Lobby);
            }
            MenuAction::JoinGame => {
                *role = NetRole::Client;
                next_phase.set(GamePhase::Lobby);
            }
            MenuAction::BackToMain => {
                next_screen.set(MenuScreen::Main);
            }
            MenuAction::Quit => {
                exit.send(AppExit::Success);
            }
        }
    }
}

/// Update button background + text color based on interaction state.
fn button_visual_feedback(
    mut interaction_q: Query<
        (&Interaction, &ButtonStyle, &mut BackgroundColor, &mut BorderColor, &Children),
        Changed<Interaction>,
    >,
    mut text_q: Query<&mut TextColor>,
) {
    for (interaction, style, mut bg, mut border, children) in interaction_q.iter_mut() {
        let (new_bg, new_text, border_alpha) = match *interaction {
            Interaction::Pressed => (style.press_bg, style.hover_text, 1.0_f32),
            Interaction::Hovered => (style.hover_bg, style.hover_text, 1.0),
            Interaction::None => (style.idle_bg, style.idle_text, 0.8),
        };
        *bg = BackgroundColor(new_bg);
        *border = BorderColor(style.accent.with_alpha(border_alpha));

        // Update text color on all text children
        for &child in children.iter() {
            if let Ok(mut text_color) = text_q.get_mut(child) {
                *text_color = TextColor(new_text);
            }
        }
    }
}

/// Cycle the title text color through faction hues.
fn title_color_cycle(
    time: Res<Time>,
    mut query: Query<&mut TextColor, With<TitleText>>,
) {
    let t = time.elapsed_secs();
    // Cycle through 3 faction colors: cyan -> purple -> orange -> cyan
    let cycle = (t * 0.5) % 3.0; // complete cycle every 6 seconds
    let (r, g, b) = if cycle < 1.0 {
        // cyan -> purple
        let f = cycle;
        (
            0.0 + f * 0.7,
            0.8 - f * 0.4,
            1.0,
        )
    } else if cycle < 2.0 {
        // purple -> orange
        let f = cycle - 1.0;
        (
            0.7 + f * 0.3,
            0.4 - f * 0.0,
            1.0 - f * 0.9,
        )
    } else {
        // orange -> cyan
        let f = cycle - 2.0;
        (
            1.0 - f * 1.0,
            0.4 + f * 0.4,
            0.1 + f * 0.9,
        )
    };

    for mut color in query.iter_mut() {
        *color = TextColor(Color::linear_rgb(r, g, b));
    }
}
