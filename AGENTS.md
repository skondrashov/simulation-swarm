# One Googol, A.D.

3-faction RTS built with Bevy 0.15 (Rust). Three factions (Proof, Hunger, Whisper) compete via swarm particles, network-based progression, and node placement on a shared circular map in deep space. Supports multiplayer via UDP relay server.

## Tech Stack

- **Engine**: Bevy 0.15, Rust (edition 2021)
- **Networking**: Custom UDP relay protocol (bincode + serde)
- **Relay server**: Standalone Rust binary in `relay-server/`
- **Build**: `cargo run --features dev` (dynamic linking for fast iteration)
- **Check**: `cargo check && cargo clippy`

## Architecture

```
src/
  main.rs        — App setup, plugin registration, state machine
  constants.rs   — Game tuning values (speeds, costs, pool sizes)
  types.rs       — Components, resources, events, enums
  factions/      — Per-faction behavior and visuals
    mod.rs       — FactionBehaviors trait, shared logic
    proof.rs     — Proof faction (cyan/blue, sharp geometry)
    hunger.rs    — Hunger faction (orange/red, organic forms)
    whisper.rs   — Whisper faction (purple/white, ethereal)
  systems.rs     — All ECS systems (simulation, combat, AI, rendering, UI)
  setup.rs       — Scene and entity spawning
  net.rs         — UDP networking, relay protocol, lobby UI
  menu.rs        — Main menu and scenario selection
  scenarios.rs   — Predefined map layouts
  bubble.rs      — Bubble/shield material shader
relay-server/    — Standalone relay server for multiplayer matchmaking
```

~7,200 lines across 13 source files. `systems.rs` is the largest at ~3,200 lines.

## Key Concepts

- **Swarms**: Thousands of particles simulated on flat Vecs with spatial-grid collision
- **Networks**: 7 typed graphs (Build, Research, Swarm, Mining, Military, Defense, Factory) radiating from home base via colossi
- **Colossi**: Stationary nodes that form network graphs; player places them to expand
- **Units**: 4 tiers (Spawner, Sweeper, Striker, Line Sweeper) unlocked via research
- **Multiplayer**: Room-code matchmaking through UDP relay server

## Key Files

- `SPEC.md` — Full game design specification
- `CLAUDE.md` — Points here

## Agent System

Four agents coordinate directly (no protocol file needed at this scale).

| Agent | Role File | Domain |
|-------|-----------|--------|
| orchestrator | `agents/orchestrator.md` | Coordination, priorities, architecture decisions |
| builder | `agents/builder.md` | All implementation: gameplay, networking, rendering, ECS |
| skeptic | `agents/skeptic.md` | Review, regression checking, spec compliance |
| balancer | `agents/balancer.md` | Gameplay balance: battlegrounds, metrics, tuning proposals |

## Memory

- `memory/` — Persistent context across sessions
- `memory/orchestrator.md` — Coordination learnings
- `memory/builder.md` — Implementation patterns, architecture notes
- `memory/skeptic.md` — Review findings, known risk areas
- `memory/balancer.md` — Balance state, tuning history, matchup health
