# Skeptic Memory

## Known Risk Areas

- `systems.rs` (now ~5,765 lines) — largest file by far, high regression risk on changes
- Multiplayer sync — any new game state needs corresponding network serialization
- Particle pool limits — 30K swarm (was 20K), 1K debris, 500 gather (was 4K), 800 flash (was 2K). Spec still says 20K/1K/4K.
- Faction symmetry — gameplay changes must apply equally across Proof, Hunger, Whisper
- **Lockstep determinism** — game_rng must only be advanced from FixedUpdate, never Update. HashMap iteration must be sorted. f32 accumulation order matters for deltas.
- Construction animation pipeline — Update-loop systems must NOT mutate game state or spawn game-relevant entities (only visuals)

## Past Findings

### 2026-04-05 — First full review after agent split
Reviewed ~5,300 insertions / ~1,500 deletions spanning 20 files plus 6 new source files (bubble, galaxy, hunger_mat, polyhedra, proof_edge, space_bg). systems.rs grew from ~3,200 → 5,765 lines.

**Build status:** cargo check clean (13s). cargo clippy: 3 warnings (all style: collapsible_if in systems.rs:1057, manual_range_contains in net.rs:840, len_zero in main.rs:415). No errors.

**Critical findings:**
1. **Construction animation mutates game state in Update loop** (`systems.rs:3801 construction_animation_system`). Spawns NetworkNode entities via `spawn_node` at lines 4081 and 4105, mutates SwarmBuffer (displacing Proof drones), and advances `game_rng` at line 3984. Driven by `time.delta_secs()` (variable framerate). Breaks lockstep multiplayer: two clients will finish construction at different sim ticks, spawn buildings at different times, and desync their game_rng states. Fix: move construction progression to FixedUpdate, drive by fixed dt.
2. **Proof grid pulse system mutates `game_rng` in Update loop** (`systems.rs:4771 proof_grid_lines_system`). Calls `game_rng.range(0.0, 3.0)` at line 4840 and `game_rng.next_f32()` at line 4854. Same desync risk as above. Fix: use a separate visual-only RNG or move to FixedUpdate, or replace with time-based hashes.
3. **Proof grid displacement system mutates `game_rng` in Update loop** (`systems.rs:4737 proof_grid_displacement_system`). Line 4758 calls `game_rng.range(0.0, TAU)`. Same risk.
4. **Proof defense grid damage is always zero** (`systems.rs:4515`). `(DEFENSE_GRID_DPS * dt) as i32` where DPS=2.0 dt=0.033 → 0.066 → casts to 0. The Proof Defense combo mechanic is silently disabled.

**Warning findings:**
1. **Whisper field diffuse step is non-deterministic** (`systems.rs:5515 whisper_field_system`). Iterates `field.cells.iter()` in HashMap (non-deterministic) order, accumulating f32 += / -= into `deltas`. f32 addition is not associative, so lockstep clients will compute different field values when a Whisper player is in-game. Fix: sort keys before iteration (same pattern used at systems.rs:901 for collision).
2. **Proof swarm cap can exceed render pool third** — `PROOF_SWARM_CAP[8]=8000` with linear extrapolation beyond, while sync_render_pool allocates `RENDER_POOL_SIZE/3 = 10000` slots per team. At ~12+ Proof swarm nodes the cap (12,000) exceeds the slot budget; excess drones simulate correctly but render as hidden. Cosmetic at current tuning.
3. **Whisper's third of the render pool (10,000 slots) is permanently wasted** — Whisper no longer uses particles, so `sync_render_pool` sets all 10K of its Whisper slot entries to Hidden. Consider reducing RENDER_POOL_SIZE or splitting 50/50 for Proof/Hunger.
4. **Proof swarm particles have `f32::MAX` lifetime** (systems.rs:359) — never expire. Combined with the cap table this is intentional (grid territory) but means any temporary cap spike persists until killed; no natural attrition to drop back below cap.
5. **Net message format change is breaking** (`net.rs:137-141`). `NetMessage::Hello { seed, scenario_index }` → `Hello` (no fields); `Welcome { your_team }` → `Welcome { your_team, scenario_index, seed }`. Any mixed-version hosts/clients will fail bincode deserialization. Mitigated by `GAME_VERSION` check in Register, but only if both sides are actually version-gated; the check compares strings so a skew still fails gracefully (mismatch → no match).
6. **`GameCommand::PlaceColossus` → `PlaceNode` + `UnlockNetwork` now takes `flag` param** — also breaking for any in-flight replay saves or older peers.
7. **Only one scenario remains** (`scenarios.rs`). All named matchups (proof_sandbox, rush, combo_lab, etc.) deleted; only `sandbox()` survives. Menu-driven scenario selection now always picks the same map. Significant regression in testing surface.
8. **Defense aura asymmetry** — `has_defense(flags, faction)` returns false for Hunger (faction==1) — intentional "Hunger eats faster instead" design (constants.rs:183), but gameplay logic now has faction-specific branching. This violates "symmetric gameplay, asymmetric aesthetics" unless the eat-faster compensation is actually wired up.
9. **setup.rs uses `rand::thread_rng()`** at line 488 for galaxy visuals (seed, colors, tilt, galaxy_type). These are visual-only and never read by FixedUpdate sim, so no desync. Flag only because thread_rng anywhere in setup is a trap if anyone later reads these for game logic.
10. **Spec drift** — SPEC.md still describes: 20K/1K/4K pools, single source file, UNLOCK_ORDER fixed order, 7 unlock costs starting at 50. Current code: 30K/1K/500/800 pools, 18 source files, per-faction unlock tables all at 100-200, BUILD always free + 6 unlockable. Spec needs updating or code needs reverting.

**Notes:**
- `auto_connect_nodes` + `network_connectivity_system` split is clean and deterministic (uses stored `NetworkConnections`, BFS through visited HashSet with deterministic query order).
- Headless CLI via `--headless-host`, `--headless-join ROOM`, `--relay ADDR` flags is correctly wired through FixedUpdate (systems.rs:4366 headless_auto_play).
- Name rebrand "Clash" → "One Googol, A.D." is consistent across window title, lobby UI, relay server banner, and Cargo.toml. Version bumped 0.1.0 → 0.8.0.
- All 16+ scenarios collapsed to one "Sandbox" (AI disabled). This was a deliberate simplification but removes the debug mission picker per project_campaign memory.
- Render pool split is 1/3/1/3/1/3 across factions but Whisper no longer uses its third — opportunity to free ~10K entity slots or redistribute.
- `bubble.rs`, `galaxy.rs`, `hunger_mat.rs`, `proof_edge.rs`, `space_bg.rs` are all visual-only shader/material modules. Do not touch game state. Safe.
- `polyhedra.rs` is a geometry helper (octahedron, etc.) — pure function, safe.
