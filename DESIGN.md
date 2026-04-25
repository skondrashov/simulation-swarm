# Network Combo Design

Every pair of networks unlocked on the same faction produces a specific effect.
Adding a third network to the intersection modifies or amplifies the pair effect.
Effects are cumulative — a node in the overlap zone of 3 networks gets all 3 pair effects plus the triple bonus.

Network flags (shared across factions, different names):
| Bit | Proof | Hunger | Whisper |
|-----|-------|--------|---------|
| 0 | Building | Building | Building |
| 1 | Computation | Blueprint | Ascension |
| 2 | Drone | Hive | Field |
| 3 | Mining | Ingestion | Integration |
| 4 | Defense | Recycling | Form |
| 5 | Factory | Secretion | Rage |
| 6 | Intelligence | Perception | Gaze |

---

## THE PROOF

*A Hunger swarmling that stopped eating and started thinking. It built a computer to answer one question: what is the best use of all matter? It never found the answer, but it ran out of time to keep looking.*

**Fantasy**: A cold machine expanding a perfect grid. Every action is optimal. Every structure serves the plan. The Proof doesn't hate the Hunger — it simply needs its matter.

**Visual language**: Sharp polyhedra, edge-pulse beams, geometric grid on the game plane. Everything is angular, precise, glowing faintly along edges. Buildings are regular solids. Beams follow grid lines at right angles.

### Single Networks

| Network | Shape | Function |
|---------|-------|----------|
| **Building** | Octahedron | Extends build range. Foundation of the grid. |
| **Computation** | Irregular polyhedron | Processes data. Increases research speed. Each node is slightly different (imperfect computation). |
| **Drone** | Tetrahedron | Spawns grid drones that hold territory. Small, sharp, numerous. |
| **Mining** | Tri-ring gyroscope | Extracts mass from galaxy centers. Must be placed on resource patches. |
| **Defense** | Icosahedron (many faces = coverage) | Grid cells in range damage enemies. The grid itself becomes hostile. |
| **Factory** | Cuboctahedron (industrial, cut-corner) | Produces mobile combat units. Mechanical, truncated look. |
| **Intelligence** | Dodecahedron (pentagonal = watchful) | Reveals fog of war. Detects incoming threats. Sensory. |

### Pair Combos (21 pairs)

