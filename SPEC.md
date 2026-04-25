# One Googol, A.D.

## Spec

### Game Name
**One Googol, A.D.**

### Factions
Three factions with distinct visual identities:
- **The Proof** — Sharp geometry (cubes, cones, prisms). Cyan/blue palette.
- **The Hunger** — Organic forms (spheres, blobs). Orange/red palette.
- **The Whisper** — Ethereal points, high bloom, alpha-blended. Purple/white palette.

Factions reuse the same network flag system. Faction identity comes from `Owner`, not from different mechanics (symmetric gameplay, asymmetric aesthetics).

### Entity Categories

Four distinct entity types:

1. **Swarms** — cheap, numerous, auto-spawned by buildings/units at high rate (~90/sec per spawner). Move toward nearest enemy base/units. Actively steer into nearby enemy swarm particles (highest priority), then toward enemy buildings. Particles have HP (default 3) so opposing streams form visible front-line walls. Rendered as tiny instanced meshes. Simulation uses flat Vec buffer for cache efficiency.
2. **Normal Units** — standard individual military units produced by Factory colossi:
   - **Swarm Spawner** (T1) — mobile sphere, generates swarm particles
   - **Sweeper** (T2) — mobile torus, arc-sweep attack clears enemy swarm particles
   - **Striker** (T3) — mobile cone, ranged beam attack vs units/buildings
   - **Line Sweeper** (T4) — mobile capsule, connects to nearby same-team Line Sweepers with a beam that kills swarm particles crossing it. Has swarm shield
3. **Colossi** — large flat cylinders, stationary. Primary way to build networks. Each colossus is a node in a network type. Player places them during gameplay.
4. **Buildings** — static structures. Home base is the root of all networks.

### Networks

Networks are the core progression system. Each network is a typed graph of colossi radiating out from the home base.

#### Network Types (7 total, bitmask flags)

- **Build** (1<<0) — enables construction. Home base starts with this.
- **Research** (1<<1) — auto-researches when built. Each node increases research speed. Research progress unlocks factory unit tiers.
- **Military** (1<<2) — colossi with this flag get auto-turrets.
- **Swarm** (1<<3) — colossi with this flag spawn swarm particles. Home base gets SwarmSpawner when unlocked.
- **Mining** (1<<4) — colossi near resource patches extract resources. Combined with Swarm, spawns gathering particles.
- **Defense** (1<<5) — aura grants shields to nearby friendly units.
- **Factory** (1<<6) — periodically produces combat units. Unit type depends on research progress (tech tiers).

#### Progression

1. Game start: home base exists with **Build** network only, 500 starting resources
2. Player selects home base and presses **U** to unlock the next network type (costs resources, fixed order: Research → Swarm → Mining → Military → Defense → Factory)
3. Player presses **B** to enter build mode, selects network type with number keys 1-7, clicks to place colossus within network connection range (20 units from existing building)
4. Colossi cost 200 resources each
5. Colossi are connected via BFS from home base; connected colossi get effective flags (union of overlapping neighbors within 15 units)
6. Network beams visually connect linked colossi

#### Network Unlock Costs
| Order | Type | Cost |
|-------|------|------|
| Start | Build | Free |
| 1 | Research | 50 |
| 2 | Swarm | 100 |
| 3 | Mining | 150 |
| 4 | Military | 200 |
| 5 | Defense | 250 |
| 6 | Factory | 300 |

#### Factory Tech Tiers (gated by research_progress)
| Tier | Research Required | Unit Unlocked |
|------|------------------|---------------|
| T1 | 50 | Spawner |
| T2 | 150 | Sweeper |
| T3 | 300 | Striker |
| T4 | 500 | Line Sweeper |

### Home Base
- Root node of all networks
- Starts with Build network enabled
- Unlocks additional network types via resource spending (U key)
- If destroyed, game over
- Gets SwarmSpawner when Swarm network is unlocked
- Flat geometry (cuboid for Proof, cylinder for Hunger) sitting on ground

### Controls
- **WASD/Arrows** — Pan camera
- **Scroll** — Zoom
- **Left-click** — Select unit/building
- **Right-click** — Move selected mobile units
- **F** — Toggle wall drawing mode
- **U** — Unlock next network type (home base selected)
- **B** — Toggle build mode (home base selected)
- **1-7** — Select colossus network type (build mode)
- **Esc** — Cancel build mode
- **F1/F2** — Switch active player (hot-seat debug)

### Technical
- Single file: `src/main.rs`
- Bevy 0.15 with dynamic linking
- Simulation at 30Hz (FixedUpdate), rendering unlimited
- Swarm particles: flat Vec buffer, spatial grid collision
- Render pools: pre-allocated entity pools split into thirds per faction
- 20K swarm render pool, 1K debris pool, 4K gather pool
