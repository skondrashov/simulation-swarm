# Builder Memory

## Hygiene Pass 2026-04-18

Skeptic delivered a code-hygiene review; steward approved full scope. Executed across 9 commits:

- 42bbee4 chore: trivial cleanup — drop legacy wrappers, stale comments
- f302a23 chore: fix clippy warnings
- f73173c fix: cache selection-ring assets to stop per-frame allocation
- 4132c4d refactor: dedupe Proof grid math (ProofBehavior reads ProofGridTransform)
- fff9789 refactor: dedupe home base spawn and proof grid angle computation
- 28c19d5 refactor: extract attach_role_components from spawn_node
- 6417265 chore: prune dead_code allows and unused enum variants
- 263c763 refactor: redistribute render pool away from unused Whisper third
- 2cd847e refactor: split systems.rs into src/systems/ submodules (partial)

### Surprises / judgment calls
- DroneMode::Wall is genuinely used by swarm_wall_system; only Combat/Mining/Scout were dead. Plan said all four were unused.
- GatherParticle.owner is read in gathering_swarm_system (filter for max_per_team). Plan said it was unused; only `.hp` was actually unused.
- SwarmSpawner had a struct-level allow(dead_code) but both fields are used.
- whisper_node_color was deleted; existing call sites had to destructure 4-tuple from whisper_node_style.

### Punted from Batch 4c
The plan asked to also move per-faction visual code (Whisper/Hunger/Proof spawn_node branches) into faction modules via a `spawn_building_visuals` method on FactionBehaviors. Did NOT do this — extracted only `attach_role_components` (the role-attach helper). Batch 7's split would naturally relocate this code so the pure-DRY win is small.

### Punted from Batch 7
The full systems.rs split was reduced from 13 submodules to 4. Extracted: balance, cleanup, headless, rendering (leaf-style). Reduced mod.rs from ~6000 → ~5300 lines. Remaining work (well-bounded if/when picked up):
- input.rs: camera_input/update, swarm_control_input, player_switch, command_input, mobile_unit
- hud.rs: update_hud, build_menu_system, selection_info, selection_ring, game_result + display, field_tuner, health_bar
- swarm.rs: swarm_spawn/simulate/collision/gather_collision/wall + swarm_cap_for/swarm_rate_for
- combat.rs: clearer_attack, unit_combat, line_sweeper, beam_cleanup, proof_defense_grid, whisper_rage, death
- network.rs: auto_connect_nodes, network_connectivity, mining, track_resources, research, factory, defense_aura, gathering_swarm
- building.rs: spawn_node + attach_role_components, build_system/preview/menu, construction_progress, spawn_poly_wireframe
- ai.rs: ai_opponent_system
- faction_visuals.rs: proof_grid_*, hunger_cloud_overlay, whisper_field/fog/tendril/rift, assembly_face, galaxy_depletion, hunger_pulse, hunger_bulge, generate_uv_sphere, generate_whisper_tendril, spawn_hunger_bulge
- util.rs: ray_ground_intersect, angle_diff, bfs_grid_path

The clean approach for the next pass: per-submodule, copy code into new file, add `mod`/`pub(crate) use` to mod.rs, run `cargo check`, delete from mod.rs, re-check, commit. The two extractions of leaf modules above (rendering, balance, headless, cleanup) confirm this approach works without surprises — the only sharp edge was an orphan doc comment after deletion.

## Main Menu System (added 2026-04-05)