| Combo | Name | Effect | Visual |
|-------|------|--------|--------|
| Building + Computation | **Optimized Layout** | Buildings in overlap cost 15% less resources. Grid connections are shorter (tighter network). | Beams between buildings pulse faster. |
| Building + Drone | **Fortified Grid** | Grid drones near buildings have +2 HP. Buildings repair 1 HP/sec if drones surround them. | Drones orbiting buildings form a visible ring. |
| Building + Mining | **Efficient Extraction** | Mining nodes in build range extract 25% faster. | Mining gyroscope rings spin faster. |
| Building + Defense | **Hardened Perimeter** | Buildings in defense range gain a shield (absorbs first 100 damage). | Faint hexagonal shield overlay on building faces. |
| Building + Factory | **Assembly Line** | Factory produces units 30% faster when connected to a building node. | Conveyor-like pulse pattern on connecting beams. |
| Building + Intelligence | **Secure Network** | Buildings in intelligence range can't be targeted by enemy abilities (only direct damage). Reveals cloaked units near buildings. | Faint scanning sweep emanating from building. |
| Computation + Drone | **Coordinated Swarm** | Drones form geometric formations instead of random wandering. Move in synchronized waves with optimal spacing. +20% drone speed. | Drones snap into triangular/square patterns when moving. |
| Computation + Mining | **Calculated Extraction** | Mining income is steady (no randomness). Reveals exact resource remaining in galaxy. | Numbers/data overlay near mining node. |
| Computation + Defense | **Predictive Targeting** | Defense grid fires at predicted enemy positions. Effectively doubles defense range. | Leading indicator lines projecting from defense node toward approaching enemies. |
| Computation + Factory | **Precision Manufacturing** | Factory units gain self-repair (1 HP/2sec). Units are slower but tougher. | Factory units have visible geometric repair-drone particles orbiting them. |
| Computation + Intelligence | **Full Spectrum Analysis** | Intelligence range doubles. Reveals enemy building network types, not just positions. | Holographic data readout near intelligence node showing enemy network layout. |
| Drone + Mining | **Gathering Swarm** | Drones near mining nodes become gatherers — they fly to galaxy centers, collect mass, return. Passive income becomes active (higher throughput, but drones are exposed). | Drones carrying resources glow brighter. Stream of drones between mine and galaxy. |
| Drone + Defense | **Territorial Swarm** | Drones on defense grid cells gain +1 HP and deal +1 damage. The grid's defenders. | Drones on defense cells glow with a faint shield shimmer. |
| Drone + Factory | **Escort Protocol** | Factory units are accompanied by a personal drone escort (4 drones per unit). Escorts regenerate from nearby drone nodes. | Small drone formation flying with each factory unit. |
| Drone + Intelligence | **Scout Network** | Some drones become scouts — 2x speed, can't fight, reveal fog permanently where they travel. Scouts are visually distinct (elongated tetrahedra). | Scouts leave a fading trail of revealed area behind them. |
| Mining + Defense | **Fortified Mine** | Mining nodes gain automated turret ring. Each mining node gets 4 auto-turrets. | The mining gyroscope's square frame gains small turret protrusions at corners. |
| Mining + Factory | **Resource Converter** | Factory can spend resources directly to produce units faster (burst production). | Factory node pulses with resource-colored energy when burst-producing. |
| Mining + Intelligence | **Geological Integration** | Reveals all resource patches on the map. Mining nodes extract from all patches within range (not just the nearest). | Faint connecting lines from mining node to all nearby galaxies. |
| Defense + Factory | **Shielded Units** | Factory units within defense range gain temporary shields when produced. Shield lasts until depleted. | Units emerge from factory with visible hexagonal shield bubble. |
| Defense + Intelligence | **Early Warning** | Defense grid activates before enemies arrive — begins damaging them at 2x range when intelligence has detected them. | Warning pulse radiates outward from defense node when threats are detected. |
| Factory + Intelligence | **Smart Weapons** | Factory units prioritize high-value targets (enemy buildings over swarm). Units gain +50% damage vs buildings. | Factory units display targeting reticle toward priority targets. |

### Notable Triple Combos

| Combo | Name | Effect |
|-------|------|--------|
| Drone + Mining + Computation | **Autonomous Economy** | Drones self-organize optimal mining routes. Resource income triples. But mining drones can't fight. |
| Defense + Factory + Intelligence | **Automated Defense Grid** | Factory units patrol defense perimeter autonomously. No player control needed — the grid fights for itself. |
| Drone + Defense + Computation | **Living Grid** | Grid cells with drones become hostile terrain. Enemies take damage just entering Proof territory. Grid auto-expands toward detected threats. |
| Building + Computation + Factory | **Megastructure** | Can build a single massive Factory (3x cost, 3x output). Unique building shape — large truncated octahedron. |
| Mining + Defense + Factory | **War Economy** | Resource extraction directly fuels unit production. No storage — resources flow immediately into units. Constant stream of cheap units. |
| Computation + Intelligence + Defense | **Omniscient Grid** | Full map vision within grid territory. All enemies within grid take damage. The grid knows everything and punishes everything. |

---

## THE HUNGER

*The Hunger doesn't think. It converts. Every particle of matter it touches becomes part of the swarm. It has no plan, no goal, no memory — only the blueprint that says "make more of yourself." Billions of years of fighting the Proof have accidentally selected for something resembling tactics. The swarm stays together now. The swarm converges on threats. The swarm avoids traps. Not because it learned — because the swarmlings that didn't do those things are dead.*

**Fantasy**: An unstoppable wave of consumption. Everything the Hunger touches becomes the Hunger. Killing it feeds it. Ignoring it feeds it. The only defense is to be bigger than it — and you won't be for long.

**Visual language**: Organic lumpy spheres with animated bulge displacement. Connections are thick organic tubes with fresnel glow and traveling pulses. Everything pulsates slowly. Buildings look alive — a sphere with things moving inside it. Beams gradient between endpoint colors.

### Single Networks

