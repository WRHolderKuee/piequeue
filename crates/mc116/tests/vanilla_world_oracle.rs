//! Ground-truth differential tests against real Vanilla Minecraft 1.16.1 bytecode
//! output exported by `tests_diff/OracleWorldGen.java` into `tests_diff/oracle_world_1_16_1.json`.
//!
//! Run default JSON + placement/monument parity checks:
//!   cargo test -p mc116 --test vanilla_world_oracle
//!
//! Run full noise heightmap & structure generation diff checks (once modules finish wiring):
//!   cargo test -p mc116 --test vanilla_world_oracle -- --ignored --nocapture

use mc116::chunk_gen::{
    biome_temperature_at, NoiseChunkGenerator, OVERWORLD_HORIZONTAL_RES, OVERWORLD_NOISE_SIZE_Y,
    OVERWORLD_VERTICAL_RES,
};
use mc116::gen_monument::generate_ocean_monument;
use mc116::gen_portal::{plan_ruined_portal, PortalColumnSampler, PortalHeightmap, PortalType};
use mc116::structure_template::TemplateManager;
use mc116::structures::{
    buried_treasure_should_start_at, monument_should_start_at, structure_start_chunk,
    CFG_DESERT_PYRAMID, CFG_IGLOO, CFG_OCEAN_MONUMENT, CFG_RUINED_PORTAL, CFG_SHIPWRECK,
    CFG_VILLAGE,
};
use mc116::{locate_spawn, OverworldBiomeSource};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

fn load_oracle() -> Option<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests_diff")
        .join("oracle_world_1_16_1.json");
    if !path.exists() {
        eprintln!("Skipping vanilla_world_oracle: {:?} not found", path);
        return None;
    }
    let raw = std::fs::read_to_string(&path).expect("read oracle_world_1_16_1.json");
    Some(serde_json::from_str(&raw).expect("parse oracle_world_1_16_1.json"))
}

fn json_box(v: &Value) -> [i32; 6] {
    let a = v.as_array().expect("box array");
    assert_eq!(a.len(), 6);
    [
        a[0].as_i64().unwrap() as i32,
        a[1].as_i64().unwrap() as i32,
        a[2].as_i64().unwrap() as i32,
        a[3].as_i64().unwrap() as i32,
        a[4].as_i64().unwrap() as i32,
        a[5].as_i64().unwrap() as i32,
    ]
}

fn json_i32_vec(v: &Value) -> Vec<i32> {
    v.as_array()
        .expect("i32 array")
        .iter()
        .map(|x| x.as_i64().unwrap() as i32)
        .collect()
}

#[inline]
fn lerp(delta: f64, start: f64, end: f64) -> f64 {
    start + delta * (end - start)
}

#[inline]
fn lerp2(dx: f64, dy: f64, v00: f64, v10: f64, v01: f64, v11: f64) -> f64 {
    lerp(dy, lerp(dx, v00, v10), lerp(dx, v01, v11))
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn lerp3(
    dx: f64,
    dy: f64,
    dz: f64,
    v000: f64,
    v100: f64,
    v010: f64,
    v110: f64,
    v001: f64,
    v101: f64,
    v011: f64,
    v111: f64,
) -> f64 {
    lerp(
        dz,
        lerp2(dx, dy, v000, v100, v010, v110),
        lerp2(dx, dy, v001, v101, v011, v111),
    )
}

struct NoiseColumnSampler<'a> {
    gen: &'a NoiseChunkGenerator,
    biomes: &'a OverworldBiomeSource,
}

impl<'a> PortalColumnSampler for NoiseColumnSampler<'a> {
    fn get_height(&self, x: i32, z: i32, hm: PortalHeightmap) -> i32 {
        match hm {
            PortalHeightmap::WorldSurfaceWg => self.gen.world_surface_wg(x, z, self.biomes),
            PortalHeightmap::OceanFloorWg => self.gen.ocean_floor_wg(x, z, self.biomes),
        }
    }

