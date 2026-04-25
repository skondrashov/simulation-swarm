# Balancer Memory

## Current State (2026-04-07)

First session. Infrastructure being built by builder:
- 3 swarm-only battlegrounds (Proof vs Hunger, Proof vs Whisper, Hunger vs Whisper)
- `--balance <scenario> --ticks N --seed S` CLI mode
- Metrics collection system (BalanceMetrics resource, 300-tick interval)
- Characterization test harness

## Faction Balance Tables (reference — source of truth is constants.rs)

Proof: 2 particles/tick at 1 node, cap 1000. HP 3. Grid territory.
Hunger: 1 particle/tick at 1 node, cap 400. HP 3. Kill bonus: +1x per 50 kills/tick, max 3x. Dense local.
Whisper: No particles. Field pump 6.7 hp/s at 1 node, cap 200.0. Diffuse 0.15/s.

Damage matrix (deal_swarm, deal_field, take_swarm, take_field):
- Proof: [1, 1, 1, 1]
- Hunger: [1, 1, 1, 1]
- Whisper: [0, 0, 1, 1] — field takes damage but doesn't deal particle damage

## Known Questions

- Is swarm-only matchup balanced? No data yet — first runs will establish baseline.
- Whisper deals 0 swarm damage — is the field supposed to damage particles? Check spec.
- Hunger's kill-rate bonus (consume-and-grow) may dominate once it reaches the Proof/Whisper front — watch for snowball.
