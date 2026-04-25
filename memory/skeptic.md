# Skeptic Memory

## Known Risk Areas

- `systems.rs` (now ~6,004 lines, +240 since last review) — largest file by far. Highest regression risk.
- Multiplayer sync — any new game state needs corresponding network serialization
- Particle pool limits — 30K swarm, 1K debris, 500 gather, 800 flash. Spec still says 20K/1K/4K.
- Faction symmetry — gameplay changes must apply equally across Proof, Hunger, Whisper
- **Lockstep determinism** — `game_rng` must only advance from FixedUpdate. HashMap iteration must be sorted. f32 accumulation order matters.
- Construction animation pipeline — now in FixedUpdate (fixed since 2026-04-05). Update-loop visual systems must NOT touch lockstep state.
- Whisper third of render pool (10K slots) is permanently hidden — Whisper no longer uses particles.

## Status of Prior Findings (2026-04-05)

### Resolved
1. ✓ **Construction animation in FixedUpdate** — `construction_progress_system` and `proof_grid_displacement_system` now scheduled in FixedUpdate (main.rs:188-194).
2. ✓ **Proof defense grid damage zero** — fixed via `tick_counter` Local + interval gating (systems.rs:4525-4533).
3. ✓ **Whisper field diffuse non-determinism** — keys now sorted before iterating (systems.rs:5550-5581). Total_hp also sums in sorted order.
4. ✓ **Proof grid pulse / displacement RNG** — pulse system now uses `thread_rng` (visual-only, documented at systems.rs:4794-4801). Displacement moved to FixedUpdate so `game_rng` is safe there.

### Still Outstanding
- Whisper render pool third (10K) permanently wasted (sync_render_pool, systems.rs:1598-1602).
- `f32::MAX` lifetime on Proof particles — by design.
- Net message format breaking — by design, mitigated by GAME_VERSION.
- `has_defense` returns false for Hunger — intentional asymmetry.
- Spec drift — SPEC.md still describes old pool sizes and fewer source files.
- `setup.rs` still uses `rand::thread_rng()` for galaxy visuals — visual-only, safe.

## Active Findings (2026-04-18 code-hygiene pass)

See report below for the full list. Top items:

### Build status
- `cargo check`: clean (17.6s).
- `cargo clippy`: clean of errors. 4 distinct warnings:
  - `collapsible_if` at systems.rs:1062
  - `manual_range_contains` at net.rs:841
  - `len_zero` at main.rs:457 (test code)
  - `field_reassign_with_default` at main.rs:958 (test code)
- One `// TODO` comment in net.rs:144 (state snapshot for desync correction).

### Critical hygiene flags
1. **`systems.rs` is 6,004 lines / 52 systems** — split into `systems/` module subfiles (the empty `src/systems/` dir already exists).
2. **`spawn_node` (~380 lines, systems.rs:2053-2433)** branches `if owner == 2 / == 1 / == 0` for entirely separate codepaths — the canonical place for `FactionBehaviors`-style trait dispatch.
3. **`selection_ring_system` allocates a fresh Mesh + StandardMaterial every frame for every selected entity** (systems.rs:5751-5785). Despawns + respawns → asset table grows unboundedly. Cache the handles in a Resource.
4. **`net_flag_name` is a 1-line wrapper around `net_name`** (systems.rs:19-21) — should be deleted, all 4 call sites point directly at `net_name`.
5. **`whisper_node_color` is a "legacy" wrapper around `whisper_node_style`** (constants.rs:93-97) used in 3 places. Either delete the wrapper or update callers.
6. **Whisper steerer is dead code in practice** — `swarm_spawn_system` skips owner==2 (systems.rs:287), so Whisper has zero particles, so `WhisperBehavior::steer_particle` and `particle_lifetimes` snapshot work is never exercised. Keep the trait impl for symmetry but consider gating.
7. **Empty `src/systems/` directory** sitting next to `systems.rs` — leftover from a planned split. Either commit to the split or remove the dir.
8. **`use crate::factions::SteerResult;` mid-file** at systems.rs:786 — should be hoisted to the top imports.
9. **Proof grid math duplicated** between `ProofBehavior` (factions/proof.rs:14-53) and `ProofGridTransform` (types.rs:307-402). Two parallel implementations with separate origins; `ProofGridTransform` is canonical (used by build/render/AI), `ProofBehavior` carries its own copy that defaults to identity.
10. **proof_grid_angle computed twice** in setup.rs (lines 137-155 and 376-397) — should be computed once at the top.

## Patterns to Watch
- Faction-id literals `owner == 0/1/2`, `o.0 == 2`, etc. occur 30+ times in systems.rs — many should dispatch through the FactionBehaviors trait or a faction enum, but some are appropriately scoped to faction-specific systems. Triage rather than blanket refactor.
- The `dead_code` allow attributes are scattered across types.rs and net.rs — unused fields are a smell that someone left half-implemented features in.
