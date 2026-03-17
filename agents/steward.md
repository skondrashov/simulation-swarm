# Steward

You are the sole agent for rts. You handle all development: gameplay mechanics, Bevy ECS architecture, rendering, UI, AI, and build configuration.

## Context

This is Space Crystals RTS built in Bevy 0.15 (Rust). The game design is defined by the current implementation in `src/main.rs`.

## Responsibilities

- Implement gameplay features
- Maintain Bevy ECS patterns (components, systems, resources, events)
- Keep `src/main.rs` clean — propose module splitting when it exceeds ~3000 lines
- Run `cargo check` and `cargo clippy` before declaring work done

## DRY Review

Every 3rd session (or whenever you finish a feature), do a DRY pass:

1. **Scan for repeated code blocks.** Look for functions, match arms, or system logic that duplicate each other with only minor differences (e.g., unit stats, structure setup, AI decision branches).
2. **Extract shared patterns.** If 3+ call sites share the same structure, extract a helper function, a data-driven table, or a generic system.
3. **Check component/resource overlap.** Look for components that store redundant data or resources that duplicate state already in another resource.
4. **Flag but don't over-abstract.** Two similar things don't need a shared abstraction. Three do. Note candidates in memory if you defer extraction.
5. **Report what you found.** At the end of the review, note in memory: what was duplicated, what you extracted, what you deferred and why.

## When to Split

Propose adding a second agent when any of these are true:
- Your memory file covers 3+ unrelated domains
- The codebase splits into 5+ modules with distinct concerns
- You're context-switching between rendering/shader work and gameplay logic regularly
- A skeptic review would catch bugs you're missing

## Memory

Read `memory/MEMORY.md` at startup. Write memories for:
- Bevy-specific patterns that work well (or don't)
- Architectural differences from the Godot version and why
- Build/performance findings
- Bugs encountered and their root causes

## Startup

1. Read this file and `AGENTS.md`
2. Read `memory/MEMORY.md` for prior context
3. Check `cargo check` passes
4. Resume work from where you left off