    fn satisfies_heightmap(&self, x: i32, y: i32, z: i32, hm: PortalHeightmap) -> bool {
        if !(0..256).contains(&y) {
            return false;
        }
        let hres = OVERWORLD_HORIZONTAL_RES as i32;
        let vres = OVERWORLD_VERTICAL_RES as i32;
        let k = x.div_euclid(hres);
        let l = z.div_euclid(hres);
        let dx = x.rem_euclid(hres) as f64 / hres as f64;
        let dz = z.rem_euclid(hres) as f64 / hres as f64;
        let o = (y / vres) as usize;
        let dy = (y % vres) as f64 / vres as f64;

        let mut c00 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        let mut c01 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        let mut c10 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        let mut c11 = [0.0f64; OVERWORLD_NOISE_SIZE_Y + 1];
        self.gen.sample_noise_column(k, l, self.biomes, &mut c00);
        self.gen.sample_noise_column(k, l + 1, self.biomes, &mut c01);
        self.gen.sample_noise_column(k + 1, l, self.biomes, &mut c10);
        self.gen.sample_noise_column(k + 1, l + 1, self.biomes, &mut c11);

        let w = lerp3(
            dy,
            dx,
            dz,
            c00[o],
            c00[o + 1],
            c10[o],
            c10[o + 1],
            c01[o],
            c01[o + 1],
            c11[o],
            c11[o + 1],
        );
        match hm {
            PortalHeightmap::WorldSurfaceWg => w > 0.0 || y < self.gen.sea_level(),
            PortalHeightmap::OceanFloorWg => w > 0.0,
        }
    }
}

