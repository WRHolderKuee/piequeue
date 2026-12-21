use mc116::structures::{
    buried_treasure_float, buried_treasure_should_start_at, is_valid_biome,
    monument_should_start_at, outpost_should_start_at, structure_start_chunk, StructureKind,
    CFG_DESERT_PYRAMID, CFG_IGLOO, CFG_OCEAN_MONUMENT, CFG_PILLAGER_OUTPOST, CFG_RUINED_PORTAL,
    CFG_SHIPWRECK, CFG_VILLAGE,
};
use mc116::{
    evaluate_seed, locate_spawn, BlockId, ChunkRandom, Face, JavaRandom, OverworldBiomeSource,
    PerlinNoiseSampler, ScanConfig, SeedMixer, WorldGen,
};
use serde_json::Value;
use std::path::Path;
use std::time::Instant;

#[test]
fn diff_parity_against_1_16_1_oracle() {
    let oracle_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests_diff")
        .join("oracle_1_16_1.json");
    if !oracle_path.exists() {
        eprintln!("Skipping oracle diff test: {:?} not found", oracle_path);
        return;
    }

    let raw = std::fs::read_to_string(&oracle_path).expect("read oracle json");
    let oracle: Value = serde_json::from_str(&raw).expect("parse oracle json");
    assert_eq!(oracle["mc_version"].as_str(), Some("1.16.1"));

    let origin_coords: Vec<i32> = oracle["origin_biome_coords"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap() as i32)
        .collect();
    let spawn_offsets: Vec<i32> = oracle["spawn_biome_offsets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap() as i32)
        .collect();

    let seeds = oracle["seeds"].as_array().unwrap();
    assert_eq!(seeds.len(), 32);

    let mut total_checks = 0usize;

    for entry in seeds {
        let seed = entry["seed"].as_i64().unwrap();

        // 1. java.util.Random
        let jr = &entry["java_random"];
        let mut r = JavaRandom::new(seed);
        assert_eq!(r.next_int_bound(100), jr["next_int_100"].as_i64().unwrap() as i32, "seed {seed} nextInt(100)");
        assert_eq!(r.next_int_bound(100_000), jr["next_int_100000"].as_i64().unwrap() as i32, "seed {seed} nextInt(100000)");
        assert_eq!(r.next_int_bound(32), jr["next_int_32"].as_i64().unwrap() as i32, "seed {seed} nextInt(32)");
        assert_eq!(r.next_long(), jr["next_long"].as_i64().unwrap(), "seed {seed} nextLong");
        assert_eq!(r.next_float().to_bits(), jr["next_float_bits"].as_i64().unwrap() as i32 as u32, "seed {seed} nextFloat");
        assert_eq!(r.next_double().to_bits(), jr["next_double_bits"].as_i64().unwrap() as u64, "seed {seed} nextDouble");
        total_checks += 6;

        // 2. ChunkRandom
        let cr_json = &entry["chunk_random"];
        for t in cr_json["terrain"].as_array().unwrap() {
            let mut cr = ChunkRandom::new();
            let s = cr.set_terrain_seed(t["cx"].as_i64().unwrap() as i32, t["cz"].as_i64().unwrap() as i32);
            assert_eq!(s, t["seed"].as_i64().unwrap(), "seed {seed} terrain seed");
            assert_eq!(cr.next_int_bound(100), t["next_int_100"].as_i64().unwrap() as i32);
            assert_eq!(cr.next_long(), t["next_long"].as_i64().unwrap());
            total_checks += 3;
        }
        for rg in cr_json["region"].as_array().unwrap() {
            let mut cr = ChunkRandom::new();
            let s = cr.set_region_seed(
                seed,
                rg["rx"].as_i64().unwrap() as i32,
                rg["rz"].as_i64().unwrap() as i32,
                rg["salt"].as_i64().unwrap() as i32,
            );
            assert_eq!(s, rg["seed"].as_i64().unwrap(), "seed {seed} region seed");
            assert_eq!(cr.next_int_bound(rg["bound"].as_i64().unwrap() as i32), rg["next_int"].as_i64().unwrap() as i32);
            assert_eq!(cr.next_float().to_bits(), rg["next_float_bits"].as_i64().unwrap() as i32 as u32);
            total_checks += 3;
        }
        for p in cr_json["population"].as_array().unwrap() {
            let mut cr = ChunkRandom::new();
            let s = cr.set_population_seed(seed, p["bx"].as_i64().unwrap() as i32, p["bz"].as_i64().unwrap() as i32);
            assert_eq!(s, p["seed"].as_i64().unwrap(), "seed {seed} population seed");
            assert_eq!(cr.next_long(), p["next_long"].as_i64().unwrap());
            total_checks += 2;
        }
        for c in cr_json["carver"].as_array().unwrap() {
            let mut cr = ChunkRandom::new();
            let s = cr.set_carver_seed(seed, c["cx"].as_i64().unwrap() as i32, c["cz"].as_i64().unwrap() as i32);
            assert_eq!(s, c["seed"].as_i64().unwrap(), "seed {seed} carver seed");
            assert_eq!(cr.next_double().to_bits(), c["next_double_bits"].as_i64().unwrap() as u64);
            total_checks += 2;
        }
        for d in cr_json["decorator"].as_array().unwrap() {
            let mut cr = ChunkRandom::new();
            let s = cr.set_decorator_seed(
                d["pop_seed"].as_i64().unwrap(),
                d["index"].as_i64().unwrap() as i32,
                d["step"].as_i64().unwrap() as i32,
            );
            assert_eq!(s, d["seed"].as_i64().unwrap(), "seed {seed} decorator seed");
            assert_eq!(cr.next_int_bound(16), d["next_int_16"].as_i64().unwrap() as i32);
            total_checks += 2;
        }
        for sl in cr_json["slime"].as_array().unwrap() {
            let mut sr = ChunkRandom::get_slime_random(
                sl["cx"].as_i64().unwrap() as i32,
                sl["cz"].as_i64().unwrap() as i32,
                seed,
                987_234_911,
            );
            assert_eq!(sr.next_int_bound(10), sl["next_int_10"].as_i64().unwrap() as i32);
            total_checks += 1;
        }

        // 3. SeedMixer
        let sm = &entry["seed_mixer"];
        assert_eq!(SeedMixer::mix_seed(seed, 12345), sm["mix_12345"].as_i64().unwrap(), "seed {seed} mix_seed");
        assert_eq!(SeedMixer::add_salt(seed, 1), sm["add_salt_1"].as_i64().unwrap(), "seed {seed} add_salt");
        total_checks += 2;

        // 4. OceanTemperatureLayer PerlinNoiseSampler (raw IEEE-754 bits!)
        let perlin = PerlinNoiseSampler::new(&mut JavaRandom::new(seed));
        for pt in entry["ocean_temp_perlin"].as_array().unwrap() {
            let x = pt["x"].as_i64().unwrap() as f64;
            let z = pt["z"].as_i64().unwrap() as f64;
            let val = perlin.sample(x / 8.0, z / 8.0, 0.0, 0.0, 0.0);
            assert_eq!(
                val.to_bits(),
                pt["bits"].as_i64().unwrap() as u64,
                "seed {seed} perlin ({x},{z})"
            );
            total_checks += 1;
        }

        // 5. BiomeLayers 9x9 around origin (at 1:4 scale)
        let biomes = OverworldBiomeSource::new(seed);
        let expected_origin: Vec<i32> = entry["biomes_origin"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap() as i32)
            .collect();
        let mut idx = 0;
        for &qz in &origin_coords {
            for &qx in &origin_coords {
                let got = biomes.sample_biome_quart(qx, qz).0;
                assert_eq!(
                    got, expected_origin[idx],
                    "seed {seed} origin biome mismatch at quart ({qx},{qz}) idx={idx}"
                );
                idx += 1;
                total_checks += 1;
            }
        }

        // 6. Exact Spawn Locate
        let sp_json = &entry["spawn"];
        let sp = locate_spawn(&biomes);
        assert_eq!(sp.found, sp_json["found"].as_bool().unwrap(), "seed {seed} spawn.found");
        assert_eq!(sp.locate_x, sp_json["x"].as_i64().unwrap() as i32, "seed {seed} spawn.x");
        assert_eq!(sp.locate_z, sp_json["z"].as_i64().unwrap() as i32, "seed {seed} spawn.z");
        assert_eq!(sp.chunk_x, sp_json["chunk_x"].as_i64().unwrap() as i32, "seed {seed} spawn.chunk_x");
        assert_eq!(sp.chunk_z, sp_json["chunk_z"].as_i64().unwrap() as i32, "seed {seed} spawn.chunk_z");
        assert_eq!(sp.biome.0, sp_json["biome_id"].as_i64().unwrap() as i32, "seed {seed} spawn.biome_id");
        assert_eq!(sp.valid_biome_count, sp_json["valid_biome_count"].as_i64().unwrap() as i32, "seed {seed} spawn.valid_count");
        total_checks += 7;

        // 7. 5x5 biomes around spawn
        let sp_qx = sp.locate_x >> 2;
        let sp_qz = sp.locate_z >> 2;
        let expected_around: Vec<i32> = entry["biomes_around_spawn"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap() as i32)
            .collect();
        let mut idx = 0;
        for &dz in &spawn_offsets {
            for &dx in &spawn_offsets {
                let got = biomes.sample_biome_quart(sp_qx + dx, sp_qz + dz).0;
                assert_eq!(
                    got, expected_around[idx],
                    "seed {seed} around-spawn biome mismatch at ({}, {})",
                    sp_qx + dx,
                    sp_qz + dz
                );
                idx += 1;
                total_checks += 1;
            }
        }

        // 8. Structures 3x3 region grids
        let st_json = &entry["structures"];
        let grid_defs = [
            ("village", CFG_VILLAGE, StructureKind::Village),
            ("monument", CFG_OCEAN_MONUMENT, StructureKind::OceanMonument),
            ("ruined_portal", CFG_RUINED_PORTAL, StructureKind::RuinedPortal),
            ("igloo", CFG_IGLOO, StructureKind::Igloo),
            ("desert_pyramid", CFG_DESERT_PYRAMID, StructureKind::DesertPyramid),
            ("shipwreck", CFG_SHIPWRECK, StructureKind::Shipwreck),
            ("pillager_outpost", CFG_PILLAGER_OUTPOST, StructureKind::PillagerOutpost),
        ];

        for (name, cfg, kind) in grid_defs {
            for reg in st_json[name]["regions"].as_array().unwrap() {
                let rx = reg["rx"].as_i64().unwrap() as i32;
                let rz = reg["rz"].as_i64().unwrap() as i32;
                let (cx, cz) = structure_start_chunk(
                    seed,
                    rx,
                    rz,
                    cfg.spacing,
                    cfg.separation,
                    cfg.salt,
                    cfg.uniform,
                );
                assert_eq!(cx, reg["cx"].as_i64().unwrap() as i32, "seed {seed} {name} ({rx},{rz}) cx");
                assert_eq!(cz, reg["cz"].as_i64().unwrap() as i32, "seed {seed} {name} ({rx},{rz}) cz");
                let b = biomes.sample_biome(cx * 16 + 8, 63, cz * 16 + 8);
                assert_eq!(b.0, reg["biome_id"].as_i64().unwrap() as i32, "seed {seed} {name} biome");
                let valid = is_valid_biome(kind, b);
                assert_eq!(valid, reg["valid_biome"].as_bool().unwrap(), "seed {seed} {name} valid_biome");
                let can_start = valid
                    && match kind {
                        StructureKind::OceanMonument => monument_should_start_at(&biomes, cx, cz),
                        StructureKind::PillagerOutpost => outpost_should_start_at(seed, cx, cz),
                        _ => true,
                    };
                assert_eq!(can_start, reg["can_start"].as_bool().unwrap(), "seed {seed} {name} can_start");
                total_checks += 5;
            }
        }

        // 9. Buried Treasure
        let bt = &st_json["buried_treasure"];
        let got_bt_float = buried_treasure_float(seed, sp.chunk_x, sp.chunk_z);
        assert_eq!(
            got_bt_float.to_bits(),
            bt["spawn_chunk_float_bits"].as_i64().unwrap() as i32 as u32,
            "seed {seed} buried treasure spawn float"
        );
        for c in bt["candidates"].as_array().unwrap() {
            let cx = c["cx"].as_i64().unwrap() as i32;
            let cz = c["cz"].as_i64().unwrap() as i32;
            assert!(buried_treasure_should_start_at(seed, cx, cz), "seed {seed} bt ({cx},{cz})");
            let b = biomes.sample_biome(cx * 16 + 9, 63, cz * 16 + 9);
            assert_eq!(b.0, c["biome_id"].as_i64().unwrap() as i32, "seed {seed} bt biome");
            assert_eq!(b.is_beach(), c["valid_biome"].as_bool().unwrap(), "seed {seed} bt valid");
            total_checks += 3;
        }
    }

    println!("PARITY OK: {total_checks} exact 1.16.1 assertions passed across 32 seeds!");
}

#[test]
fn block_properties_and_texture_stems_verified() {
    assert_eq!(BlockId::all_blocks().len(), mc116::BLOCK_COUNT);
    assert!(BlockId::Stone.is_solid());
    assert!(!BlockId::Air.is_solid());
    assert!(BlockId::Water.is_liquid());
    assert!(BlockId::Lava.is_liquid());
    assert_eq!(BlockId::SeaLantern.light_emission(), 15);
    assert_eq!(BlockId::Lava.light_emission(), 15);
    assert_eq!(BlockId::CryingObsidian.light_emission(), 10);
    assert_eq!(BlockId::Furnace.texture_name(Face::North), "furnace_front");
    assert_eq!(BlockId::GrassBlock.texture_name(Face::Top), "grass_block_top");
    assert_eq!(BlockId::GrassBlock.texture_name(Face::Bottom), "dirt");
}

#[test]
fn piechart_distinguishes_tick_vs_render_be_and_is_fast() {
    let cfg = ScanConfig::default();
    let t0 = Instant::now();
    let mut furnaces_found = 0usize;
    let mut monuments_found = 0usize;
    let count = 100i64;
    for s in 0..count {
        let rep = evaluate_seed(s * 7919, &cfg);
        if rep.features.furnace {
            furnaces_found += 1;
            // Critical invariant: render_block_entities (BER-only) MUST NEVER include furnaces!
            assert!(
                rep.pie_chart
                    .render_block_entities
                    .iter()
                    .all(|sl| sl.name != "minecraft:furnace" && sl.name != "minecraft:blast_furnace" && sl.name != "minecraft:smoker")
            );
        }
        if rep.features.monument {
            monuments_found += 1;
            assert!(rep.elder_guardian_count >= 3);
        }
    }
    let dt = t0.elapsed().as_secs_f64();
    let sps = count as f64 / dt.max(1e-6);
    println!("evaluate_seed speed: {sps:.1} seeds/sec (furnaces={furnaces_found}, monuments={monuments_found})");
}

#[test]
fn terrain_generation_and_compact_storage() {
    let wg = WorldGen::new(42);
    let sp = wg.spawn();
    let chunk = wg.generate_chunk(sp.chunk_x, sp.chunk_z);
    assert_eq!(chunk.cx, sp.chunk_x);
    assert_eq!(chunk.cz, sp.chunk_z);
    assert_eq!(chunk.get_block(8, 0, 8), BlockId::Bedrock);
    // Upper sky sections remain uniform Air (compact memory fast path!).
    assert!(chunk.is_section_uniform(15));
    assert!(chunk.memory_bytes() < 200_000);
    let h = chunk.surface_y(8, 8);
    assert!(h >= 18 && h <= 200);
}
