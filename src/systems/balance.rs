use bevy::prelude::*;

use crate::types::*;

/// Find the configured balance scenario and start the game in offline mode.
pub(crate) fn balance_auto_start(
    config: Res<HeadlessConfig>,
    state: Res<State<GamePhase>>,
    mut next_state: ResMut<NextState<GamePhase>>,
    mut role: ResMut<crate::net::NetRole>,
    mut selected: ResMut<SelectedScenario>,
    mut game_rng: ResMut<crate::net::GameRng>,
    mut metrics: ResMut<BalanceMetrics>,
) {
    if config.balance_scenario.is_empty() { return; }
    if *state.get() != GamePhase::Menu { return; }

    let scenarios = crate::scenarios::all_scenarios();
    let idx = scenarios.iter().position(|s| s.name == config.balance_scenario);
    let Some(idx) = idx else {
        eprintln!("ERROR: balance scenario '{}' not found. Available: {}",
            config.balance_scenario,
            scenarios.iter().map(|s| s.name).collect::<Vec<_>>().join(", "));
        std::process::exit(1);
    };

    selected.index = idx;
    *role = crate::net::NetRole::Offline;
    *game_rng = crate::net::GameRng::new(config.balance_seed);

    metrics.scenario = config.balance_scenario.clone();
    metrics.seed = config.balance_seed;

    info!("[BALANCE] Starting scenario '{}' with seed={} max_ticks={}",
        config.balance_scenario, config.balance_seed, config.max_ticks);

    next_state.set(GamePhase::Playing);
}

fn sample_balance_checkpoint(
    tick: u64,
    buf: &SwarmBuffer,
    field: &WhisperField,
    bases: &Query<(&Owner, &Health), With<HomeBase>>,
    buildings: &Query<&Owner, With<Building>>,
) -> BalanceCheckpoint {
    let mut teams = [TeamSnapshot::default(), TeamSnapshot::default(), TeamSnapshot::default()];

    for p in &buf.particles {
        let t = p.owner.min(2) as usize;
        teams[t].swarm_count += 1;
    }

    teams[2].field_hp = field.total_hp;
    teams[2].field_cells = field.cells.len();

    for (owner, health) in bases.iter() {
        let t = owner.0.min(2) as usize;
        teams[t].home_hp = health.current;
    }

    for owner in buildings.iter() {
        let t = owner.0.min(2) as usize;
        teams[t].building_count += 1;
    }

    BalanceCheckpoint { tick, teams }
}

pub(crate) fn balance_metrics_system(
    config: Res<HeadlessConfig>,
    input_buf: Res<crate::net::InputBuffer>,
    buf: Res<SwarmBuffer>,
    field: Res<WhisperField>,
    bases: Query<(&Owner, &Health), With<HomeBase>>,
    buildings: Query<&Owner, With<Building>>,
    mut metrics: ResMut<BalanceMetrics>,
) {
    if config.balance_scenario.is_empty() { return; }

    let tick = input_buf.current_tick;
    if tick == 0 { return; }
    if !tick.is_multiple_of(300) { return; }

    let checkpoint = sample_balance_checkpoint(tick, &buf, &field, &bases, &buildings);
    metrics.checkpoints.push(checkpoint);
}

pub(crate) fn balance_exit_system(
    config: Res<HeadlessConfig>,
    input_buf: Res<crate::net::InputBuffer>,
    buf: Res<SwarmBuffer>,
    field: Res<WhisperField>,
    bases: Query<(&Owner, &Health), With<HomeBase>>,
    buildings: Query<&Owner, With<Building>>,
    mut metrics: ResMut<BalanceMetrics>,
) {
    if config.balance_scenario.is_empty() { return; }
    if config.max_ticks == 0 { return; }

    let tick = input_buf.current_tick;
    if tick < config.max_ticks { return; }

    let final_checkpoint = sample_balance_checkpoint(tick, &buf, &field, &bases, &buildings);
    metrics.checkpoints.push(final_checkpoint);

    match serde_json::to_string_pretty(&*metrics) {
        Ok(json) => println!("{}", json),
        Err(e) => eprintln!("ERROR: failed to serialize balance metrics: {}", e),
    }

    std::process::exit(0);
}