#[test]
fn vanilla_world_oracle_json_and_placement_parity() {
    let Some(oracle) = load_oracle() else { return };

    assert_eq!(oracle["mc_version"].as_str(), Some("1.16.1"));
    assert_eq!(
        oracle["provenance"]["mode"].as_str(),
        Some("direct_vanilla_bytecode")
    );

    let top_portals = oracle["top_spawn_near_ruined_portals"]
        .as_array()
        .expect("top_spawn_near_ruined_portals");
    let top_villages = oracle["top_spawn_near_villages"]
        .as_array()
        .expect("top_spawn_near_villages");
    assert_eq!(top_portals.len(), 5, "expected top 5 spawn-near portals");
    assert_eq!(top_villages.len(), 5, "expected top 5 spawn-near villages");

    let mut village_variants = BTreeSet::new();
    for entry in top_villages {
        let seed = entry["seed"].as_i64().unwrap();
        let biomes = OverworldBiomeSource::new(seed);
        let sp = locate_spawn(&biomes);
        assert_eq!(sp.locate_x, entry["spawn"]["x"].as_i64().unwrap() as i32);
        assert_eq!(sp.locate_z, entry["spawn"]["z"].as_i64().unwrap() as i32);
        let det = &entry["detail"];
        village_variants.insert(det["variant"].as_str().unwrap().to_string());
        assert!(det["total_pieces"].as_u64().unwrap() > 0);
    }
    for req in ["plains", "desert", "taiga", "snowy"] {
        assert!(
            village_variants.contains(req),
            "top_spawn_near_villages missing variant {req}: {village_variants:?}"
        );
    }

    for entry in top_portals {
        let seed = entry["seed"].as_i64().unwrap();
        let biomes = OverworldBiomeSource::new(seed);
        let sp = locate_spawn(&biomes);
        assert_eq!(sp.locate_x, entry["spawn"]["x"].as_i64().unwrap() as i32);
        assert_eq!(sp.locate_z, entry["spawn"]["z"].as_i64().unwrap() as i32);
        assert!(entry["dist_from_spawn"].as_f64().unwrap() <= 96.0);
        let det = &entry["detail"];
        assert!(det["template"]
            .as_str()
            .unwrap()
            .starts_with("minecraft:ruined_portal/"));
    }

    let seeds = oracle["seeds"].as_array().expect("seeds array");
    assert_eq!(seeds.len(), 10);

    let mut counts = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);

    for s in seeds {
        let seed = s["seed"].as_i64().unwrap();
        let biomes = OverworldBiomeSource::new(seed);
        let sp = locate_spawn(&biomes);
        assert_eq!(sp.locate_x, s["spawn"]["x"].as_i64().unwrap() as i32, "seed {seed} spawn.x");
        assert_eq!(sp.locate_z, s["spawn"]["z"].as_i64().unwrap() as i32, "seed {seed} spawn.z");
        assert_eq!(sp.chunk_x, s["spawn"]["chunk_x"].as_i64().unwrap() as i32, "seed {seed} spawn.cx");
        assert_eq!(sp.chunk_z, s["spawn"]["chunk_z"].as_i64().unwrap() as i32, "seed {seed} spawn.cz");
        assert_eq!(sp.biome.0, s["spawn"]["biome_id"].as_i64().unwrap() as i32, "seed {seed} spawn.biome_id");

        let st = &s["structures"];
        let region_checks = [
            ("ruined_portal", CFG_RUINED_PORTAL),
            ("village", CFG_VILLAGE),
            ("ocean_monument", CFG_OCEAN_MONUMENT),
            ("igloo", CFG_IGLOO),
            ("shipwreck", CFG_SHIPWRECK),
            ("desert_temple", CFG_DESERT_PYRAMID),
        ];
        for (name, cfg) in region_checks {
            if st[name].is_null() {
                continue;
            }
            let cx = st[name]["cx"].as_i64().unwrap() as i32;
            let cz = st[name]["cz"].as_i64().unwrap() as i32;
            let rx = cx.div_euclid(cfg.spacing);
            let rz = cz.div_euclid(cfg.spacing);
            let (got_cx, got_cz) = structure_start_chunk(
                seed,
                rx,
                rz,
                cfg.spacing,
                cfg.separation,
                cfg.salt,
                cfg.uniform,
            );
            assert_eq!(
                (got_cx, got_cz),
                (cx, cz),
                "seed {seed} {name} region ({rx},{rz}) mismatch"
            );
        }

        if !st["ruined_portal"].is_null() {
            counts.0 += 1;
        }
        if !st["village"].is_null() {
            counts.1 += 1;
            let v = &st["village"];
            let pieces = v["pieces"].as_array().unwrap();
            assert_eq!(pieces.len(), v["total_pieces"].as_u64().unwrap() as usize);
        }
        if !st["ocean_monument"].is_null() {
            counts.2 += 1;
            let m = &st["ocean_monument"];
            let cx = m["cx"].as_i64().unwrap() as i32;
            let cz = m["cz"].as_i64().unwrap() as i32;
            assert!(monument_should_start_at(&biomes, cx, cz), "seed {seed} monument should_start_at");
            let bb = json_box(&m["bounding_box"]);
            let elders = m["elder_guardians"].as_array().unwrap();
            assert_eq!(elders.len(), 3, "seed {seed} monument must have 3 elder guardians");
            for eg in elders {
                let bp = json_i32_vec(&eg["block"]);
                assert!(bp[0] >= bb[0] && bp[0] <= bb[3]);
                assert!(bp[1] >= bb[1] && bp[1] <= bb[4]);
                assert!(bp[2] >= bb[2] && bp[2] <= bb[5]);
            }
        }
        if !st["igloo"].is_null() {
            counts.3 += 1;
        }
        if !st["shipwreck"].is_null() {
            counts.4 += 1;
        }
        if !st["desert_temple"].is_null() {
            counts.5 += 1;
        }
        if !st["buried_treasure"].is_null() {
            counts.6 += 1;
            let bt = &st["buried_treasure"];
            let cx = bt["cx"].as_i64().unwrap() as i32;
            let cz = bt["cz"].as_i64().unwrap() as i32;
            assert!(buried_treasure_should_start_at(seed, cx, cz));
            assert_eq!(bt["chest_x"].as_i64().unwrap() as i32, cx * 16 + 9);
            assert_eq!(bt["chest_z"].as_i64().unwrap() as i32, cz * 16 + 9);
        }
    }

    println!(
        "ORACLE JSON OK: rp={} village={} monument={} igloo={} shipwreck={} desert_temple={} buried_treasure={}",
        counts.0, counts.1, counts.2, counts.3, counts.4, counts.5, counts.6
    );
}