- **Architecture**: `src/menu.rs` replaced by `src/menu/` module (8 files, 1070 lines total)
- **State machine**: `MenuScreen` SubState of `GamePhase::Menu` with variants: Main, Skirmish, Multiplayer, HostPicking, Campaign, Tutorial, Settings, Debug
- **Module layout**: `mod.rs` (plugin + interaction system), `styles.rs` (constants + builders), `backdrop.rs` (3D scene), `main_screen.rs`, `skirmish.rs`, `multiplayer.rs`, `debug.rs`, `placeholders.rs`
- **MenuMode removed**: Old `MenuMode` resource in types.rs replaced by `MenuScreen` SubState
- **MenuUiRoot removed**: Old `MenuUiRoot` marker replaced by `ScreenUi` (per-screen) and `MenuBackdrop` (3D backdrop) markers
- **Backdrop**: Space sphere + 3 faction emblems (Proof octahedron with ProofEdgeMaterial, Hunger irregular with HungerMaterial, Whisper icosahedron with emissive StandardMaterial fallback). Camera repositioned to (0,8,20) looking at (0,2,0)
- **Whisper emblem fallback**: Used StandardMaterial instead of BubbleMaterial because BubbleMaterial requires BubbleMeshHandle resource and has many uniforms for the fog mesh
- **Button system**: Single `menu_button_interaction` system handles all buttons via `MenuAction` component. `ButtonStyle` component drives hover/press visual feedback
- **Room code generation**: Moved from old `menu_input()` to `menu_button_interaction` in `HostWithScenario` handler
- **Title animation**: `title_color_cycle` system cycles through cyan->purple->orange->cyan over 6 seconds

## Balance Testing Infrastructure (added 2026-04-05)

- **CLI mode**: `--balance <scenario> [--ticks N] [--seed N]` — runs headless, no networking, auto-starts named scenario
- **Balance metrics**: `BalanceMetrics` resource in `types.rs` with `BalanceCheckpoint` every 300 ticks
- **Three systems in `systems.rs`**:
  - `balance_auto_start` (Update) — finds scenario by name, sets SelectedScenario, seeds GameRng, transitions to Playing
  - `balance_metrics_system` (FixedUpdate) — samples swarm counts, field HP, home HP, building counts per team
  - `balance_exit_system` (FixedUpdate, after metrics) — exits with JSON on stdout at max_ticks
- **Three balance scenarios** in `scenarios.rs`: `swarm_proof_vs_hunger`, `swarm_proof_vs_whisper`, `swarm_hunger_vs_whisper`
  - All use NET_BUILD | NET_SWARM, 99999 resources, ai_enabled=false, hp=5000
  - Swarm-only: no AI building, spawners auto-spawn and auto-steer
- **Metrics reads**: SwarmBuffer (particle counts by owner), WhisperField (total_hp, cells.len()), HomeBase Health, Building count by Owner
- **Gotcha**: Proof vs Hunger spawns are asymmetric (Proof caps at 1000 with 1 spawner via PROOF_SWARM_CAP, Hunger at ~400) — balancer needs to account for this
- **Gotcha**: WhisperField needs origin set + pre-fill for field to work (setup.rs handles this when NET_SWARM is unlocked)
- **Gotcha**: InputBuffer.current_tick is u64, not u32 — metrics uses u64 throughout

## Faction System

- Three factions: Proof (cyan/blue, sharp geometry), Hunger (orange/red, organic), Whisper (purple/white, ethereal)
- Symmetric gameplay, asymmetric aesthetics — factions share the same network/unit mechanics
- Each faction has its own module in `src/factions/` implementing the `FactionBehaviors` trait
- Hunger has unique feedback system (`HungerFeedback` resource), Whisper has fog attrition, Proof has territory effects

## Networking

- Multiplayer uses UDP with a custom relay server (`relay-server/`)
- Room-code matchmaking: clients create/join rooms through relay, then all packets forwarded
- Relay mode (not direct P2P) — simplified after direct P2P proved unreliable
- Protocol: bincode-serialized messages over UDP (Hello, CreateRoom, JoinRoom, RoomList, GameData, etc.)
- Relay server address hardcoded in `net.rs`

## Architecture Notes

- `systems.rs` is the largest file at ~5,800 lines — covers simulation, combat, AI, rendering, UI
- Swarm simulation uses flat Vec buffers with spatial-grid collision for cache efficiency
- Pre-allocated render pools: 30K swarm, 1K debris, 500 gather, 800 flash particles (spec says 20K/1K/4K — drifted)
- 7 network types form typed graphs from home base via colossi (BFS connectivity)
- Fixed simulation rate at 30Hz via FixedUpdate

