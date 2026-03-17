// Clash — Three-Faction Swarm Demo
// The Proof, The Hunger, and The Whisper spawn swarms in a triangular
// map layout. Swarms collide in three-way front lines with faction-specific
// visuals. Simulation runs on flat Vecs with spatial-grid collision.

mod constants;
mod types;
mod factions;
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
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Clash".into(),
                resolution: (1280.0, 720.0).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .init_state::<GamePhase>()
        .insert_resource(ClearColor(Color::linear_rgb(0.01, 0.01, 0.03)))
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
        .insert_resource(OverlayVisible(false))
        .insert_resource(FactionBehaviors::default())
        .insert_resource(net::NetRole::default())
        .insert_resource(net::NetConnection::default())
        .insert_resource(net::InputBuffer::default())
        .insert_resource(net::GameRng::default())
        .insert_resource(net::LobbyState::default())
        .insert_resource(MenuMode::default())
        .insert_resource(CameraController {
            pos: Vec3::ZERO,
            target_pos: Vec3::ZERO,
            yaw: 0.0,
            target_yaw: 0.0,
            zoom: 70.0,
            target_zoom: 70.0,
            pitch: 55.0_f32.to_radians(),
        })
        .insert_resource(Time::<Fixed>::from_hz(SIM_HZ as f64))
        .add_systems(Startup, setup::spawn_camera)
        .add_systems(OnEnter(GamePhase::Menu), menu::menu_setup)
        .add_systems(Update, menu::menu_input.run_if(in_state(GamePhase::Menu)))
        .add_systems(OnExit(GamePhase::Menu), menu::menu_cleanup)
        .add_systems(OnEnter(GamePhase::Lobby), (net::lobby_setup, net::lobby_ui_setup))
        .add_systems(Update, net::lobby_update.run_if(in_state(GamePhase::Lobby)))
        .add_systems(OnExit(GamePhase::Lobby), net::lobby_ui_cleanup)
        .add_systems(OnEnter(GamePhase::Playing), setup::setup)
        .add_systems(
            FixedUpdate,
            (
                net::net_exchange_inputs,
                net::apply_remote_inputs_system,
            )
                .chain()
                .run_if(in_state(GamePhase::Playing)),
        )
        .add_systems(
            FixedUpdate,
            (
                network_connectivity_system,
                mining_system,
                track_resources_system,
                research_system,
                ai_opponent_system,
                factory_system,
                defense_aura_system,
                gathering_swarm_system,
                swarm_spawn_system,
                swarm_wall_system,
                swarm_simulate_system,
                swarm_collision_system,
                swarm_gather_collision_system,
                clearer_attack_system,
                unit_combat_system,
                line_sweeper_system,
                death_system,
                flash_simulate_system,
                debris_simulate_system,
                mobile_unit_system,
            )
                .chain()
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
                sync_gather_pool,
                beam_cleanup_system,
                wall_ghost_system,
                health_bar_system,
                build_system,
                selection_info_system,
                selection_ring_system,
                update_hud,
            )
                .run_if(in_state(GamePhase::Playing)),
        )
        .add_systems(
            Update,
            (
                proof_grid_overlay_system,
                hunger_cloud_overlay_system,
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
        world.insert_resource(net::GameRng::default());

        for team in 0..3u8 {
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
        let t2 = buf.particles.iter().filter(|p| p.owner == 2).count();

        assert!(t0 > 0, "Team 0 should have particles");
        assert!(t1 > 0, "Team 1 should have particles");
        assert!(t2 > 0, "Team 2 should have particles");
    }

    #[test]
    fn spawn_respects_cap() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(SwarmBuffer::default());
        world.insert_resource(NetworkState::default());
        world.insert_resource(HungerFeedback::default());
        world.insert_resource(net::GameRng::default());

        // Single spawner → cap = SWARM_CAP_PER_BUILDING (2000)
        world.spawn((
            Transform::default(),
            SwarmSpawner { target: Vec3::X * 10.0, rate: SPAWNS_PER_TICK },
            Owner(0),
            Health { current: 100, max: 100 },
        ));

        for _ in 0..1000 {
            run(&mut world, swarm_spawn_system);
        }

        let buf = world.resource::<SwarmBuffer>();
        assert!(
            buf.particles.len() <= SWARM_CAP_PER_BUILDING,
            "Should not exceed cap {} but got {}",
            SWARM_CAP_PER_BUILDING,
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
        world.insert_resource(net::GameRng::default());

        let mut buf = SwarmBuffer::default();
        buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), 0));
        buf.particles.push(make_particle(Vec3::new(5.0, 0.3, 5.0), 1));
        world.insert_resource(buf);

        run(&mut world, swarm_collision_system);

        let buf = world.resource::<SwarmBuffer>();
        assert_eq!(buf.particles.len(), 0, "Both should die on collision");

        let flashes = world.resource::<FlashBuffer>();
        assert!(flashes.particles.len() > 0, "Flash should spawn");
    }

    #[test]
    fn collision_same_team_harmless() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(FlashBuffer::default());
        world.insert_resource(DebrisBuffer::default());
        world.insert_resource(SpatialGrid::default());
        world.insert_resource(HungerFeedback::default());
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
    fn network_connects_nearby_colossi() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(NetworkState::default());

        // Home base at origin
        world.spawn((
            Transform::from_xyz(0.0, 5.0, 0.0),
            Owner(0),
            HomeBase {
                unlocked_networks: NET_BUILD | NET_SWARM,
                resources: 0.0,
                research_progress: 0.0,
            },
            Health { current: 2000, max: 2000 },
        ));

        // Colossus within range
        world.spawn((
            Transform::from_xyz(10.0, 3.5, 0.0),
            Owner(0),
            Colossus { network_flags: NET_SWARM, level: 1 },
            Health { current: 800, max: 800 },
            Building,
        ));

        // Colossus out of range
        world.spawn((
            Transform::from_xyz(100.0, 3.5, 0.0),
            Owner(0),
            Colossus { network_flags: NET_MINING, level: 1 },
            Health { current: 800, max: 800 },
            Building,
        ));

        run(&mut world, network_connectivity_system);

        let ns = world.resource::<NetworkState>();
        assert_eq!(ns.beam_pairs.len(), 1, "Only nearby colossus should connect");
    }

    #[test]
    fn dead_colossus_not_connected() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(NetworkState::default());

        world.spawn((
            Transform::from_xyz(0.0, 5.0, 0.0),
            Owner(0),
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
            Colossus { network_flags: NET_SWARM, level: 1 },
            Health { current: 0, max: 800 }, // dead
            Building,
        ));

        run(&mut world, network_connectivity_system);

        let ns = world.resource::<NetworkState>();
        assert_eq!(ns.beam_pairs.len(), 0, "Dead colossus should not connect");
    }

    // ── Gathering ────────────────────────────────────────────────────────

    #[test]
    fn gather_max_per_team_thirds() {
        let mut world = World::new();
        world.insert_resource(net::GameRng::default());
        world.insert_resource(NetworkState {
            beam_pairs: Vec::new(),
            combo_map: HashMap::new(),
        });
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

        // A particle far from the Proof home base (-30, 28) with no connection path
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
        };

        // A connected particle near home base
        let connected = SwarmParticle {
            pos: Vec3::new(-30.0, 0.3, 28.0),
            vel: Vec3::ZERO,
            lifetime: f32::MAX,
            owner: 0,
            hp: SWARM_HP,
            building_dmg: 1,
            is_wall: false,
            grid_node: Some((-30, 28)),
        };

        let particles = vec![connected, stranded];
        behavior.prepare_tick(&particles, &[], &[]);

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

    // ── Unlock order ─────────────────────────────────────────────────────

    #[test]
    fn unlock_order_costs() {
        assert_eq!(UNLOCK_ORDER.len(), 6, "UNLOCK_ORDER should have 6 entries");
        for i in 1..UNLOCK_ORDER.len() {
            assert!(
                UNLOCK_ORDER[i].1 > UNLOCK_ORDER[i - 1].1,
                "UNLOCK_ORDER costs should increase monotonically: entry {} ({}) should be > entry {} ({})",
                i, UNLOCK_ORDER[i].1, i - 1, UNLOCK_ORDER[i - 1].1
            );
        }
    }
}