#[test]
#[ignore = "Run after noise/chunk_gen integration: compares exact heightmaps to Vanilla 1.16.1 bytecode"]
fn diff_noise_heightmaps_against_vanilla_oracle() {
    let Some(oracle) = load_oracle() else { return };
    let origin_coords = json_i32_vec(&oracle["origin_height_coords"]);
    let spawn_offsets = json_i32_vec(&oracle["spawn_height_offsets"]);

    let mut total = 0usize;
    let mut exact = 0usize;
    let mut max_err = 0i32;

    for s in oracle["seeds"].as_array().unwrap() {
        let seed = s["seed"].as_i64().unwrap();
        let biomes = OverworldBiomeSource::new(seed);
        let gen = NoiseChunkGenerator::new_overworld(seed);
        let sp = locate_spawn(&biomes);
        let hm = &s["heightmaps"];

        let exp_ows = json_i32_vec(&hm["origin_world_surface_wg"]);
        let exp_oof = json_i32_vec(&hm["origin_ocean_floor_wg"]);
        let mut idx = 0;
        for &z in &origin_coords {
            for &x in &origin_coords {
                let got_ws = gen.world_surface_wg(x, z, &biomes);
                let got_of = gen.ocean_floor_wg(x, z, &biomes);
                let e1 = (got_ws - exp_ows[idx]).abs();
                let e2 = (got_of - exp_oof[idx]).abs();
                if e1 == 0 { exact += 1; }
                if e2 == 0 { exact += 1; }
                max_err = max_err.max(e1).max(e2);
                total += 2;
                idx += 1;
            }
        }

        let exp_sws = json_i32_vec(&hm["spawn_world_surface_wg"]);
        let exp_sof = json_i32_vec(&hm["spawn_ocean_floor_wg"]);
        let mut idx = 0;
        for &dz in &spawn_offsets {
            for &dx in &spawn_offsets {
                let got_ws = gen.world_surface_wg(sp.locate_x + dx, sp.locate_z + dz, &biomes);
                let got_of = gen.ocean_floor_wg(sp.locate_x + dx, sp.locate_z + dz, &biomes);
                let e1 = (got_ws - exp_sws[idx]).abs();
                let e2 = (got_of - exp_sof[idx]).abs();
                if e1 == 0 { exact += 1; }
                if e2 == 0 { exact += 1; }
                max_err = max_err.max(e1).max(e2);
                total += 2;
                idx += 1;
            }
        }
    }

    println!("HEIGHTMAP PARITY: {exact}/{total} exact (max_err={max_err})");
    assert_eq!(exact, total, "Heightmap mismatch vs Vanilla 1.16.1 bytecode (max_err={max_err})");
}

#[test]
#[ignore = "Compares OceanMonumentGenerator bounding box and 3 Elder Guardian spawn coords to Vanilla 1.16.1 bytecode"]
fn diff_ocean_monument_against_vanilla_oracle() {
    let Some(oracle) = load_oracle() else { return };
    let mut checked = 0usize;
    for s in oracle["seeds"].as_array().unwrap() {
        let m = &s["structures"]["ocean_monument"];
        if m.is_null() {
            continue;
        }
        let seed = s["seed"].as_i64().unwrap();
        let cx = m["cx"].as_i64().unwrap() as i32;
        let cz = m["cz"].as_i64().unwrap() as i32;
        let plan = generate_ocean_monument(seed, cx, cz);

        let exp_bb = json_box(&m["bounding_box"]);
        let got_bb = [
            plan.base.box_bounds.min_x,
            plan.base.box_bounds.min_y,
            plan.base.box_bounds.min_z,
            plan.base.box_bounds.max_x,
            plan.base.box_bounds.max_y,
            plan.base.box_bounds.max_z,
        ];
        assert_eq!(got_bb, exp_bb, "seed {seed} monument base BB mismatch");

        let mut exp_elders: Vec<[i32; 3]> = m["elder_guardians"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let b = json_i32_vec(&e["block"]);
                [b[0], b[1], b[2]]
            })
            .collect();
        let mut got_elders = plan.elder_guardian_spawns.to_vec();
        exp_elders.sort();
        got_elders.sort();
        assert_eq!(got_elders, exp_elders, "seed {seed} monument elder guardian spawn mismatch");
        checked += 1;
    }
    println!("MONUMENT PARITY OK: {checked} monuments matched BB & 3 exact Elder Guardian coords");
}

