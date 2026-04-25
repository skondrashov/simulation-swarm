# Steward Memory

## Codebase Scale

- `systems.rs` is now **~5,765 lines** (up from ~3,200), doubled since the agent-split session
- 6 new visual-only modules: `bubble.rs`, `galaxy.rs`, `hunger_mat.rs`, `polyhedra.rs`, `proof_edge.rs`, `space_bg.rs`
- Rebrand: working title "Clash" → **"One Googol, A.D."** (window title, lobby, Cargo name, bumped to 0.8.0)

## Coordination Notes

- Split from solo steward to steward + builder + skeptic (session of 2026-03-22)
- First real skeptic review: 2026-04-05 (see `memory/skeptic.md`)

## Session 2026-04-05 — Orchestrator Cycle 1

**Intake:** ~5,300 uncommitted insertions across 20 files + 6 new untracked source files. No prior skeptic pass had been run on this body of work.

**Skeptic findings (summary):**
- Build is green (cargo check/clippy clean, 3 style warnings only)
- **4 critical issues — all lockstep-breaking** or functionally broken:
  1. `construction_animation_system` (systems.rs:3801, Update schedule) mutates SwarmBuffer + GameRng + spawns nodes, driven by variable `time.delta_secs()` — desyncs multiplayer on every Proof/Whisper build
  2. `proof_grid_lines_system` (systems.rs:4771, Update) advances shared `game_rng` for visual pulses — drifts RNG at framerate-dependent rate, silently desyncs ALL FixedUpdate consumers
  3. `proof_grid_displacement_system` (systems.rs:4737, Update) — same class of bug
  4. `proof_defense_grid_system` (systems.rs:4515) — `(DEFENSE_GRID_DPS * dt) as i32` = `(2.0 * 0.0333) as i32` = **0**. The Proof Defense combo deals zero damage every tick. Silently disabled since the Update→FixedUpdate refactor.
- 8 warnings (Whisper field HashMap determinism, scenarios collapsed to 1, pool size drift vs spec, faction asymmetry in `has_defense`, etc.)

**Priority decision:**
1. **Fix determinism before anything else** — every lockstep multiplayer test since this work landed has been built on a false floor. Dispatching builder on the 4 criticals + whisper_field_system determinism (5th fix) as one bundle.
2. **Deferred** (next session after determinism lands):
   - Scenario restoration (skeptic warning #3, contradicts `project_campaign.md` memory)
   - SPEC.md reconciliation (pool sizes, NET_* aliases, unlock costs)
   - Render pool rebalance (Whisper's 10K dead slots)
   - Defense aura faction symmetry audit

**How to apply:** Do not approve new feature work until determinism bundle lands and is verified by skeptic. The 5.3k-line body of work is otherwise high-quality — visual modules are cleanly split, net refactor is sound, rebrand is consistent.

**Builder result (same session):** All 5 fixes landed in one pass, cargo check/clippy clean (only 3 pre-existing style warnings), 23/23 tests pass. Key judgment calls by builder that I approved post-hoc:
- Fix 1 was done by moving the whole `construction_animation_system` to FixedUpdate (renamed to `construction_progress_system`) rather than splitting into two systems. Works because `assembly_face_animation` and `whisper_rift_animation` read `construction.timer` which now advances in 1/30s steps — visually equivalent, simpler diff.
- Fix 2 kept `GameRng` in `proof_grid_displacement_system` because the RNG call feeds `p.vel` (real game state). Moved the system to FixedUpdate instead of swapping to thread_rng. Correct escalation per task instructions.
- Fix 4 uses a tick-interval pattern (1 hp every 15 ticks = 2 dps long-run) rather than changing HP type or adding fractional accumulator. Same long-run rate but bursty feel — **flag for balance review next session**.

**Unresolved for next skeptic pass:**
- Verify `construction_progress_system` FixedUpdate placement is correct w.r.t. other Phase-0 systems (builder put it `.after(apply_remote_inputs_system)`, chained with `proof_grid_displacement_system`, before `auto_connect_nodes`)
- `whisper_field_system` section 5 (node zone equalization, ~systems.rs:5595) still iterates Bevy query order — builder left it alone; double-check deterministic
- Confirm assembly face animations still look smooth at 1/30s timer steps (requires runtime check, not static)

**Still deferred to future sessions** (carried over):
1. Scenario restoration (contradicts `project_campaign.md`)
2. SPEC.md reconciliation (pool sizes, NET_* aliases, unlock costs)
3. Render pool rebalance (Whisper 10K dead slots)
4. Defense aura faction symmetry audit (`has_defense` returns false for Hunger)
5. Defense grid bursty damage — balance tuning