| Network | Shape | Function |
|---------|-------|----------|
| **Building** | Lumpy sphere (bulge shader) | Basic structure. Extends swarm range. |
| **Blueprint** | Lumpy sphere, taller/narrower | Adaptation engine. Each enemy type killed teaches the swarm. Increases unit variety. |
| **Hive** | Lumpy sphere, wider/flatter | Spawns swarmlings. More hives = more production = higher cap. |
| **Ingestion** | Lumpy sphere with visible "mouth" (gap in bulges) | Resource extraction. The Hunger doesn't mine — it eats galaxy matter directly. |
| **Recycling** | Lumpy sphere with inward-pulling bulges | Reclaims dead matter. Any particles (friendly or enemy) that die nearby become resources. |
| **Secretion** | Lumpy sphere with outward-dripping bulges | Terrain modification. Creates organic ground effects — acid, growth medium, pheromone. |
| **Perception** | Lumpy sphere with many small fast-moving bulges | Senses prey. Reveals enemy positions. Detects resource locations. |

### Pair Combos (21 pairs)

| Combo | Name | Effect | Visual |
|-------|------|--------|--------|
| Building + Blueprint | **Adaptive Architecture** | Buildings in overlap gain +100 HP. The swarm learns how to make stronger structures. | Buildings pulse with a subtle pattern that shifts over time. |
| Building + Hive | **Spawning Grounds** | Hive production rate +50% when near a building node. Buildings become incubators. | Small swarmling particles visibly emerge from building surface. |
| Building + Ingestion | **Metabolic Hub** | Resources stored in buildings decay 0% (normally 1%/min). Perfect storage. | Building interior glows warmer. |
| Building + Recycling | **Living Foundation** | Buildings slowly regenerate HP (2/sec). Dead matter near buildings is automatically absorbed. | Faint particle stream flowing into building from nearby dead particles. |
| Building + Secretion | **Organic Expansion** | Secretion terrain spreads 2x faster near buildings. Buildings become the source of terrain growth. | Visible dripping/oozing from building base onto ground. |
| Building + Perception | **Hive Mind Relay** | Perception range shared between all buildings. One sensor covers the network. | Faint connecting web between buildings with perception. |
| Blueprint + Hive | **Evolved Swarm** | Swarmlings adapt based on enemies killed. After 50 kills vs Proof: +1 HP vs Proof drones. After 50 kills vs Whisper: field resistance. Swarmlings visually change (rougher vs Proof, translucent vs Whisper). | Swarmling render color shifts subtly based on kills. |
| Blueprint + Ingestion | **Consumption Analysis** | Eating enemy particles reveals their origin building's network type. Information through digestion. | Brief info popup when swarmlings consume enemy particles near blueprint node. |
| Blueprint + Recycling | **Resurrection Protocol** | 10% of dead friendly swarmlings respawn as slightly mutated variants (+1 HP, -10% speed). Death isn't final — it's iteration. | Dead particles briefly flash before a new (slightly larger) particle spawns at recycling node. |
| Blueprint + Secretion | **Adaptive Terrain** | Secretion terrain evolves based on what has died on it. Terrain where Proof drones died becomes anti-drone (slows mechanical units). Terrain where Whisper field was damaged becomes anti-field. | Secretion terrain color shifts based on kill history. |
| Blueprint + Perception | **Study the Prey** | Observing enemy buildings for 10 continuous seconds reveals their HP and network flags permanently. Knowledge through watching. | Target lock visual on observed enemy buildings. |
| Blueprint + Factory | **Engineered Units** | Factory units gain one random mutation per production cycle. Mutations stack across unit lifetime. Unpredictable but powerful. | Each factory unit looks slightly different (random bulge variation). |
| Hive + Ingestion | **Consumption Spawning** | Each enemy particle killed has 20% chance to immediately spawn a new swarmling. The swarm grows from combat. Snowball mechanic. | Killed enemy particles flash with faction color before new swarmling appears. |
| Hive + Recycling | **Fission** | Swarmlings that die split into 2 smaller, weaker swarmlings (1 HP each). They're weaker individually but there are more of them. | Death animation shows particle splitting into two smaller ones. |
| Hive + Secretion | **Pheromone Trails** | Swarmlings leave trails that other swarmlings follow. Reinforcements arrive 2x faster along established attack routes. Trails decay in 30 seconds. | Faint glowing line on the ground behind moving swarmlings. |
| Hive + Perception | **Swarm Awareness** | Swarmlings within perception range gain pack behavior — they attack the same target simultaneously instead of scattering. Focused damage. | Swarmlings near perception node move in tight clusters. |
| Ingestion + Recycling | **Perfect Metabolism** | 100% matter efficiency. Resource income from all sources +50%. Nothing is wasted. | Resource numbers glow brighter. |
| Ingestion + Secretion | **Acid Excretion** | Consumed matter becomes acid terrain automatically. Every ingestion node creates a growing acid zone around itself. | Visible acid pool spreading from ingestion node base. |
| Ingestion + Perception | **Hunger Sense** | Can detect resource patches across the entire map. Ingestion extraction range +50%. The Hunger smells food. | Faint lines connecting ingestion nodes to distant resource patches. |
| Recycling + Secretion | **Corpse Garden** | Dead-matter zones become growth medium. Secretion terrain grows 3x faster where things have died. Battlefields become Hunger territory. | Secretion terrain visually thicker and more vibrant near death sites. |
| Recycling + Perception | **Death Sense** | Can sense where battles are happening anywhere on the map. Swarmlings are drawn to death. | Pulsing indicators on minimap/overlay showing battle locations. |
| Secretion + Perception | **Sensory Network** | Secretion terrain acts as perception — anything touching Hunger terrain is revealed. Ground-based awareness. | Secretion terrain shimmers when enemies walk on it. |