#[test]
#[ignore = "Requires local minecraft-1.16.1 client.jar; compares RuinedPortalFeature.Start plans to Vanilla 1.16.1 bytecode"]
fn diff_ruined_portal_against_vanilla_oracle() {
    let Some(oracle) = load_oracle() else { return };
    let jar_path = Path::new(r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar");
    let Some(mut mgr) = TemplateManager::open_jar_optional(jar_path) else {
        eprintln!("Skipping ruined portal diff: {:?} not found", jar_path);
        return;
    };

    let mut checked = 0usize;
    for s in oracle["seeds"].as_array().unwrap() {
        let rp = &s["structures"]["ruined_portal"];
        if rp.is_null() {
            continue;
        }
        let seed = s["seed"].as_i64().unwrap();
        let cx = rp["cx"].as_i64().unwrap() as i32;
        let cz = rp["cz"].as_i64().unwrap() as i32;
        let ptype = PortalType::from_name(&rp["type"].as_str().unwrap().to_ascii_lowercase()).unwrap();
        let biomes = OverworldBiomeSource::new(seed);
        let gen = NoiseChunkGenerator::new_overworld(seed);
        let sampler = NoiseColumnSampler { gen: &gen, biomes: &biomes };
        let biome = biomes.sample_biome(cx * 16 + 8, 63, cz * 16 + 8);
        let plan = plan_ruined_portal(
            seed,
            cx,
            cz,
            ptype,
            &sampler,
            |id| mgr.get_or_load(id).expect("load template").size,
            |pos| biome_temperature_at(biome, pos[0], pos[1], pos[2]),
        );

        let exp_tpl = rp["template"].as_str().unwrap().trim_start_matches("minecraft:");
        assert_eq!(plan.template_id, exp_tpl, "seed {seed} portal template mismatch");
        assert_eq!(
            plan.vertical_placement.id(),
            rp["vertical_placement"].as_str().unwrap(),
            "seed {seed} portal vertical_placement mismatch"
        );
        assert_eq!(
            plan.rotation.as_str().to_ascii_uppercase(),
            rp["rotation"].as_str().unwrap(),
            "seed {seed} portal rotation mismatch"
        );
        assert_eq!(
            plan.mirror.as_str().to_ascii_uppercase(),
            rp["mirror"].as_str().unwrap(),
            "seed {seed} portal mirror mismatch"
        );
        let exp_bb = json_box(&rp["bounding_box"]);
        let got_bb = [
            plan.bounding_box.min_x,
            plan.bounding_box.min_y,
            plan.bounding_box.min_z,
            plan.bounding_box.max_x,
            plan.bounding_box.max_y,
            plan.bounding_box.max_z,
        ];
        assert_eq!(got_bb, exp_bb, "seed {seed} portal BB mismatch");
        let props = &rp["properties"];
        assert_eq!(plan.props.cold, props["cold"].as_bool().unwrap(), "seed {seed} portal cold");
        assert_eq!(plan.props.mossiness, props["mossiness"].as_f64().unwrap() as f32, "seed {seed} portal mossiness");
        assert_eq!(plan.props.air_pocket, props["air_pocket"].as_bool().unwrap(), "seed {seed} portal air_pocket");
        assert_eq!(plan.props.overgrown, props["overgrown"].as_bool().unwrap(), "seed {seed} portal overgrown");
        assert_eq!(plan.props.vines, props["vines"].as_bool().unwrap(), "seed {seed} portal vines");
        assert_eq!(
            plan.props.replace_with_blackstone,
            props["replace_with_blackstone"].as_bool().unwrap(),
            "seed {seed} portal replace_with_blackstone"
        );
        checked += 1;
    }
    println!("RUINED PORTAL PARITY OK: {checked} portals matched Vanilla 1.16.1 bytecode");
}
