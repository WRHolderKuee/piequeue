# Horizon (`horizon-rust/horizon`) Historical Fix Benchmark (Mapped to 1.16.1)

Direct pull from `horizon-rust/horizon` closed issues/PRs (title-matched per subsystem) mapped to **Minecraft 1.16.1** equivalents.

Every item here is a real bug Horizon hit and fixed when rewriting Minecraft in Rust.


## Ruined Portal Village (1 fetched / 1 total in Horizon)

- [ ] `#9224` (Issue): Loot in ruined portal chests reappears after re-entering the world (item duplication)

## Village Fixes (30 fetched / 46 total in Horizon)

- [ ] `#25247` (Issue): Villagers never give Hero of the Village gifts in singleplayer even when trade discounts apply
- [ ] `#25279` (PR): parity(mobs): let villagers give gifts to Heroes of the Village in singleplayer
- [ ] `#22302` (Issue): Mod API: expose village membership query (LevelRef::is_village) to server mods
- [ ] `#22329` (PR): feature(mods): expose village membership query (LevelRef::is_village) to server mods
- [ ] `#21003` (PR): Village siege zombies finalize at the world origin, as vanilla's VillageSiege.trySpawn
- [ ] `#21444` (PR): perf(client,render): optimize CPU render-thread hot paths (+57% village FPS)
- [ ] `#20655` (PR): test(mobs): a raid's first wave walks to the village on the server tick (#19469)
- [ ] `#20758` (Issue): Village siege zombies roll their gear and door breaking at the siege spot's difficulty; vanilla finalizes them at the world origin
- [ ] `#20896` (Issue): A structure template entity saved without a Rotation tag, such as the desert village camel, keeps yaw 0 where vanilla turns it with the piece
- [ ] `#19469` (Issue): Raiders do not move towards villages during raids
- [ ] `#16761` (PR): Hero of the village and murder gossip need a player's killing blow
- [ ] `#20198` (PR): perf(gpu): +2.6% to +7.9% RD 16 FPS (+18.6% RD 32 village 1% low) via terrain.wgsl RGSS/vertex ALU optimization and single-gradient solid_finish
- [ ] `#17414` (PR): perf(mobs): keep the villagers' village sections in an index for the mob loop
- [ ] `#20193` (PR): perf(render): +22.6% to +37.7% stress BE FPS (+2.9% village) via single-pass block-entity prep, pre-baked shulkers, and const diffuse lights
- [ ] `#20195` (PR): perf(world): +6.0% to +10.0% FPS (+19.9% village 1% low) by keeping ChunkMap toroidal cache hot via grid_missing counter and pub mutate_chunk
- [ ] `#19843` (PR): perf(mobs): keep the villagers' village sections in an index for the mob loop
- [ ] `#17413` (Issue): Mobs that look for a village rescan every villager and its points of interest each time they ask
- [ ] `#19523` (PR): perf(render): +17.3% ocean and +8.7% village chunk meshing throughput (-25.4% max section) via mesher fast paths
- [ ] `#18435` (Issue): Parity regression: raid_village
- [ ] `#18111` (Issue): parity(raids): raid_village: Horizon's NoAI write changes live POI/claimed-position inputs
- [ ] `#14640` (PR): An invisible player does not make a golem defend the village
- [ ] `#14765` (Issue): Foxes hide from the sun inside villages and never defend the player they trust
- [ ] `#15058` (PR): Keep foxes out of the shade in villages and defending the players they trust
- [ ] `#13935` (Issue): An iron golem offers its poppy through walls, offers it in the End, defends a village over a walled-in villager, and draws its repair pitch from the wrong random
- [ ] `#12110` (PR): mobs: warden heartbeat and breeze sounds on servers, shulker lid pushes you, foxes visit villages, nautilus dries out, ravager roar hits armor stands
- [ ] `#7588` (PR): Native hooks: LevelEvent.PotentialSpawns and VillageSiegeEvent (potential_spawns, village_siege)
- [ ] `#10000` (PR): Validate loaded bed claims for raid villages
- [ ] `#9985` (Issue): Validate loaded claimed beds when identifying raid villages
- [ ] `#9932` (Issue): Advancements: a location predicate with a structure tag (`"structures": "#minecraft:village"`) never matches
- [ ] `#8923` (PR): Mobs: a zombie looking for a village reads the villagers' slots only