### Notable Triple Combos

| Combo | Name | Effect |
|-------|------|--------|
| Hive + Ingestion + Recycling | **Perpetual Swarm** | Self-sustaining combat organism. Kills spawn new swarmlings, dead ones split, matter is perfectly recycled. Can fight indefinitely without resource income. |
| Blueprint + Hive + Perception | **True Swarm Intelligence** | Swarmlings share combat knowledge in real-time across the entire swarm. Adaptation is instant — the whole swarm learns from one kill. |
| Secretion + Recycling + Perception | **Living Terrain** | The ground itself hunts. Secretion terrain senses enemies (perception), damages them (secretion), and grows from their deaths (recycling). Expanding death zone. |
| Blueprint + Secretion + Ingestion | **Directed Evolution** | Terrain adapts to maximize resource extraction. Secretion creates optimized environments for consuming specific galaxy types. Mining efficiency doubles. |
| Hive + Secretion + Perception | **The Flood** | Pheromone highways + terrain sensing + mass production. Swarmlings pour along secretion-paved roads toward anything perception detects. Overwhelming coordinated assault. |
| Blueprint + Hive + Recycling | **Infinite Iteration** | Dead swarmlings respawn with accumulated mutations. Each generation is stronger than the last. Given enough time and enough deaths, creates super-swarmlings. |

---

## THE WHISPER

*They designed the universe to be a paradise. Every physical law, every particle, every force — meticulously crafted so that intelligent life would arise and live in bliss for a googol years. Then they checked on their creation. No paradise. No bliss. Just automatons fighting over matter for a hundred quintillion years. The Whisper is not angry — not yet. First they need to see. Then they will understand. Then they will feel. And then they will end it.*

**Fantasy**: An omniscient presence that grows more furious the more it sees. The field is its awareness made manifest. Where the field touches, the Whisper sees. Where it sees the Proof and Hunger, it feels rage. Rage powers destruction. The Whisper's progression is a slow burn from passive observer to wrathful god.

**Visual language**: Iridescent bubble membrane, starry interior fog, ethereal tendril descending from above. Buildings are bubble-shader shapes — each type a different silhouette within the same shimmering material. Connections are tubes of the same membrane shader. Everything shimmers, shifts color, breathes slowly. The angrier the Whisper gets, the more red/orange creeps into the iridescence.

### Single Networks

| Network | Shape | Function |
|---------|-------|----------|
| **Building** | Sphere (bubble shader) | Extends build range. |
| **Ascension** | Tall ellipsoid | Increases field potency. Each node makes the field stronger per HP. The tendril connection to the creators. |
| **Field** | Flattened dome | Pumps HP into the zone. More field nodes = bigger, tougher membrane. The field IS the Whisper's territory. |
| **Integration** | Squat cylinder | Placed on galaxies. The Whisper merges with the galaxy's fabric, anchoring itself to this universe. Without integration, the Whisper would fade. The galaxy doesn't shrink — it becomes more structured, more *designed*, as the Whisper remembers its original intent. Generates clarity (resources). |
| **Form** | Torus (ring shape) | Shapes the field boundary. Hardens the membrane. Creates physical barriers within the field. |
| **Rage** | Tall spike (cone) | Converts accumulated anger into damage. Rage is generated passively by Gaze seeing enemies. Rage nodes are the weapons. |
| **Gaze** | Tall capsule | The field becomes aware. Detects everything within its boundary. Seeing enemies generates Rage. The trigger. |

