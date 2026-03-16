# rts-bevy

Space Crystals RTS ported to Bevy 0.15 (Rust). A parallel implementation of the Godot 4.6 version at `~/projects/rts`, exploring ECS-native architecture for the same game design.

## Architecture

- **Engine**: Bevy 0.15 with dynamic linking for fast iteration
- **Structure**: Single-file implementation (`src/main.rs`, ~2000 lines)
- **Simulation**: 16 FPS fixed update matching the Godot version
- **Rendering**: 3D with neon-glow Bloom effect
- **Map**: 48x48 grid, 2.0 units per tile

## Relationship to rts (Godot)

Same game design (`~/projects/rts/design.md` is the source of truth). The Bevy version explores what changes when the engine is ECS-native vs. the Godot version's simulation-layer-over-scene-tree approach. Stats, unit types, and mechanics should match.

## Current State

- 6 unit types (Peacekeeper, HeavyTrooper, Engineer, Glider, Tank, Colossus)
- Structures (DC, Barracks, Power Plant)
- Combat system with 4-phase attack cycle
- Production queues, AI opponent, box selection, HUD
- Single-file — no module splitting yet

## Agent System

Single steward agent. Will propose role splits when the codebase grows beyond one file or multiple development domains emerge.

### Agents

| Agent | Role File | Domain |
|-------|-----------|--------|
| steward | `agents/steward.md` | All development: gameplay, rendering, ECS architecture, build system |

### Memory

- `memory/` — Persistent context across sessions
- `memory/MEMORY.md` — Index of memory files