## Jigsaw Structure Fixes (30 fetched / 32 total in Horizon)

- [ ] `#23415` (Issue): protocol: append jigsaw priorities for <=1.20.2 set_jigsaw_block up
- [ ] `#23416` (PR): fix(protocol): append jigsaw priorities for <=1.20.2 set_jigsaw_block up (#23415)
- [ ] `#22645` (Issue): Jigsaw structures: require size and enforce the total-range limit
- [ ] `#22655` (PR): fix(worldgen): require jigsaw size and enforce total range
- [ ] `#21028` (PR): A non-op creative player's client predicts no break of a command, structure, jigsaw or test block, as vanilla's MultiPlayerGameMode.destroyBlock (#20807)
- [ ] `#17019` (PR): Move a jigsaw piece on all three axes
- [ ] `#17272` (PR): parity(worldgen): a list pool element contributes every element's jigsaw blocks
- [ ] `#16682` (Issue): The jigsaw screen defaults to replacing jigsaws and placement overwrites the joint
- [ ] `#16683` (PR): parity(jigsaw): a new jigsaw screen keeps jigsaws and placed jigsaws stay rollable
- [ ] `#14060` (PR): The jigsaw's priority boxes explain themselves on hover
- [ ] `#15150` (PR): fix: a jigsaw edited in single player is applied
- [ ] `#11631` (PR): A saved start reads the ids an old save wrote for jigsaw pieces
- [ ] `#13654` (Issue): A jigsaw loaded without joint defaults to rollable; vanilla picks it from the facing
- [ ] `#13675` (PR): A jigsaw loaded without joint takes the default its facing gives
- [ ] `#12618` (PR): Jigsaw pools: load each element's template on its first use
- [ ] `#11652` (PR): Read saved jigsaw structure starts instead of regenerating them
- [ ] `#8099` (PR): Borrow jigsaw connector strings instead of cloning them
- [ ] `#7605` (PR): A jigsaw structure's size and reach stay inside vanilla's bounds
- [ ] `#7342` (PR): port map: rest-012's jigsaw, structure block and command minecart packets exist
- [ ] `#7017` (PR): Port map: the three jigsaw and test block handlers exist
- [ ] `#4901` (PR): /place structure and /place jigsaw: spawn the entities the pieces carry
- [ ] `#4716` (PR): Jigsaw block: block entity, packets, handlers and edit screen
- [ ] `#2459` (PR): Jigsaw structures: vanilla defaults for max distance and padding
- [ ] `#2075` (PR): Structures: save jigsaw starts as StructureStart.createTag does
- [ ] `#1736` (PR): YUNG's API jigsaw draws: yung_jigsaw and yung_single_element read as written
- [ ] `#923` (PR): Carry: Better Dungeons' small Nether dungeon, as YUNG's jigsaw
- [ ] `#851` (PR): Carry: Repurposed Structures' and Moog's jigsaws keep their layout rules
- [ ] `#850` (PR): Structures: Repurposed Structures' and Moog's piece-limited jigsaw assembler
- [ ] `#840` (PR): Carry: YUNG's jigsaws and pieces with their rules
- [ ] `#839` (PR): Structures: YUNG's API's jigsaw assembler for carried structures

## Monument Temple Shipwreck (8 fetched / 8 total in Horizon)

- [ ] `#23380` (PR): extra(mods,worldgen): native mods can move the snow line and ocean monuments
- [ ] `#17313` (PR): Saved monument starts read the first saved piece that loads
- [ ] `#16153` (Issue): docs/modpacks.md still describes the YUNG conversion that 379692f355 deleted (horizon:yungsapi, horizon:disables, YUNG's pillars and monument processors)
- [ ] `#14391` (PR): Restore saved ocean monument positions and layouts
- [ ] `#8934` (Issue): Elder Guardian wander restriction sets unused extra.home instead of ai.home, allowing it to wander away from its monument room
- [ ] `#984` (PR): Carry Better Ocean Monuments' processors and YUNG's legs
- [ ] `#911` (PR): Carry: Repurposed's Nether city, Nether shipwrecks and End stronghold
- [ ] `#910` (PR): Start checks: Repurposed's Nether city, Nether shipwreck and End stronghold rules

## Block Mesh Fixes (30 fetched / 207 total in Horizon)

- [ ] `#21531` (Issue): feature(blocks,audio): jukebox playlists — a chest of discs plays them in turn
- [ ] `#20240` (PR): tooling(parity): raw trig is fenced out of simulation code, and the PR template asks for sibling paths
- [ ] `#16527` (Issue): Standalone Studio replay draws the local player seconds ahead while they stand in an open door's cell
- [ ] `#22895` (PR): fix(server): registry bonus-chest feature, function line limit, status cache, spawn log line
- [ ] `#20360` (PR): Mod API: expose the owner of an ender chest menu
- [ ] `#18934` (Issue): Mod API: name the owner of an ender chest menu on container_opened
- [ ] `#24969` (PR): fix(mobs): revalidate copper golem double-chest halves and pair live slots
- [ ] `#24968` (Issue): fix(mobs): copper golem double-chest container halves can desync mid-interaction
- [ ] `#21810` (PR): feature(mod-vocab): expose local inventory, chest armor and teleport/use sends on ClientHost
- [ ] `#24283` (PR): perf(save): skip the canonical rebuild for fresh chest/furnace encodes
- [ ] `#23984` (Issue): mod API: let an item open the player’s ender chest without a block
- [ ] `#24071` (PR): feature(mods): let items open the player’s ender chest
- [ ] `#23107` (Issue): Physical ender chest menus stay open when block entity is removed or replaced
- [ ] `#23162` (PR): bug(client): close physical ender chest menus when block entity is replaced
- [ ] `#17000` (Issue): Far terrain draws a cherry grove's separate trees as solid pink slabs
- [ ] `#21050` (PR): parity(blocks): allow spectators to open copper chests (#20833)
- [ ] `#21046` (Issue): A mount's inventory window opened before the mount got its chest keeps working, and the chest's contents are lost on its next click
- [ ] `#23176` (Issue): docs(modding): make book guard fence scanner follow nested code fences
- [ ] `#23195` (PR): fix(book): track nested code fences in modding book guards
- [ ] `#23169` (Issue): fix(menus): remote mount screens preserve supplied chest columns instead of clamping to five
- [ ] `#20861` (Issue): /place feature leaves dungeon and bonus chests empty, End spikes without crystals, and fails end_gateway_return and freeze_top_layer, where vanilla places them in full
- [ ] `#20844` (Issue): Shearing the leads off a fence knot makes no shear vibration, and an empty knot still snips and wears the shears
- [ ] `#20833` (Issue): A spectator can't open a copper chest, where vanilla opens it as it does a chest
- [ ] `#20822` (Issue): Getting out of a minecart refuses a spot with water, ignores slabs and fences, never checks headroom and never crouches, where vanilla's search does all of these
- [ ] `#20813` (Issue): Getting out of a boat ignores slabs, carpets and fences, low ceilings and the crouching pose: the rider lands inside a block or on top of the boat where vanilla sets them on the shore
- [ ] `#20667` (Issue): Wandering traders spawn beside slabs, fences and other non-full blocks where vanilla's space check refuses
- [ ] `#21870` (PR): fix(mobs): copper golems skip cat-blocked chests, statue axes by tag, composter extract event state
- [ ] `#21097` (PR): A dedicated server's --bonusChest gives a new world the spawn bonus chest
- [ ] `#21354` (Issue): port-pack carry without the oracle turns stone slabs, stairs, buttons and pressure plates into oak
- [ ] `#21357` (PR): bug(port-pack): carry a pickaxe-tagged slab, stairs, button or plate as stone

## Light Ao Fog Fixes (30 fetched / 194 total in Horizon)

- [ ] `#25603` (Issue): Mod API: water bottles in ITEM_FLUIDS fluid capability
- [ ] `#16600` (PR): parity(fluids): do not replace lava with water when spreading horizontally
- [ ] `#25625` (PR): feature(mod-api): publish the fluids.tick loop, so a mod can own each fluid tick
- [ ] `#25956` (PR): tooling(client): move native fluid tests into a sibling file
- [ ] `#25953` (Issue): tooling(client): move native fluid tests into a sibling file
- [ ] `#25937` (PR): tooling(movement): move block contact and fluid motion tests to separate files
- [ ] `#25935` (Issue): tooling(movement): move block contact and fluid motion tests to separate files
- [ ] `#24058` (Issue): perf(server): wet mobs rescan their box for fluid currents every tick
- [ ] `#23781` (Issue): perf(mobs): skip the second fluid measure in check_fall_damage when nothing changed
- [ ] `#25589` (Issue): bug(rendering): macOS OCLP non-Metal-3 AMD GPUs crash compiling 'Still fluid' with -std=metal3.2
- [ ] `#25585` (Issue): perf(world): eliminate per-call allocations in fluid spread and experimental redstone evaluator
- [ ] `#25587` (PR): perf(world): eliminate per-call allocations in fluid spread and experimental redstone evaluator
- [ ] `#24095` (PR): perf(server): fuse mob fluid currents into the height scan
- [ ] `#25225` (Issue): mod API: a fluid's, item's or block's registry name from its key
- [ ] `#24255` (Issue): perf(worldgen): hoist redundant aquifer fluid-picker and blender-empty checks in the noise stage
- [ ] `#24675` (PR): perf(worldgen): hoist redundant aquifer fluid-picker and blender-empty checks in the noise stage (#24255)
- [ ] `#25084` (PR): feature(mods): mod API: fluid_tick can write blocks and schedule ticks
- [ ] `#22620` (Issue): Mods: let mod fluids declare bucket item, flowing id and light level
- [ ] `#22669` (PR): feature(mods): let mod fluids declare bucket item, flowing id and light level
- [ ] `#24839` (PR): tooling(parity): plan reports the deep tier and the deep harness schedules real fluid ticks
- [ ] `#24745` (PR): fix(saves): intern saved fluid names on native chunk loads (#19801)
- [ ] `#22864` (Issue): Mod API: fluid clip modes in LevelRef::clip and include_fluids in EntityRef::pick
- [ ] `#22903` (PR): feature(mods): fluid clip modes in LevelRef::clip and include_fluids in EntityRef::pick
- [ ] `#24541` (PR): perf(mobs): skip the second fluid measure in check_fall_damage when nothing changed
- [ ] `#22642` (Issue): Mods: a fluid tank can't filter which fluids it takes, and its faces can't follow the block's state
- [ ] `#24489` (PR): feature(mod API): let a fluid tank accept only chosen fluids
- [ ] `#22663` (Issue): feature(mods): support arbitrary fluids with a look in BlockEntityDrawContext::fluid_box
- [ ] `#22716` (PR): feature(mods): support arbitrary fluids with a look in fluid_box
- [ ] `#24585` (PR): perf(rendering): index fluid model resolution by fluid id
- [ ] `#24569` (Issue): perf: index fluid model resolution instead of scanning registered models per look

## Camera Frustum F3 Pie (30 fetched / 242 total in Horizon)

- [ ] `#26034` (PR): simd(render): add outer-dispatched 64-box SIMD frustum culling and wire into Resident, clouds, and LOD
- [ ] `#25612` (PR): perf(client): throttle F3 debug overlay repaint from 20Hz to 10Hz
- [ ] `#15136` (Issue): Smooth lighting and camera smoothing do not read the same as in the Java client
- [ ] `#16634` (Issue): camera flickering rapidly and player freezing
- [ ] `#24180` (Issue): perf(client): scalar early-exit in Frustum entity cull queries
- [ ] `#25620` (PR): perf(client): scalar early-exit in frustum entity cull queries
- [ ] `#25314` (Issue): Shader API 0.2: pack data files, block data near the camera, a translucent surface layer, more options
- [ ] `#21495` (Issue): Classic shader packs: the temporal filter's reprojection lags behind the camera while moving
- [ ] `#21491` (PR): tooling(camera): control roll, field of view, keyframed paths and chunk streaming
- [ ] `#21490` (PR): Add view-only camera paths
- [ ] `#21489` (PR): Add camera roll and field of view control
- [ ] `#25052` (PR): perf(render): rebuild turning-camera visibility lists with reusable sort scratch
- [ ] `#21390` (Issue): Shader API 0.2: the camera's biome by pack-chosen key ([[biomes]], frame.biome_key)
- [ ] `#25154` (Issue): The spear attack indicator picks from the player instead of an attached camera
- [ ] `#25183` (PR): parity(rendering): aim the spear indicator from the attached camera
- [ ] `#24483` (PR): fix(shaders): wrap classic pack camera positions so temporal reprojection stays precise
- [ ] `#24842` (PR): perf(render): scalar early-exit in frustum entity cull queries (#24180)
- [ ] `#22650` (PR): bug(client): honour hand_animation_on_swap for held stacks, and rest hand sway under a server camera
- [ ] `#21749` (Issue): Entity disguises and per-viewer camera, profile name, score text and block entity
- [ ] `#21753` (PR): feature(mods): entity disguises and per-viewer camera, profile name, score text and block entity
- [ ] `#24610` (PR): fix(input): support vanilla rawMouseInput for grabbed camera look (#24567)
- [ ] `#23837` (Issue): perf(render,client): pack OIT depth to RG32F, incremental frustum walk, paced column streaming, and reuse armed-mob body pose
- [ ] `#21423` (PR): feature(mods): entity disguises and per-viewer camera, profile name, score text and block entity
- [ ] `#23999` (PR): parity(rendering): draw clouds at the camera-sampled dimension height
- [ ] `#23131` (Issue): Crosshair picking misses falling blocks and camera root-vehicle chain exclusion
- [ ] `#23167` (PR): fix(client): make falling blocks valid crosshair targets and exclude camera root-vehicle chain
- [ ] `#23561` (PR): fix(commands): /tp and /spreadplayers reset the host spectator camera
- [ ] `#24270` (PR): perf(client-render): test side+depth frustum planes first
- [ ] `#23924` (PR): feat(pvp): snap the camera eye height on sneak as 1.8.9 did
- [ ] `#23896` (PR): perf(render): incremental boundary-only frustum walk and insertion sort on translation

## Physics Collision Fixes (30 fetched / 227 total in Horizon)

- [ ] `#26062` (Issue): perf(spawning): the spawn loop's surface reads miss the cache on the sprint tick
- [ ] `#16720` (Issue): Another player's footsteps, swim and splash sounds are never sent
- [ ] `#16721` (PR): Forward a guest's footsteps, swim and splash sounds to the other players
- [ ] `#25940` (PR): perf(world): eliminate Arc::clone in block collision scan and vectorize aquifer 12-cell closest-4
- [ ] `#24450` (Issue): perf(client): single-pass section flags in cells_without_collision (W2-13)
- [ ] `#25333` (Issue): perf: raise the maximum sprint TPS (void-world profile, tracker)
- [ ] `#25508` (Issue): port-pack: a carried block has its template's outline and collision, not its own
- [ ] `#25509` (PR): bug(port-pack): a carried block keeps its own outline and collision shapes
- [ ] `#25353` (Issue): test(anticheat): exercise reach at hitbox faces, edges and corners
- [ ] `#25212` (PR): feature(mods): entity collision flags and fall distance reads
- [ ] `#25163` (Issue): mod API: entity collision flags and fall distance reads
- [ ] `#25207` (PR): feature(mod-api): add entity collision flags and fall distance reads (#25163)
- [ ] `#24634` (PR): perf(render): resolve particle collision in one scan, not the layered entity resolve
- [ ] `#24493` (Issue): perf(render): speed up particle collision tick (collide.rs / move_by)
- [ ] `#22736` (Issue): mod API: redstone signal and collision-shape reads on LevelHost for placement and survival
- [ ] `#22790` (PR): feat(mods): add redstone signal and collision-shape reads to LevelHost
- [ ] `#20249` (PR): Expose a native debug hitbox view and scoped replacement
- [ ] `#19981` (PR): feat(mods): move physical entities with collision-resolved SELF movement
- [ ] `#24880` (PR): feature(mod API): a block entity publishes its block's outline and collision
- [ ] `#15473` (Issue): Hitbox problem
- [ ] `#24966` (PR): fix(antidupe): prevent mod-held retirement, same-chunk entity collisions, and hooked station count inflation
- [ ] `#24855` (PR): tooling(tests): format paths as POSIX in test_mod_api_boundary collision messages
- [ ] `#18811` (Issue): mod API: collision-aware local player movement and creative flight policy
- [ ] `#22899` (PR): feat(mods): add ClientHost::move_local_player_by for collision-aware movement
- [ ] `#24604` (PR): perf(world): dedup collision shapes by table-entry pointer in Behaviours build
- [ ] `#24412` (Issue): perf(world): index collision shapes in build_with_gameplay instead of linear same_identity scan
- [ ] `#24577` (PR): perf(world): index collision shapes by fingerprint in build_with_gameplay (#24412)
- [ ] `#22390` (Issue): Mod API: read a player's last-move collision flags, supporting block, and on-position
- [ ] `#22408` (PR): feat(mods): read player last-move collision flags, supporting block, and on-position
- [ ] `#23564` (PR): fix(mobs): compare collision shapes, not bounds, for the path-recompute gate

## Surface Tree Cave Lake (30 fetched / 158 total in Horizon)

- [ ] `#25920` (PR): perf(rendering): skip mobs and block entities in sections the cave graph cannot reach
- [ ] `#25917` (Issue): perf(rendering): skip mobs and block entities in sections the cave graph cannot reach
- [ ] `#25900` (PR): refactor(worldgen): share the lattice and carver cache implementation
- [ ] `#25897` (Issue): refactor(worldgen): share the lattice and carver cache implementation
- [ ] `#25785` (Issue): Windows public-tree fixture fails before it can check an unavailable Git remote
- [ ] `#25617` (PR): tooling(ci): the public tree check works in a blob-less clone on git 2.43
- [ ] `#25491` (PR): perf(worldgen): skip cave ellipsoids beyond the target chunk
- [ ] `#24524` (Issue): perf(worldgen): cut cave-carver per-column/per-cell work (carver.rs, wave 2)
- [ ] `#25286` (PR): fix(ci): fetch a blob-less clone's missing blobs in batches in the public tree check
- [ ] `#24223` (PR): bench(worldgen): profile chunk stages, add carver and density-router benches
- [ ] `#24176` (Issue): bench(worldgen): profile chunk stages and add carver + second uncovered-cost example benches
- [ ] `#24663` (PR): perf(items): decode gameplay scalars without Value trees
- [ ] `#24794` (PR): tooling(ci): cut verify-tree Python startup by forking test modules (#24411)
- [ ] `#24411` (Issue): tooling(ci): cut verify-tree Python tail (unittest_parallel scheduling/startup)
- [ ] `#24468` (Issue): perf(worldgen): cut redundant work in tree placement (leaf pass / update_leaves)
- [ ] `#24854` (PR): tooling(tests): use sys.executable instead of bare python3 in public-tree and counterparts tests
- [ ] `#24784` (PR): fix(mods): forward cross-region player disconnects and command-tree resends
- [ ] `#24637` (PR): perf(worldgen): cache expanded feature trees in FeatureCatalog
- [ ] `#24513` (Issue): perf(worldgen): cache expanded feature trees in FeatureCatalog
- [ ] `#24444` (Issue): perf(worldgen): speed up carving-mask generation (cave/canyon, wave 2)
- [ ] `#24672` (PR): perf(worldgen): fetch sine table once per yaw/pitch pair in cave and canyon carvers (#24444)
- [ ] `#24606` (PR): perf(worldgen): trim redundant work in the tree leaf pass
- [ ] `#24475` (PR): perf(launcher): probe settings legacy key without a Value tree
- [ ] `#24385` (Issue): perf(launcher): stop re-parsing settings.json as a Value tree on every load
- [ ] `#24528` (PR): perf(launcher): parse version manifest without a Value tree
- [ ] `#24525` (Issue): perf(worldgen): cut cave-carver per-column/per-cell work (carver.rs, wave 2)
- [ ] `#24295` (PR): perf(worldgen): batch accepted carver column runs into mask word ranges
- [ ] `#24246` (Issue): perf(worldgen): speed up cave carver mask application in horizon-core
- [ ] `#17000` (Issue): Far terrain draws a cherry grove's separate trees as solid pink slabs
- [ ] `#24145` (PR): bug(rendering): a sparse tree crown no longer fills a wide far-terrain cell