### Pair Combos (21 pairs)

| Combo | Name | Effect | Visual |
|-------|------|--------|--------|
| Building + Ascension | **Higher Foundation** | Buildings in overlap connect more strongly to the tendril. Build range extends vertically — can build on elevated positions. | Building iridescence intensifies, tendril nearby glows brighter. |
| Building + Field | **Rooted Membrane** | Field HP around buildings doesn't diffuse outward — stays concentrated. Buildings become anchors of thick field. | Denser fog and brighter membrane near buildings. |
| Building + Integration | **Anchored Construction** | Buildings in overlap cost 25% less. Being woven into the galaxy's fabric makes construction feel natural — these are the Whisper's own physics. | Building shimmers with faint galaxy-like arm patterns. |
| Building + Form | **Structured Foundation** | Buildings gain physical collision — enemy swarm particles can't pass through them. Normally they can damage buildings while passing; now they're blocked. | Building bubble shader gains a harder, more opaque edge. |
| Building + Rage | **Indignant Core** | Buildings in overlap deal passive damage to nearby enemies (1 damage/sec in small radius). The building itself is angry. | Building pulses with reddish energy at its edges. |
| Building + Gaze | **Watchful Outpost** | Buildings reveal a large area around them permanently. No fog of war near any building. | Faint expanding awareness ring from building. |
| Ascension + Field | **Elevated Field** | Field boundary reaches higher (taller membrane wall). Field HP cap +20% per ascension node. The field grows thicker and taller. | Membrane wall visibly taller near ascension nodes. |
| Ascension + Integration | **Original Intent** | Ascending while integrated into the galaxy reconnects the Whisper with its original design. Each combo of these nodes multiplies clarity income by 1.5x. Terrifying late-game scaling — but fragile, losing a node crashes the multiplier. | Beams between these nodes shimmer with galaxy-like patterns, stars flowing along them. |
| Ascension + Form | **Crystallized Field** | Parts of the field boundary become permanent — they don't shrink when HP is drained from them. Permanent walls within the field. | Sections of membrane lose iridescence and become solid/crystalline. |
| Ascension + Rage | **Divine Wrath** | Rage generation rate +100% per ascension node. The higher the connection to the creators, the more their disappointment manifests. | Tendril near ascension node flickers with angry red/orange. |
| Ascension + Gaze | **All-Seeing Eye** | Gaze range extends to the entire field, not just near gaze nodes. If the field touches it, the Whisper sees it. | Tendril tip glows with awareness. Stars in the field fog appear to be watching. |
| Field + Integration | **Woven Fabric** | Being integrated into the galaxy lets the field spread through spacetime as naturally as the Whisper intended. Field pump rate doubles. | Field boundary shimmers with deeper, more confident iridescence. Stars in fog become brighter. |
| Field + Form | **Living Wall** | Field boundary becomes solid — blocks movement for enemies. Instead of a permeable membrane, a physical barrier. Allies pass freely. | Membrane becomes more opaque, surface gains a harder look. |
| Field + Rage | **Burning Boundary** | Enemies touching the field membrane take continuous damage proportional to local field HP. The membrane itself is the weapon. | Membrane edge glows hot where enemies are near. Sparks at contact points. |
| Field + Gaze | **Omniscient Territory** | Everything inside the field is revealed. No stealth, no hiding. The field is total awareness. | Star fog inside the field brightens. Interior becomes clearly visible from outside. |
| Integration + Form | **Sculpted Reality** | The Whisper remembers how matter should behave. Form units drawn near integration nodes are 50% tougher — they're made of how physics was supposed to work. | Form units near integration nodes have cleaner, more geometric bubble shapes. |
| Integration + Rage | **Righteous Indignation** | Merging with the ruined galaxies fuels rage directly. Each integration node generates passive rage even without seeing enemies — the state of the universe alone is infuriating. | Integration nodes near rage nodes develop a faint angry red underglow. |
| Integration + Gaze | **Survey** | Integration provides the anchor, Gaze provides the sight. Together they survey the galaxy — revealing not just enemy positions but full diagnostics: network types, HP, resource counts. Understanding what went wrong. | Detailed diagnostic overlays on detected enemies, like examining a broken machine. |
| Form + Rage | **Rage Constructs** | Rage energy shapes into offensive structures — tendrils that extend from the field boundary toward nearby enemies. Short range but high damage. | Spiky protrusions grow from the membrane toward enemies. |
| Form + Gaze | **Watchtowers** | Form creates elevated observation points within the field. Vision range extends far beyond the field boundary in specific directions. | Tall crystalline spires at form nodes that project vision cones. |
| Rage + Gaze | **Focused Hatred** | Seeing enemies generates rage 3x faster. Rage attacks prioritize enemies that Gaze has been watching longest. The more the Whisper looks at something, the angrier it gets. | Gaze lock-on visual on enemies, intensifying over time. Rage damage targets them specifically. |