## Lockstep Determinism Rules (learned 2026-04-05)

The `Update` vs `FixedUpdate` split is a hard determinism boundary:

- **`FixedUpdate` is the only safe place to touch authoritative game state.** This includes: `SwarmBuffer` (particle HP/vel/pos/mode/grid_node), `WhisperField.cells`, `GameRng`, entity spawning that creates `NetworkNode`/`Building`/`Health`/`SwarmSpawner` etc., and any resource that other FixedUpdate systems read.
- **`Update` is for visuals only.** Tweens, transform interpolation for probe/assembly faces, material uniform writes, camera, UI, and spawning visual-only marker entities (`ProofGridLine`, `ProofGridPulseEntity`, `AssemblyFace`). Any RNG usage here must go through `rand::thread_rng()` — never `GameRng`.
- **`GameRng` is a tick-local consumable.** Every advancement is observed by both clients in lockstep order because FixedUpdate system order is fixed. A single `Update`-scheduled `game_rng.range(...)` silently desyncs every subsequent FixedUpdate consumer because the advance is framerate-dependent.
- **Integer damage truncation.** `(dps * dt) as i32` where `dps < SIM_HZ` is a bug — it truncates to 0 every tick. Use a `Local<u32>` tick counter and fire 1 HP every `SIM_HZ / dps` ticks instead (see `proof_defense_grid_system`). Alternatives: upgrade HP to f32, or keep a fractional accumulator. The tick-interval approach is cleanest because it preserves integer HP throughout.
- **HashMap iteration is nondeterministic.** Any f32 accumulation over `HashMap::iter()` / `::values()` desyncs because f32 + is not associative. The canonical pattern (see `swarm_collision_system:901`, `whisper_field_system:5541`) is: collect keys into a Vec, sort, then iterate in sorted order. Same rule applies to `values().sum()` — fold over sorted keys instead.

## Construction Split Pattern (learned 2026-04-05)

The `construction_animation_system` was mutating `SwarmBuffer`, `GameRng`, and spawning `NetworkNode`s from the `Update` schedule using `time.delta_secs()`. Fixed by **renaming to `construction_progress_system` and moving it whole to FixedUpdate** driven by `1.0 / SIM_HZ as f32`.

No component shape change needed — the downstream visual animation systems (`assembly_face_animation`, `whisper_rift_animation`) still run in `Update` and read `construction.timer` for smooth tweens. With `timer` now stepping at 30Hz instead of 60/144Hz, tweens look stylistically consistent with the rest of the game sim (which also runs at 30Hz). Visual entity spawning (probe mesh, trail beams, assembly face meshes) stayed in the FixedUpdate half because they're one-shot phase-transition events that behave identically at 30Hz.

Ordering in main.rs: `construction_progress_system` runs after `apply_remote_inputs_system` (which creates the `BuildingConstruction` entity on PlaceNode commands) and before `auto_connect_nodes` (so newly-Done buildings join the network topology same tick). `proof_grid_displacement_system` chains right after because `spawn_node` attaches `NeedsGridDisplacement` to new Proof buildings and that displacement mutates particle velocities — game state, must be deterministic.

## Whisper-Field Sort-Key Idiom (learned 2026-04-05)

For any f32-accumulation pass over a HashMap of game state (e.g. field cells):

```rust
let mut keys: Vec<(i32, i32)> = map.keys().copied().collect();
keys.sort();
for &key in &keys {
    let val = map.get(&key).copied().unwrap_or(0.0);
    // ... accumulate into deltas ...
}

// Apply deltas in sorted order too
let mut delta_keys: Vec<_> = deltas.keys().copied().collect();
delta_keys.sort();
for key in delta_keys {
    *map.entry(key).or_insert(0.0) += deltas[&key];
}

// Any final fold (sum, etc.) also needs sorted iteration
let total: f32 = keys.iter().map(|k| map[k]).sum();
```

Same pattern already used in `swarm_collision_system:901` for spatial grid cells.
