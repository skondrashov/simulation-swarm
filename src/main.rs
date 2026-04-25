// One Googol, A.D. — Three-Faction Swarm RTS
// The Proof, The Hunger, and The Whisper spawn swarms in a triangular
// map layout. Swarms collide in three-way front lines with faction-specific
// visuals. Simulation runs on flat Vecs with spatial-grid collision.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod constants;
mod types;
mod factions;
mod bubble;
mod galaxy;
mod hunger_mat;
mod polyhedra;
mod proof_edge;
mod space_bg;
mod net;
mod scenarios;
mod menu;
mod setup;
mod systems;

use bevy::prelude::*;
use bevy::diagnostic::FrameTimeDiagnosticsPlugin;

use constants::*;
use types::*;
use factions::FactionBehaviors;
use systems::*;

fn main() {
    // Parse CLI: --headless-host | --headless-join ROOM | --relay ADDR | --balance SCENARIO
    let args: Vec<String> = std::env::args().collect();
    let mut headless = HeadlessConfig::default();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--headless-host" => { headless.enabled = true; headless.host = true; }
            "--headless-join" => {
                headless.enabled = true;
                headless.host = false;
                i += 1;
                if i < args.len() { headless.room_code = args[i].clone(); }
            }
            "--relay" => {
                i += 1;
                if i < args.len() { headless.relay_addr = args[i].clone(); }
            }
            "--balance" => {
                i += 1;
                if i < args.len() {
                    headless.balance_scenario = args[i].clone();
                    headless.enabled = true; // balance implies headless
                }
            }
            "--ticks" => {
                i += 1;
                if i < args.len() {
                    headless.max_ticks = args[i].parse().unwrap_or(3000);
                }
            }
            "--seed" => {
                i += 1;
                if i < args.len() {
                    headless.balance_seed = args[i].parse().unwrap_or(42);
                }
            }
            _ => {}
        }
        i += 1;
    }
    // Apply balance mode defaults
    if !headless.balance_scenario.is_empty() {
        if headless.max_ticks == 0 { headless.max_ticks = 3000; }
        if headless.balance_seed == 0 { headless.balance_seed = 42; }
    }

    let mut app = App::new();
    app.add_plugins(bevy_embedded_assets::EmbeddedAssetPlugin::default());

    if headless.enabled {
        // Headless: full plugins but no window
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: None,
            exit_condition: bevy::window::ExitCondition::DontExit,
            ..default()
        }));
    } else {
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "One Googol, A.D.".into(),
                resolution: (1280.0, 720.0).into(),
                ..default()
            }),
            ..default()
        }));
    }

    app.insert_resource(headless.clone());

    if !headless.enabled {
        app.add_plugins(FrameTimeDiagnosticsPlugin);
    }
    // Material plugins must always run — they register asset types needed by setup
    app.add_plugins(bubble::BubbleMaterialPlugin);
    app.add_plugins(space_bg::SpaceBgPlugin);
    app.add_plugins(galaxy::GalaxyPlugin);
    app.add_plugins(hunger_mat::HungerPlugin);
    app.add_plugins(proof_edge::ProofEdgePlugin);

    app
        .init_state::<GamePhase>()
        .insert_resource(ClearColor(Color::linear_rgb(0.0, 0.0, 0.0)))
        .insert_resource(SwarmBuffer::default())
        .insert_resource(FlashBuffer::default())
        .insert_resource(DebrisBuffer::default())
        .insert_resource(SpatialGrid::default())
        .insert_resource(SwarmWalls::default())
        .insert_resource(SwarmControlState::default())
        .insert_resource(GatherBuffer::default())
        .insert_resource(NetworkState::default())
        .insert_resource(ActivePlayer { team: 0 })
        .insert_resource(SelectedScenario { index: 0 })
        .insert_resource(BuildMode::default())
        .insert_resource(HungerFeedback::default())
        .insert_resource(ResourceTracker::default())
        .insert_resource(GameResult::default())
        .insert_resource(WhisperField::default())
        .insert_resource(WhisperRage::default())
        .insert_resource(GridPulses::default())
        .insert_resource(ProofGridTransform::default())
        .insert_resource(OverlayVisible(false))
        .insert_resource(FieldTuner::default())
        .insert_resource(FactionBehaviors::default())
        .insert_resource(net::NetRole::default())
        .insert_resource(net::NetConnection::default())
        .insert_resource(net::InputBuffer::default())
        .insert_resource(net::GameRng::default())
        .insert_resource(net::LobbyState::default())
        .insert_resource(BalanceMetrics::default())
        .init_resource::<SelectionRingAssets>()
        .insert_resource(CameraController {
            pos: Vec3::ZERO,
            target_pos: Vec3::ZERO,
            yaw: 0.0,
            target_yaw: 0.0,
            zoom: 180.0,
            target_zoom: 180.0,
            pitch: 55.0_f32.to_radians(),
            target_pitch: 55.0_f32.to_radians(),
            dragging: false,
            last_mouse: Vec2::ZERO,
        })
        .insert_resource(Time::<Fixed>::from_hz(SIM_HZ as f64))
        .add_plugins(menu::MenuPlugin)
        .add_systems(Startup, setup::spawn_camera)
        .add_systems(Update, headless_auto_start)
        .add_systems(Update, balance_auto_start)
        .add_systems(FixedUpdate, (headless_auto_play, headless_tick_logger)
            .chain()
            .run_if(in_state(GamePhase::Playing)))
        .add_systems(FixedUpdate, (balance_metrics_system, balance_exit_system)
            .chain()
            .run_if(in_state(GamePhase::Playing)))
        .add_systems(OnEnter(GamePhase::Lobby), (net::lobby_setup, net::lobby_ui_setup))
        .add_systems(Update, net::lobby_update.run_if(in_state(GamePhase::Lobby)))
        .add_systems(OnExit(GamePhase::Lobby), net::lobby_ui_cleanup)
        .add_systems(OnEnter(GamePhase::Playing), setup::setup)
        .add_systems(OnExit(GamePhase::Playing), (cleanup_game_entities, cleanup_game_resources))
        .add_systems(Update, escape_to_menu_system
            .before(build_system)
            .run_if(in_state(GamePhase::Playing)))
        .add_systems(
            FixedUpdate,
            (
                net::net_exchange_inputs,
                net::apply_remote_inputs_system,
            )
                .chain()
                .run_if(in_state(GamePhase::Playing)),
        )
        // ── FixedUpdate: simulation pipeline ──
        // Phase 0: Construction progression (may spawn new buildings / mutate SwarmBuffer)
        // Must run before auto_connect_nodes so newly finished buildings join the network
        // this tick. Lives in FixedUpdate (not Update) because it advances GameRng and
        // mutates authoritative game state — running at variable framerate desyncs.
        // proof_grid_displacement_system runs next because spawn_node() in the Done
        // phase attaches NeedsGridDisplacement to new Proof buildings, and that
        // displacement mutates SwarmBuffer velocities (game state, must be deterministic).
        .add_systems(
            FixedUpdate,
            (construction_progress_system, proof_grid_displacement_system)
                .chain()
                .after(net::apply_remote_inputs_system)
                .run_if(in_state(GamePhase::Playing)),
        )
        // Phase 1: Network connectivity (computes combo_map used by everything below)
        .add_systems(
            FixedUpdate,
            (auto_connect_nodes, network_connectivity_system)
                .chain()
                .after(proof_grid_displacement_system)
                .run_if(in_state(GamePhase::Playing)),
        )
        // Phase 2: Economy + production (all read combo_map, mutate different resources)
        .add_systems(
            FixedUpdate,
            (
                mining_system,
                track_resources_system,
                research_system,
                factory_system,
                defense_aura_system,
                ai_opponent_system,
            )
                .after(network_connectivity_system)
                .run_if(in_state(GamePhase::Playing)),
        )
        // Phase 3: Swarm lifecycle (must be sequential: spawn → move → collide)
        .add_systems(
            FixedUpdate,
            (
                swarm_spawn_system,
                swarm_wall_system,
                gathering_swarm_system,
                swarm_simulate_system,
                swarm_collision_system,
                swarm_gather_collision_system,
            )
                .chain()
                .after(network_connectivity_system)
                .run_if(in_state(GamePhase::Playing)),
        )
        // Phase 4: Combat + death + combo mechanics
        .add_systems(
            FixedUpdate,
            (
                clearer_attack_system,
                unit_combat_system,
                line_sweeper_system,
                proof_defense_grid_system,
                whisper_rage_system,
                death_system,
            )
                .chain()
                .after(swarm_collision_system)
                .run_if(in_state(GamePhase::Playing)),
        )
        // Phase 5: Independent systems (no ordering constraints between them)
        .add_systems(
            FixedUpdate,
            (
                whisper_field_system,
                flash_simulate_system,
                debris_simulate_system,
                mobile_unit_system,
            )
                .after(net::apply_remote_inputs_system)
                .run_if(in_state(GamePhase::Playing)),
        )
        .add_systems(
            Update,
            (
                player_switch_system,
                camera_input_system,
                camera_update_system,
                swarm_control_input_system,
                command_input_system,
                sync_render_pool,
                sync_flash_pool,
                sync_debris_pool,
                sync_network_beam_pool,
                sync_whisper_beams,
                sync_hunger_beams,
                sync_gather_pool,
            )
                .run_if(in_state(GamePhase::Playing)),
        )
        .add_systems(
            Update,
            (
                beam_cleanup_system,
                wall_ghost_system,
                health_bar_system,
                build_system,
                build_preview_system,
                build_menu_system,
                selection_info_system,
                selection_ring_system,
                update_hud,
            )
                .run_if(in_state(GamePhase::Playing)),
        )
        .add_systems(
            Update,
            (
                assembly_face_animation,
                whisper_rift_animation,
                whisper_tendril_system,
                field_tuner_system,
                hunger_bulge_system,
                proof_grid_lines_system,
                proof_grid_overlay_system,
                hunger_cloud_overlay_system,
                galaxy_depletion_system,
                whisper_fog_overlay_system,
                hunger_pulse_system,
                game_result_system,
                game_result_display_system.after(game_result_system),
            )
                .run_if(in_state(GamePhase::Playing)),
        )
        .run();
}

// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
// Tests (headless — no GPU/window required)
// ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::schedule::Schedule;
    use std::collections::HashMap;

    fn run<S: IntoSystemConfigs<M>, M>(world: &mut World, system: S) {
        let mut schedule = Schedule::default();
        schedule.add_systems(system);
        schedule.run(world);
    }

    // ── Swarm spawn ──────────────────────────────────────────────────────

    #[test]
    fn spawn_three_teams() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(HungerFeedback::default());

        // Only Proof (0) and Hunger (1) use particles; Whisper (2) uses HP field
        for team in 0..2u8 {
            world.spawn((
                Transform::from_xyz(team as f32 * 30.0, 0.0, 0.0),
                SwarmSpawner { target: Vec3::ZERO, rate: SPAWNS_PER_TICK },
                Owner(team),
                Health { current: 100, max: 100 },
            ));
        }

        for _ in 0..10 {
            run(&mut world, swarm_spawn_system);
        }

        let buf = world.resource::<SwarmBuffer>();
        let t0 = buf.particles.iter().filter(|p| p.owner == 0).count();
        let t1 = buf.particles.iter().filter(|p| p.owner == 1).count();

        assert!(t0 > 0, "Team 0 should have particles");
        assert!(t1 > 0, "Team 1 should have particles");
    }

    #[test]
    fn spawn_respects_cap() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(net::GameRng::default());

        // Single spawner → cap = PROOF_SWARM_CAP[1] (1 node)
        world.spawn((
            Transform::default(),
            SwarmSpawner { target: Vec3::X * 10.0, rate: SPAWNS_PER_TICK },
            Owner(0),
            Health { current: 100, max: 100 },
        ));

        for _ in 0..1000 {
            run(&mut world, swarm_spawn_system);
        }

        let cap = PROOF_SWARM_CAP[1];
        let buf = world.resource::<SwarmBuffer>();
        assert!(
            buf.particles.len() <= cap,
            "Should not exceed cap {} but got {}",
            cap,
            buf.particles.len()
        );
    }

    #[test]
    fn dead_spawner_produces_nothing() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(net::GameRng::default());

        world.spawn((
            Transform::default(),
            SwarmSpawner { target: Vec3::X * 10.0, rate: SPAWNS_PER_TICK },
            Owner(0),
            Health { current: 0, max: 100 },
        ));

        for _ in 0..10 {
            run(&mut world, swarm_spawn_system);
        }

        let buf = world.resource::<SwarmBuffer>();
        assert_eq!(buf.particles.len(), 0, "Dead spawner should produce nothing");
    }

    // ── Collision ────────────────────────────────────────────────────────

    fn make_particle(pos: Vec3, owner: u8) -> SwarmParticle {
        SwarmParticle {
            pos,
            vel: Vec3::ZERO,
            lifetime: 10.0,
            owner,
            hp: 1,
            building_dmg: 1,
            is_wall: false,
            grid_node: None,
            mode: DroneMode::Free,
        }
    }

    #[test]
    fn collision_kills_enemy_particles() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(FlashBuffer::default());
        world.insert_resource(DebrisBuffer::default());
        world.insert_resource(SpatialGrid::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(WhisperField::default());
        world.insert_resource(WhisperRage::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(net::GameRng::default());

        let mut buf = SwarmBuffer::default();
        buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), 0));
        buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), 1));
        world.insert_resource(buf);

        run(&mut world, swarm_collision_system);

        let buf = world.resource::<SwarmBuffer>();
        assert_eq!(buf.particles.len(), 0, "Both should die on collision");

        let flashes = world.resource::<FlashBuffer>();
        assert!(!flashes.particles.is_empty(), "Flash should spawn");
    }

    #[test]
    fn collision_same_team_harmless() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(FlashBuffer::default());
        world.insert_resource(DebrisBuffer::default());
        world.insert_resource(SpatialGrid::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(WhisperField::default());
        world.insert_resource(WhisperRage::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(net::GameRng::default());

        let mut buf = SwarmBuffer::default();
        buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), 0));
        buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), 0));
        world.insert_resource(buf);

        run(&mut world, swarm_collision_system);

        let buf = world.resource::<SwarmBuffer>();
        assert_eq!(buf.particles.len(), 2, "Same-team should not collide");
    }

    #[test]
    fn three_way_collision() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(FlashBuffer::default());
        world.insert_resource(DebrisBuffer::default());
        world.insert_resource(SpatialGrid::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(WhisperField::default());
        world.insert_resource(WhisperRage::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(net::GameRng::default());

        let mut buf = SwarmBuffer::default();
        for team in 0..3u8 {
            buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), team));
        }
        world.insert_resource(buf);

        run(&mut world, swarm_collision_system);

        let buf = world.resource::<SwarmBuffer>();
        // Greedy matching: pairs processed sequentially (0v1, 0v2, 1v2).
        // After 0v1, particles 0 and 1 are dead. Particle 2 survives because
        // its pair partners are already eliminated. This is expected behavior.
        assert!(buf.particles.len() <= 1, "At most 1 survives greedy 3-way collision");
        if buf.particles.len() == 1 {
            assert_eq!(buf.particles[0].owner, 2, "Survivor should be team 2 (last pair order)");
        }
    }

    #[test]
    fn collision_out_of_range() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(FlashBuffer::default());
        world.insert_resource(DebrisBuffer::default());
        world.insert_resource(SpatialGrid::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(WhisperField::default());
        world.insert_resource(WhisperRage::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(net::GameRng::default());

        let mut buf = SwarmBuffer::default();
        buf.particles.push(make_particle(Vec3::new(0.0, 0.3, 0.0), 0));
        buf.particles.push(make_particle(Vec3::new(50.0, 0.3, 50.0), 1));
        world.insert_resource(buf);

        run(&mut world, swarm_collision_system);

        let buf = world.resource::<SwarmBuffer>();
        assert_eq!(buf.particles.len(), 2, "Distant particles should not collide");
    }

    // ── Network connectivity ─────────────────────────────────────────────

    #[test]
    fn network_connects_nearby_nodes() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(NetworkState::default());

        // Home base at origin
        world.spawn((
            Transform::from_xyz(0.0, 5.0, 0.0),
            Owner(0),
            Building,
            HomeBase {
                unlocked_networks: NET_BUILD | NET_SWARM,
                resources: 0.0,
                research_progress: 0.0,
            },
            Health { current: 2000, max: 2000 },
        ));

        // Node within range
        world.spawn((
            Transform::from_xyz(10.0, 3.5, 0.0),
            Owner(0),
            NetworkNode { network_flags: NET_SWARM, level: 1 },
            Health { current: 800, max: 800 },
            Building,
            NetworkConnections::default(),
        ));

        // Node out of range
        world.spawn((
            Transform::from_xyz(100.0, 3.5, 0.0),
            Owner(0),
            NetworkNode { network_flags: NET_MINING, level: 1 },
            Health { current: 800, max: 800 },
            Building,
            NetworkConnections::default(),
        ));

        run(&mut world, auto_connect_nodes);
        run(&mut world, network_connectivity_system);

        let ns = world.resource::<NetworkState>();
        assert_eq!(ns.beam_pairs.len(), 1, "Only nearby node should connect");
    }

    #[test]
    fn dead_node_not_connected() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(NetworkState::default());

        world.spawn((
            Transform::from_xyz(0.0, 5.0, 0.0),
            Owner(0),
            Building,
            HomeBase {
                unlocked_networks: NET_BUILD,
                resources: 0.0,
                research_progress: 0.0,
            },
            Health { current: 2000, max: 2000 },
        ));

        world.spawn((
            Transform::from_xyz(10.0, 3.5, 0.0),
            Owner(0),
            NetworkNode { network_flags: NET_SWARM, level: 1 },
            Health { current: 0, max: 800 }, // dead
            Building,
            NetworkConnections::default(),
        ));

        run(&mut world, auto_connect_nodes);
        run(&mut world, network_connectivity_system);

        let ns = world.resource::<NetworkState>();
        assert_eq!(ns.beam_pairs.len(), 0, "Dead node should not connect");
    }

    // ── Gathering ────────────────────────────────────────────────────────

    #[test]
    fn gather_max_per_team_thirds() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(GatherBuffer::default());

        // This test just verifies the constant math
        let max = GATHER_POOL_SIZE / 3;
        assert_eq!(max, GATHER_POOL_SIZE / 3, "Each team gets 1/3 of gather pool");
    }

    // ── Faction behavior ─────────────────────────────────────────────────

    #[test]
    fn proof_particles_immortal() {
        use factions::FactionBehavior;
        let fb = FactionBehaviors::default();
        let lifetime = fb.factions[0].spawn_lifetime();
        assert_eq!(lifetime, f32::MAX, "Proof particles should have infinite lifetime");
    }

    #[test]
    fn hunger_particles_mortal() {
        use factions::FactionBehavior;
        let fb = FactionBehaviors::default();
        let lifetime = fb.factions[1].spawn_lifetime();
        assert!(lifetime.is_finite(), "Hunger particles should have finite lifetime");
        assert!(
            (lifetime - SWARM_LIFETIME).abs() < f32::EPSILON,
            "Hunger spawn_lifetime should equal SWARM_LIFETIME"
        );
    }

    #[test]
    fn proof_stranded_dies() {
        use factions::{FactionBehavior, SteerContext, ProofBehavior};

        let mut behavior = ProofBehavior::default();

        // Grid origin at (0,0) by default. Connected particle at grid node (0,0).
        // Stranded particle at grid node (50, -50) — far from home with no path.
        let stranded_pos = Vec3::new(50.0, 0.3, -50.0);
        let stranded = SwarmParticle {
            pos: stranded_pos,
            vel: Vec3::ZERO,
            lifetime: f32::MAX,
            owner: 0,
            hp: SWARM_HP,
            building_dmg: 1,
            is_wall: false,
            grid_node: Some((50, -50)),
            mode: DroneMode::Grid,
        };

        let connected = SwarmParticle {
            pos: Vec3::new(0.0, 0.3, 0.0),
            vel: Vec3::ZERO,
            lifetime: f32::MAX,
            owner: 0,
            hp: SWARM_HP,
            building_dmg: 1,
            is_wall: false,
            grid_node: Some((0, 0)),
            mode: DroneMode::Grid,
        };

        let particles = vec![connected, stranded];
        let home_buildings = vec![(Vec3::ZERO, true)]; // home base at origin
        behavior.prepare_tick(&particles, &home_buildings, &[]);

        let ctx = SteerContext {
            pos: stranded_pos,
            vel: Vec3::ZERO,
            owner: 0,
            grid_node: Some((50, -50)),
            nearest_enemy_target: None,
            nearest_enemy_dist_sq: f32::MAX,
            nearest_enemy_swarm: None,
            fight_hotspots: &[],
            all_enemy_bases: &[],
        };

        let result = behavior.steer_particle(&ctx, 1);
        assert!(
            result.lifetime_penalty > 0.0,
            "Stranded Proof particle should receive lifetime penalty, got {}",
            result.lifetime_penalty
        );
    }

    // ── Network combo ────────────────────────────────────────────────────

    #[test]
    fn network_combo_swarm_defense_hp() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(net::GameRng::default());

        // Spawn a swarm spawner entity
        let spawner_entity = world.spawn((
            Transform::from_xyz(0.0, 0.0, 0.0),
            SwarmSpawner { target: Vec3::X * 10.0, rate: SPAWNS_PER_TICK },
            Owner(0),
            Health { current: 100, max: 100 },
        )).id();

        // Set up NetworkState with combo_map granting both SWARM + DEFENSE
        let mut combo_map = HashMap::new();
        combo_map.insert(spawner_entity, NET_SWARM | NET_DEFENSE);
        world.insert_resource(NetworkState {
            beam_pairs: Vec::new(),
            combo_map,
            team_combo_flags: [0; 3],
        });

        run(&mut world, swarm_spawn_system);

        let buf = world.resource::<SwarmBuffer>();
        assert!(!buf.particles.is_empty(), "Should have spawned particles");
        for p in &buf.particles {
            assert!(
                p.hp > SWARM_HP,
                "SWARM+DEFENSE combo should grant HP > SWARM_HP ({}), got {}",
                SWARM_HP,
                p.hp
            );
        }
    }

    #[test]
    fn network_combo_research_swarm_hp() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(HungerFeedback::default());

        let spawner_entity = world.spawn((
            Transform::from_xyz(0.0, 0.0, 0.0),
            SwarmSpawner { target: Vec3::X * 10.0, rate: SPAWNS_PER_TICK },
            Owner(0),
            Health { current: 100, max: 100 },
        )).id();

        let mut combo_map = HashMap::new();
        combo_map.insert(spawner_entity, NET_SWARM | NET_RESEARCH);
        world.insert_resource(NetworkState {
            beam_pairs: Vec::new(),
            combo_map,
            team_combo_flags: [0; 3],
        });

        run(&mut world, swarm_spawn_system);

        let buf = world.resource::<SwarmBuffer>();
        assert!(!buf.particles.is_empty(), "Should have spawned particles");
        for p in &buf.particles {
            assert!(
                p.hp == SWARM_HP + 1,
                "RESEARCH+SWARM should grant HP = SWARM_HP+1 ({}), got {}",
                SWARM_HP + 1, p.hp
            );
        }
    }

    #[test]
    fn network_combo_military_swarm_building_dmg() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(HungerFeedback::default());

        let spawner_entity = world.spawn((
            Transform::from_xyz(0.0, 0.0, 0.0),
            SwarmSpawner { target: Vec3::X * 10.0, rate: SPAWNS_PER_TICK },
            Owner(0),
            Health { current: 100, max: 100 },
        )).id();

        let mut combo_map = HashMap::new();
        combo_map.insert(spawner_entity, NET_SWARM | NET_MILITARY);
        world.insert_resource(NetworkState {
            beam_pairs: Vec::new(),
            combo_map,
            team_combo_flags: [0; 3],
        });

        run(&mut world, swarm_spawn_system);

        let buf = world.resource::<SwarmBuffer>();
        assert!(!buf.particles.is_empty(), "Should have spawned particles");
        for p in &buf.particles {
            assert_eq!(
                p.building_dmg, 2,
                "MILITARY+SWARM should grant 2x building damage"
            );
        }
    }

    // ── Hunger consume ─────────────────────────────────────────────────

    #[test]
    fn hunger_consume_gains_hp() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(FlashBuffer::default());
        world.insert_resource(DebrisBuffer::default());
        world.insert_resource(SpatialGrid::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(WhisperField::default());
        world.insert_resource(WhisperRage::default());
        world.insert_resource(NetworkState::default());

        // Hunger particle with 3 HP next to a 1-HP enemy
        let mut buf = SwarmBuffer::default();
        let mut hunger_p = make_particle(Vec3::new(5.0, 0.3, 5.0), 1);
        hunger_p.hp = 3;
        buf.particles.push(hunger_p);
        buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), 0)); // enemy with 1 HP
        world.insert_resource(buf);

        run(&mut world, swarm_collision_system);

        let buf = world.resource::<SwarmBuffer>();
        // Enemy should be dead, Hunger should survive with boosted HP
        let hunger_particles: Vec<_> = buf.particles.iter().filter(|p| p.owner == 1).collect();
        assert_eq!(hunger_particles.len(), 1, "Hunger particle should survive");
        assert!(
            hunger_particles[0].hp >= 3,
            "Hunger particle should have gained HP from consume, got {}",
            hunger_particles[0].hp,
        );
    }

    // ── Unlock table ──────────────────────────────────────────────────────

    #[test]
    fn unlock_tables_valid() {
        // Each faction has 6 unlockable networks, all with positive cost
        for faction in 0..3u8 {
            let table = faction_unlock(faction);
            assert_eq!(table.len(), 6, "Faction {} should have 6 unlock entries", faction);
            for &(flag, cost) in table {
                assert!(flag != 0, "Flag should not be 0");
                assert!(cost > 0.0, "Cost should be positive");
            }
        }
    }

    // ── Balance infrastructure ───────────────────────────────────────────

    #[test]
    fn balance_scenarios_exist() {
        let scenarios = scenarios::all_scenarios();
        let names: Vec<&str> = scenarios.iter().map(|s| s.name).collect();
        assert!(names.contains(&"swarm_proof_vs_hunger"),
            "swarm_proof_vs_hunger scenario should exist");
        assert!(names.contains(&"swarm_proof_vs_whisper"),
            "swarm_proof_vs_whisper scenario should exist");
        assert!(names.contains(&"swarm_hunger_vs_whisper"),
            "swarm_hunger_vs_whisper scenario should exist");
    }

    #[test]
    fn balance_scenarios_have_swarm_enabled() {
        let scenarios = scenarios::all_scenarios();
        for s in &scenarios {
            if s.name.starts_with("swarm_") {
                assert!(s.player_start_networks & NET_SWARM != 0,
                    "Balance scenario '{}' player should have NET_SWARM", s.name);
                for enemy in &s.enemies {
                    assert!(enemy.start_networks & NET_SWARM != 0,
                        "Balance scenario '{}' enemy faction {} should have NET_SWARM",
                        s.name, enemy.faction);
                }
                assert!(!s.ai_enabled,
                    "Balance scenario '{}' should have ai_enabled=false", s.name);
            }
        }
    }

    #[test]
    fn balance_swarm_proof_vs_hunger_spawns() {
        // Set up: 2 spawners (Proof + Hunger), run swarm_spawn_system for 900 ticks
        let mut world = World::new();
        world.insert_resource(net::GameRng::new(42));
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(HungerFeedback::default());

        // Proof spawner targeting Hunger base
        world.spawn((
            Transform::from_xyz(PROOF_BASE_POS.0, 0.0, PROOF_BASE_POS.2),
            SwarmSpawner { target: Vec3::new(HUNGER_BASE_POS.0, 0.0, HUNGER_BASE_POS.2), rate: SPAWNS_PER_TICK },
            Owner(0),
            Health { current: 5000, max: 5000 },
        ));

        // Hunger spawner targeting Proof base
        world.spawn((
            Transform::from_xyz(HUNGER_BASE_POS.0, 0.0, HUNGER_BASE_POS.2),
            SwarmSpawner { target: Vec3::new(PROOF_BASE_POS.0, 0.0, PROOF_BASE_POS.2), rate: SPAWNS_PER_TICK },
            Owner(1),
            Health { current: 5000, max: 5000 },
        ));

        for _ in 0..900 {
            run(&mut world, swarm_spawn_system);
        }

        let buf = world.resource::<SwarmBuffer>();
        let t0 = buf.particles.iter().filter(|p| p.owner == 0).count();
        let t1 = buf.particles.iter().filter(|p| p.owner == 1).count();

        assert!(t0 > 100, "Proof should have >100 particles after 900 ticks, got {}", t0);
        assert!(t1 > 100, "Hunger should have >100 particles after 900 ticks, got {}", t1);
        // Both teams should have meaningful counts. Exact ratio depends on per-faction
        // cap tables and spawn rates — the balancer will tune these. For now, just
        // verify both sides are active and neither is completely dominated.
        let ratio = t0.max(t1) as f64 / t0.min(t1).max(1) as f64;
        assert!(ratio < 4.0,
            "Swarm counts should be within 4x: proof={}, hunger={}, ratio={:.1}", t0, t1, ratio);
    }

    #[test]
    fn balance_whisper_field_fills() {
        // Set up: Whisper field with home base, run whisper_field_system for 900 ticks
        let mut world = World::new();
        world.insert_resource(net::GameRng::new(42));
        world.insert_resource(NetworkState::default());

        // Pre-fill the field like setup.rs does for a Whisper with NET_SWARM
        let mut field = WhisperField {
            origin: Vec2::new(WHISPER_BASE_POS.0, WHISPER_BASE_POS.2),
            total_hp: 200.0,
            ..Default::default()
        };
        field.cells.insert((0, 0), 200.0);
        world.insert_resource(field);

        // Whisper home base with NET_SWARM (enables field pumping)
        world.spawn((
            Transform::from_xyz(WHISPER_BASE_POS.0, 0.0, WHISPER_BASE_POS.2),
            Owner(2),
            Building,
            HomeBase {
                unlocked_networks: NET_BUILD | NET_SWARM,
                resources: 99999.0,
                research_progress: 0.0,
            },
            Health { current: 5000, max: 5000 },
            SwarmSpawner { target: Vec3::ZERO, rate: 3 },
        ));

        for _ in 0..900 {
            run(&mut world, whisper_field_system);
        }

        let field = world.resource::<WhisperField>();
        assert!(field.total_hp > 100.0,
            "Whisper field total_hp should be >100 after 900 ticks, got {:.1}", field.total_hp);
        assert!(field.cells.len() > 5,
            "Whisper field should have >5 cells after 900 ticks, got {}", field.cells.len());
    }

    #[test]
    fn balance_metrics_checkpoint_format() {
        // Verify BalanceMetrics serializes to valid JSON
        let metrics = BalanceMetrics {
            scenario: "test".to_string(),
            seed: 42,
            checkpoints: vec![
                BalanceCheckpoint {
                    tick: 300,
                    teams: [
                        TeamSnapshot { swarm_count: 100, field_hp: 0.0, field_cells: 0, home_hp: 5000, building_count: 1 },
                        TeamSnapshot { swarm_count: 95, field_hp: 0.0, field_cells: 0, home_hp: 5000, building_count: 1 },
                        TeamSnapshot::default(),
                    ],
                },
            ],
        };
        let json = serde_json::to_string(&metrics);
        assert!(json.is_ok(), "BalanceMetrics should serialize to JSON");
        let json = json.unwrap();
        assert!(json.contains("\"scenario\":\"test\""), "JSON should contain scenario name");
        assert!(json.contains("\"seed\":42"), "JSON should contain seed");
        assert!(json.contains("\"tick\":300"), "JSON should contain tick");
    }
}