### Notable Triple Combos

| Combo | Name | Effect |
|-------|------|--------|
| Field + Rage + Gaze | **The Hunting Field** | The field actively damages everything it can see. Enemies inside the field are visible, slowed, and taking continuous damage. A death zone. This is the Whisper's primary offensive combo. |
| Ascension + Integration + Rage | **Judgment** | The Whisper ascends, surveys its ruined creation, and passes judgment. The tendril channels all accumulated rage into a focused vertical beam. Highest single-target damage in the game. Drains field HP rapidly. A desperate, devastating weapon. |
| Field + Form + Integration | **Remembered Paradise** | The Whisper remembers how the universe was supposed to be and shapes the field to match. Impenetrable walls made of corrected physics. Nearly impenetrable field boundary — the Whisper's ultimate defense. |
| Form + Rage + Gaze | **Seeking Wrath** | Rage constructs guided by gaze. Tendrils extend from the membrane and actively chase enemies that have been observed. The field reaches out to destroy what it hates. |
| Ascension + Field + Gaze | **Total Awareness** | The entire field is a sensor. Vision extends to everything the field touches plus a huge radius around the tendril. Near-global map awareness. |
| Field + Integration + Gaze | **The Inquisition** | The Whisper spreads its field, studies its creation, and watches everything. Enemies inside the field have all their stats visible, abilities suppressed, and movement slowed. Total understanding, total control. |
| Ascension + Rage + Gaze | **The Creators' Disappointment** | Maximum rage generation. The tendril visibly darkens. Rage accumulates faster than it can be spent. Excess rage passively damages everything the gaze can see. The Whisper stops trying to understand and just condemns. |

---

## Cross-Faction Dynamics

### Proof vs Hunger
The grid vs the swarm. The Proof's sharp geometry cuts through swarm particles efficiently, but the Hunger's numbers are overwhelming. The Proof wants to establish a defensive perimeter and expand methodically. The Hunger wants to crash against the perimeter until it breaks.

**Key matchup**: Proof Defense + Intelligence (predict and kill) vs Hunger Hive + Recycling (dying just makes more).

### Proof vs Whisper
The machine vs the god. The Proof's grid can damage the Whisper's field from the boundary, but inside the field the grid's drones take continuous damage. The Proof wants to nibble the field edges. The Whisper wants to engulf the grid.

**Key matchup**: Proof Mining + Defense (fortified extraction) vs Whisper Field + Form (impenetrable boundary). The Proof can't get in; the Whisper can't get out. Winner is determined by who scales faster.

### Hunger vs Whisper
The swarm vs the awareness. The Hunger's particles charge into the field, generating rage for the Whisper — but also dealing damage to the field HP. The Whisper wants the Hunger to enter the field (to generate rage) but not too much (or the field dies). The Hunger doesn't care about rage — it just eats.

**Key matchup**: Hunger Hive + Ingestion (raw consumption) vs Whisper Rage + Gaze (the more you see the angrier you get). The Hunger feeds the Whisper's rage engine by existing, but overwhelms the field with numbers.

### Three-way dynamic
- Proof builds slowly, defends well, scales with mining
- Hunger builds fast, fights constantly, scales with kills
- Whisper builds around awareness, punishes contact, scales with rage

The Proof wants to be left alone. The Hunger can't leave anything alone. The Whisper watches both and grows increasingly furious. A game where all three are present creates a natural arc: early expansion, mid-game first contact (generating Whisper rage), late-game escalation as the Whisper's hatred reaches critical mass.
