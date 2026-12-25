//! Complete Vanilla Minecraft 1.16.1 Overworld Village Jigsaw pool tables for ALL 5 variants:
//! - `Plains` (`PlainsVillageData.java`)
//! - `Desert` (`DesertVillageData.java`)
//! - `Savanna` (`SavannaVillageData.java`)
//! - `Snowy` (`SnowyVillageData.java`)
//! - `Taiga` (`TaigaVillageData.java`)
//! - Plus shared `village/common/*` pools.
//!
//! Every template ID and weight matches the mapped 1.16.1 Java source 1:1.
//! Zero Mojang `.nbt` files are stored in this repo — template IDs are resolved at runtime
//! from the user's `client.jar`.

use crate::jigsaw::{
    generate_jigsaw, JigsawTemplateSource, PlacedJigsawPiece, PoolElement, ProcessorSet,
    Projection, StructurePool, StructurePoolRegistry,
};
use crate::rng::JavaRandom;
use crate::structures::VillageVariant;
use std::sync::OnceLock;

/// Vanilla 1.16.1 `VillageFeature` default config `size` (max Jigsaw depth).
pub const VILLAGE_MAX_SIZE: usize = 6;

#[inline]
fn legacy(id: &str, proc_set: ProcessorSet) -> PoolElement {
    PoolElement::LegacySingle {
        template_id: id.to_string(),
        processor_set: proc_set,
        projection: Projection::Rigid,
    }
}

#[inline]
fn feature(id: &str) -> PoolElement {
    PoolElement::Feature {
        feature_id: id.to_string(),
        projection: Projection::Rigid,
    }
}

/// Start pool ID for a `VillageVariant`.
pub const fn start_pool_for_variant(variant: VillageVariant) -> &'static str {
    match variant {
        VillageVariant::Plains => "village/plains/town_centers",
        VillageVariant::Desert => "village/desert/town_centers",
        VillageVariant::Savanna => "village/savanna/town_centers",
        VillageVariant::Snowy => "village/snowy/town_centers",
        VillageVariant::Taiga => "village/taiga/town_centers",
    }
}

/// Build a `StructurePoolRegistry` containing ALL Vanilla 1.16.1 village pools.
pub fn build_all_village_pools() -> StructurePoolRegistry {
    let mut reg = StructurePoolRegistry::new();
    register_common_pools(&mut reg);
    register_plains_pools(&mut reg);
    register_desert_pools(&mut reg);
    register_savanna_pools(&mut reg);
    register_snowy_pools(&mut reg);
    register_taiga_pools(&mut reg);
    reg
}

fn cached_village_pools() -> &'static StructurePoolRegistry {
    static POOLS: OnceLock<StructurePoolRegistry> = OnceLock::new();
    POOLS.get_or_init(build_all_village_pools)
}

/// Generate a complete Vanilla 1.16.1 village piece layout using exact Jigsaw pool assembly.
///
/// - `chunk_x`, `chunk_z`: structure start chunk coordinates
/// - `rng`: structure start `ChunkRandom` (seeded via `set_carver_seed(world_seed, chunk_x, chunk_z)`)
pub fn generate_village_pieces<H>(
    variant: VillageVariant,
    chunk_x: i32,
    chunk_z: i32,
    rng: &mut JavaRandom,
    templates: &mut dyn JigsawTemplateSource,
    height_fn: H,
) -> Vec<PlacedJigsawPiece>
where
    H: FnMut(i32, i32) -> i32,
{
    let mut reg = cached_village_pools().clone();
    generate_jigsaw(
        &mut reg,
        templates,
        start_pool_for_variant(variant),
        VILLAGE_MAX_SIZE,
        [chunk_x * 16, 0, chunk_z * 16],
        rng,
        true,
        true,
        height_fn,
    )
}

/// Return true if a placed village piece list represents a zombie village.
pub fn is_zombie_village(pieces: &[PlacedJigsawPiece]) -> bool {
    pieces
        .first()
        .is_some_and(|p| p.template_id.contains("/zombie/"))
}

fn register_common_pools(reg: &mut StructurePoolRegistry) {
    let n = ProcessorSet::None;
    reg.register(StructurePool::new(
        "village/common/animals",
        "empty",
        vec![
            (legacy("village/common/animals/cows_1", n), 7),
            (legacy("village/common/animals/pigs_1", n), 7),
            (legacy("village/common/animals/horses_1", n), 1),
            (legacy("village/common/animals/horses_2", n), 1),
            (legacy("village/common/animals/horses_3", n), 1),
            (legacy("village/common/animals/horses_4", n), 1),
            (legacy("village/common/animals/horses_5", n), 1),
            (legacy("village/common/animals/sheep_1", n), 1),
            (legacy("village/common/animals/sheep_2", n), 1),
            (PoolElement::Empty, 5),
        ],
        Projection::Rigid,
    ));
    reg.register(StructurePool::new(
        "village/common/sheep",
        "empty",
        vec![
            (legacy("village/common/animals/sheep_1", n), 1),
            (legacy("village/common/animals/sheep_2", n), 1),
        ],
        Projection::Rigid,
    ));
    reg.register(StructurePool::new(
        "village/common/cats",
        "empty",
        vec![
            (legacy("village/common/animals/cat_black", n), 1),
            (legacy("village/common/animals/cat_british", n), 1),
            (legacy("village/common/animals/cat_calico", n), 1),
            (legacy("village/common/animals/cat_persian", n), 1),
            (legacy("village/common/animals/cat_ragdoll", n), 1),
            (legacy("village/common/animals/cat_red", n), 1),
            (legacy("village/common/animals/cat_siamese", n), 1),
            (legacy("village/common/animals/cat_tabby", n), 1),
            (legacy("village/common/animals/cat_white", n), 1),
            (legacy("village/common/animals/cat_jellie", n), 1),
            (PoolElement::Empty, 3),
        ],
        Projection::Rigid,
    ));
    reg.register(StructurePool::new(
        "village/common/butcher_animals",
        "empty",
        vec![
            (legacy("village/common/animals/cows_1", n), 3),
            (legacy("village/common/animals/pigs_1", n), 3),
            (legacy("village/common/animals/sheep_1", n), 1),
            (legacy("village/common/animals/sheep_2", n), 1),
        ],
        Projection::Rigid,
    ));
    reg.register(StructurePool::new(
        "village/common/iron_golem",
        "empty",
        vec![(legacy("village/common/iron_golem", n), 1)],
        Projection::Rigid,
    ));
    reg.register(StructurePool::new(
        "village/common/well_bottoms",
        "empty",
        vec![(legacy("village/common/well_bottom", n), 1)],
        Projection::Rigid,
    ));
}

fn register_plains_pools(reg: &mut StructurePoolRegistry) {
    let n = ProcessorSet::None;
    let m10 = ProcessorSet::Mossify10Percent;
    let m20 = ProcessorSet::Mossify20Percent;
    let m70 = ProcessorSet::Mossify70Percent;
    let st = ProcessorSet::StreetPlains;
    let fm = ProcessorSet::FarmPlains;
    let zp = ProcessorSet::ZombiePlains;

    reg.register(StructurePool::new(
        "village/plains/town_centers",
        "empty",
        vec![
            (legacy("village/plains/town_centers/plains_fountain_01", m20), 50),
            (legacy("village/plains/town_centers/plains_meeting_point_1", m20), 50),
            (legacy("village/plains/town_centers/plains_meeting_point_2", n), 50),
            (legacy("village/plains/town_centers/plains_meeting_point_3", m70), 50),
            (legacy("village/plains/zombie/town_centers/plains_fountain_01", zp), 1),
            (legacy("village/plains/zombie/town_centers/plains_meeting_point_1", zp), 1),
            (legacy("village/plains/zombie/town_centers/plains_meeting_point_2", zp), 1),
            (legacy("village/plains/zombie/town_centers/plains_meeting_point_3", zp), 1),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/plains/streets",
        "village/plains/terminators",
        vec![
            (legacy("village/plains/streets/corner_01", st), 2),
            (legacy("village/plains/streets/corner_02", st), 2),
            (legacy("village/plains/streets/corner_03", st), 2),
            (legacy("village/plains/streets/straight_01", st), 4),
            (legacy("village/plains/streets/straight_02", st), 4),
            (legacy("village/plains/streets/straight_03", st), 7),
            (legacy("village/plains/streets/straight_04", st), 7),
            (legacy("village/plains/streets/straight_05", st), 3),
            (legacy("village/plains/streets/straight_06", st), 4),
            (legacy("village/plains/streets/crossroad_01", st), 2),
            (legacy("village/plains/streets/crossroad_02", st), 1),
            (legacy("village/plains/streets/crossroad_03", st), 2),
            (legacy("village/plains/streets/crossroad_04", st), 2),
            (legacy("village/plains/streets/crossroad_05", st), 2),
            (legacy("village/plains/streets/crossroad_06", st), 2),
            (legacy("village/plains/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/plains/zombie/streets",
        "village/plains/terminators",
        vec![
            (legacy("village/plains/zombie/streets/corner_01", st), 2),
            (legacy("village/plains/zombie/streets/corner_02", st), 2),
            (legacy("village/plains/zombie/streets/corner_03", st), 2),
            (legacy("village/plains/zombie/streets/straight_01", st), 4),
            (legacy("village/plains/zombie/streets/straight_02", st), 4),
            (legacy("village/plains/zombie/streets/straight_03", st), 7),
            (legacy("village/plains/zombie/streets/straight_04", st), 7),
            (legacy("village/plains/zombie/streets/straight_05", st), 3),
            (legacy("village/plains/zombie/streets/straight_06", st), 4),
            (legacy("village/plains/zombie/streets/crossroad_01", st), 2),
            (legacy("village/plains/zombie/streets/crossroad_02", st), 1),
            (legacy("village/plains/zombie/streets/crossroad_03", st), 2),
            (legacy("village/plains/zombie/streets/crossroad_04", st), 2),
            (legacy("village/plains/zombie/streets/crossroad_05", st), 2),
            (legacy("village/plains/zombie/streets/crossroad_06", st), 2),
            (legacy("village/plains/zombie/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/plains/houses",
        "village/plains/terminators",
        vec![
            (legacy("village/plains/houses/plains_small_house_1", m10), 2),
            (legacy("village/plains/houses/plains_small_house_2", m10), 2),
            (legacy("village/plains/houses/plains_small_house_3", m10), 2),
            (legacy("village/plains/houses/plains_small_house_4", m10), 2),
            (legacy("village/plains/houses/plains_small_house_5", m10), 2),
            (legacy("village/plains/houses/plains_small_house_6", m10), 1),
            (legacy("village/plains/houses/plains_small_house_7", m10), 2),
            (legacy("village/plains/houses/plains_small_house_8", m10), 3),
            (legacy("village/plains/houses/plains_medium_house_1", m10), 2),
            (legacy("village/plains/houses/plains_medium_house_2", m10), 2),
            (legacy("village/plains/houses/plains_big_house_1", m10), 2),
            (legacy("village/plains/houses/plains_butcher_shop_1", m10), 2),
            (legacy("village/plains/houses/plains_butcher_shop_2", m10), 2),
            (legacy("village/plains/houses/plains_tool_smith_1", m10), 2),
            (legacy("village/plains/houses/plains_fletcher_house_1", m10), 2),
            (legacy("village/plains/houses/plains_shepherds_house_1", n), 2),
            (legacy("village/plains/houses/plains_armorer_house_1", m10), 2),
            (legacy("village/plains/houses/plains_fisher_cottage_1", m10), 2),
            (legacy("village/plains/houses/plains_tannery_1", m10), 2),
            (legacy("village/plains/houses/plains_cartographer_1", m10), 1),
            (legacy("village/plains/houses/plains_library_1", m10), 5),
            (legacy("village/plains/houses/plains_library_2", m10), 1),
            (legacy("village/plains/houses/plains_masons_house_1", m10), 2),
            (legacy("village/plains/houses/plains_weaponsmith_1", m10), 2),
            (legacy("village/plains/houses/plains_temple_3", m10), 2),
            (legacy("village/plains/houses/plains_temple_4", m10), 2),
            (legacy("village/plains/houses/plains_stable_1", m10), 2),
            (legacy("village/plains/houses/plains_stable_2", n), 2),
            (legacy("village/plains/houses/plains_large_farm_1", fm), 4),
            (legacy("village/plains/houses/plains_small_farm_1", fm), 4),
            (legacy("village/plains/houses/plains_animal_pen_1", n), 1),
            (legacy("village/plains/houses/plains_animal_pen_2", n), 1),
            (legacy("village/plains/houses/plains_animal_pen_3", n), 5),
            (legacy("village/plains/houses/plains_accessory_1", n), 1),
            (legacy("village/plains/houses/plains_meeting_point_4", m70), 3),
            (legacy("village/plains/houses/plains_meeting_point_5", n), 1),
            (PoolElement::Empty, 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/plains/zombie/houses",
        "village/plains/terminators",
        vec![
            (legacy("village/plains/zombie/houses/plains_small_house_1", zp), 2),
            (legacy("village/plains/zombie/houses/plains_small_house_2", zp), 2),
            (legacy("village/plains/zombie/houses/plains_small_house_3", zp), 2),
            (legacy("village/plains/zombie/houses/plains_small_house_4", zp), 2),
            (legacy("village/plains/zombie/houses/plains_small_house_5", zp), 2),
            (legacy("village/plains/zombie/houses/plains_small_house_6", zp), 1),
            (legacy("village/plains/zombie/houses/plains_small_house_7", zp), 2),
            (legacy("village/plains/zombie/houses/plains_small_house_8", zp), 2),
            (legacy("village/plains/zombie/houses/plains_medium_house_1", zp), 2),
            (legacy("village/plains/zombie/houses/plains_medium_house_2", zp), 2),
            (legacy("village/plains/zombie/houses/plains_big_house_1", zp), 2),
            (legacy("village/plains/houses/plains_butcher_shop_1", zp), 2),
            (legacy("village/plains/zombie/houses/plains_butcher_shop_2", zp), 2),
            (legacy("village/plains/houses/plains_tool_smith_1", zp), 2),
            (legacy("village/plains/zombie/houses/plains_fletcher_house_1", zp), 2),
            (legacy("village/plains/zombie/houses/plains_shepherds_house_1", zp), 2),
            (legacy("village/plains/houses/plains_armorer_house_1", zp), 2),
            (legacy("village/plains/houses/plains_fisher_cottage_1", zp), 2),
            (legacy("village/plains/houses/plains_tannery_1", zp), 2),
            (legacy("village/plains/houses/plains_cartographer_1", zp), 1),
            (legacy("village/plains/houses/plains_library_1", zp), 3),
            (legacy("village/plains/houses/plains_library_2", zp), 1),
            (legacy("village/plains/houses/plains_masons_house_1", zp), 2),
            (legacy("village/plains/houses/plains_weaponsmith_1", zp), 2),
            (legacy("village/plains/houses/plains_temple_3", zp), 2),
            (legacy("village/plains/houses/plains_temple_4", zp), 2),
            (legacy("village/plains/zombie/houses/plains_stable_1", zp), 2),
            (legacy("village/plains/houses/plains_stable_2", zp), 2),
            (legacy("village/plains/houses/plains_large_farm_1", zp), 4),
            (legacy("village/plains/houses/plains_small_farm_1", zp), 4),
            (legacy("village/plains/houses/plains_animal_pen_1", zp), 1),
            (legacy("village/plains/houses/plains_animal_pen_2", zp), 1),
            (legacy("village/plains/zombie/houses/plains_animal_pen_3", zp), 5),
            (legacy("village/plains/zombie/houses/plains_meeting_point_4", zp), 3),
            (legacy("village/plains/zombie/houses/plains_meeting_point_5", zp), 1),
            (PoolElement::Empty, 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/plains/terminators",
        "empty",
        vec![
            (legacy("village/plains/terminators/terminator_01", st), 1),
            (legacy("village/plains/terminators/terminator_02", st), 1),
            (legacy("village/plains/terminators/terminator_03", st), 1),
            (legacy("village/plains/terminators/terminator_04", st), 1),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/plains/trees",
        "empty",
        vec![(feature("oak"), 1)],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/plains/decor",
        "empty",
        vec![
            (legacy("village/plains/plains_lamp_1", n), 2),
            (feature("oak"), 1),
            (feature("flower_plain"), 1),
            (feature("pile_hay"), 1),
            (PoolElement::Empty, 2),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/plains/zombie/decor",
        "empty",
        vec![
            (legacy("village/plains/plains_lamp_1", zp), 1),
            (feature("oak"), 1),
            (feature("flower_plain"), 1),
            (feature("pile_hay"), 1),
            (PoolElement::Empty, 2),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/plains/villagers",
        "empty",
        vec![
            (legacy("village/plains/villagers/nitwit", n), 1),
            (legacy("village/plains/villagers/baby", n), 1),
            (legacy("village/plains/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/plains/zombie/villagers",
        "empty",
        vec![
            (legacy("village/plains/zombie/villagers/nitwit", n), 1),
            (legacy("village/plains/zombie/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));
}

fn register_desert_pools(reg: &mut StructurePoolRegistry) {
    let n = ProcessorSet::None;
    let fm = ProcessorSet::FarmDesert;
    let zd = ProcessorSet::ZombieDesert;

    reg.register(StructurePool::new(
        "village/desert/town_centers",
        "empty",
        vec![
            (legacy("village/desert/town_centers/desert_meeting_point_1", n), 98),
            (legacy("village/desert/town_centers/desert_meeting_point_2", n), 98),
            (legacy("village/desert/town_centers/desert_meeting_point_3", n), 49),
            (legacy("village/desert/zombie/town_centers/desert_meeting_point_1", zd), 2),
            (legacy("village/desert/zombie/town_centers/desert_meeting_point_2", zd), 2),
            (legacy("village/desert/zombie/town_centers/desert_meeting_point_3", zd), 1),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/desert/streets",
        "village/desert/terminators",
        vec![
            (legacy("village/desert/streets/corner_01", n), 3),
            (legacy("village/desert/streets/corner_02", n), 3),
            (legacy("village/desert/streets/straight_01", n), 4),
            (legacy("village/desert/streets/straight_02", n), 4),
            (legacy("village/desert/streets/straight_03", n), 3),
            (legacy("village/desert/streets/crossroad_01", n), 3),
            (legacy("village/desert/streets/crossroad_02", n), 3),
            (legacy("village/desert/streets/crossroad_03", n), 3),
            (legacy("village/desert/streets/square_01", n), 3),
            (legacy("village/desert/streets/square_02", n), 3),
            (legacy("village/desert/streets/turn_01", n), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/desert/zombie/streets",
        "village/desert/zombie/terminators",
        vec![
            (legacy("village/desert/zombie/streets/corner_01", n), 3),
            (legacy("village/desert/zombie/streets/corner_02", n), 3),
            (legacy("village/desert/zombie/streets/straight_01", n), 4),
            (legacy("village/desert/zombie/streets/straight_02", n), 4),
            (legacy("village/desert/zombie/streets/straight_03", n), 3),
            (legacy("village/desert/zombie/streets/crossroad_01", n), 3),
            (legacy("village/desert/zombie/streets/crossroad_02", n), 3),
            (legacy("village/desert/zombie/streets/crossroad_03", n), 3),
            (legacy("village/desert/zombie/streets/square_01", n), 3),
            (legacy("village/desert/zombie/streets/square_02", n), 3),
            (legacy("village/desert/zombie/streets/turn_01", n), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/desert/houses",
        "village/desert/terminators",
        vec![
            (legacy("village/desert/houses/desert_small_house_1", n), 2),
            (legacy("village/desert/houses/desert_small_house_2", n), 2),
            (legacy("village/desert/houses/desert_small_house_3", n), 2),
            (legacy("village/desert/houses/desert_small_house_4", n), 2),
            (legacy("village/desert/houses/desert_small_house_5", n), 2),
            (legacy("village/desert/houses/desert_small_house_6", n), 1),
            (legacy("village/desert/houses/desert_small_house_7", n), 2),
            (legacy("village/desert/houses/desert_small_house_8", n), 2),
            (legacy("village/desert/houses/desert_medium_house_1", n), 2),
            (legacy("village/desert/houses/desert_medium_house_2", n), 2),
            (legacy("village/desert/houses/desert_butcher_shop_1", n), 2),
            (legacy("village/desert/houses/desert_tool_smith_1", n), 2),
            (legacy("village/desert/houses/desert_fletcher_house_1", n), 2),
            (legacy("village/desert/houses/desert_shepherd_house_1", n), 2),
            (legacy("village/desert/houses/desert_armorer_1", n), 1),
            (legacy("village/desert/houses/desert_fisher_1", n), 2),
            (legacy("village/desert/houses/desert_tannery_1", n), 2),
            (legacy("village/desert/houses/desert_cartographer_house_1", n), 2),
            (legacy("village/desert/houses/desert_library_1", n), 2),
            (legacy("village/desert/houses/desert_mason_1", n), 2),
            (legacy("village/desert/houses/desert_weaponsmith_1", n), 2),
            (legacy("village/desert/houses/desert_temple_1", n), 2),
            (legacy("village/desert/houses/desert_temple_2", n), 2),
            (legacy("village/desert/houses/desert_large_farm_1", fm), 11),
            (legacy("village/desert/houses/desert_farm_1", fm), 4),
            (legacy("village/desert/houses/desert_farm_2", fm), 4),
            (legacy("village/desert/houses/desert_animal_pen_1", n), 2),
            (legacy("village/desert/houses/desert_animal_pen_2", n), 2),
            (PoolElement::Empty, 5),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/desert/zombie/houses",
        "village/desert/zombie/terminators",
        vec![
            (legacy("village/desert/zombie/houses/desert_small_house_1", zd), 2),
            (legacy("village/desert/zombie/houses/desert_small_house_2", zd), 2),
            (legacy("village/desert/zombie/houses/desert_small_house_3", zd), 2),
            (legacy("village/desert/zombie/houses/desert_small_house_4", zd), 2),
            (legacy("village/desert/zombie/houses/desert_small_house_5", zd), 2),
            (legacy("village/desert/zombie/houses/desert_small_house_6", zd), 1),
            (legacy("village/desert/zombie/houses/desert_small_house_7", zd), 2),
            (legacy("village/desert/zombie/houses/desert_small_house_8", zd), 2),
            (legacy("village/desert/zombie/houses/desert_medium_house_1", zd), 2),
            (legacy("village/desert/zombie/houses/desert_medium_house_2", zd), 2),
            (legacy("village/desert/houses/desert_butcher_shop_1", zd), 2),
            (legacy("village/desert/houses/desert_tool_smith_1", zd), 2),
            (legacy("village/desert/houses/desert_fletcher_house_1", zd), 2),
            (legacy("village/desert/houses/desert_shepherd_house_1", zd), 2),
            (legacy("village/desert/houses/desert_armorer_1", zd), 1),
            (legacy("village/desert/houses/desert_fisher_1", zd), 2),
            (legacy("village/desert/houses/desert_tannery_1", zd), 2),
            (legacy("village/desert/houses/desert_cartographer_house_1", zd), 2),
            (legacy("village/desert/houses/desert_library_1", zd), 2),
            (legacy("village/desert/houses/desert_mason_1", zd), 2),
            (legacy("village/desert/houses/desert_weaponsmith_1", zd), 2),
            (legacy("village/desert/houses/desert_temple_1", zd), 2),
            (legacy("village/desert/houses/desert_temple_2", zd), 2),
            (legacy("village/desert/houses/desert_large_farm_1", zd), 7),
            (legacy("village/desert/houses/desert_farm_1", zd), 4),
            (legacy("village/desert/houses/desert_farm_2", zd), 4),
            (legacy("village/desert/houses/desert_animal_pen_1", zd), 2),
            (legacy("village/desert/houses/desert_animal_pen_2", zd), 2),
            (PoolElement::Empty, 5),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/desert/terminators",
        "empty",
        vec![
            (legacy("village/desert/terminators/terminator_01", n), 1),
            (legacy("village/desert/terminators/terminator_02", n), 1),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/desert/zombie/terminators",
        "empty",
        vec![
            (legacy("village/desert/terminators/terminator_01", n), 1),
            (legacy("village/desert/zombie/terminators/terminator_02", n), 1),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/desert/decor",
        "empty",
        vec![
            (legacy("village/desert/desert_lamp_1", n), 10),
            (feature("patch_cactus"), 4),
            (feature("pile_hay"), 4),
            (PoolElement::Empty, 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/desert/zombie/decor",
        "empty",
        vec![
            (legacy("village/desert/desert_lamp_1", zd), 10),
            (feature("patch_cactus"), 4),
            (feature("pile_hay"), 4),
            (PoolElement::Empty, 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/desert/villagers",
        "empty",
        vec![
            (legacy("village/desert/villagers/nitwit", n), 1),
            (legacy("village/desert/villagers/baby", n), 1),
            (legacy("village/desert/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/desert/zombie/villagers",
        "empty",
        vec![
            (legacy("village/desert/zombie/villagers/nitwit", n), 1),
            (legacy("village/desert/zombie/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));
}

fn register_savanna_pools(reg: &mut StructurePoolRegistry) {
    let n = ProcessorSet::None;
    let st = ProcessorSet::StreetSavanna;
    let fm = ProcessorSet::FarmSavanna;
    let zs = ProcessorSet::ZombieSavanna;

    reg.register(StructurePool::new(
        "village/savanna/town_centers",
        "empty",
        vec![
            (legacy("village/savanna/town_centers/savanna_meeting_point_1", n), 100),
            (legacy("village/savanna/town_centers/savanna_meeting_point_2", n), 50),
            (legacy("village/savanna/town_centers/savanna_meeting_point_3", n), 150),
            (legacy("village/savanna/town_centers/savanna_meeting_point_4", n), 150),
            (legacy("village/savanna/zombie/town_centers/savanna_meeting_point_1", zs), 2),
            (legacy("village/savanna/zombie/town_centers/savanna_meeting_point_2", zs), 1),
            (legacy("village/savanna/zombie/town_centers/savanna_meeting_point_3", zs), 3),
            (legacy("village/savanna/zombie/town_centers/savanna_meeting_point_4", zs), 3),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/savanna/streets",
        "village/savanna/terminators",
        vec![
            (legacy("village/savanna/streets/corner_01", st), 2),
            (legacy("village/savanna/streets/corner_03", st), 2),
            (legacy("village/savanna/streets/straight_02", st), 4),
            (legacy("village/savanna/streets/straight_04", st), 7),
            (legacy("village/savanna/streets/straight_05", st), 3),
            (legacy("village/savanna/streets/straight_06", st), 4),
            (legacy("village/savanna/streets/straight_08", st), 4),
            (legacy("village/savanna/streets/straight_09", st), 4),
            (legacy("village/savanna/streets/straight_10", st), 4),
            (legacy("village/savanna/streets/straight_11", st), 4),
            (legacy("village/savanna/streets/crossroad_02", st), 1),
            (legacy("village/savanna/streets/crossroad_03", st), 2),
            (legacy("village/savanna/streets/crossroad_04", st), 2),
            (legacy("village/savanna/streets/crossroad_05", st), 2),
            (legacy("village/savanna/streets/crossroad_06", st), 2),
            (legacy("village/savanna/streets/crossroad_07", st), 2),
            (legacy("village/savanna/streets/split_01", st), 2),
            (legacy("village/savanna/streets/split_02", st), 2),
            (legacy("village/savanna/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/savanna/zombie/streets",
        "village/savanna/zombie/terminators",
        vec![
            (legacy("village/savanna/zombie/streets/corner_01", st), 2),
            (legacy("village/savanna/zombie/streets/corner_03", st), 2),
            (legacy("village/savanna/zombie/streets/straight_02", st), 4),
            (legacy("village/savanna/zombie/streets/straight_04", st), 7),
            (legacy("village/savanna/zombie/streets/straight_05", st), 3),
            (legacy("village/savanna/zombie/streets/straight_06", st), 4),
            (legacy("village/savanna/zombie/streets/straight_08", st), 4),
            (legacy("village/savanna/zombie/streets/straight_09", st), 4),
            (legacy("village/savanna/zombie/streets/straight_10", st), 4),
            (legacy("village/savanna/zombie/streets/straight_11", st), 4),
            (legacy("village/savanna/zombie/streets/crossroad_02", st), 1),
            (legacy("village/savanna/zombie/streets/crossroad_03", st), 2),
            (legacy("village/savanna/zombie/streets/crossroad_04", st), 2),
            (legacy("village/savanna/zombie/streets/crossroad_05", st), 2),
            (legacy("village/savanna/zombie/streets/crossroad_06", st), 2),
            (legacy("village/savanna/zombie/streets/crossroad_07", st), 2),
            (legacy("village/savanna/zombie/streets/split_01", st), 2),
            (legacy("village/savanna/zombie/streets/split_02", st), 2),
            (legacy("village/savanna/zombie/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/savanna/houses",
        "village/savanna/terminators",
        vec![
            (legacy("village/savanna/houses/savanna_small_house_1", n), 2),
            (legacy("village/savanna/houses/savanna_small_house_2", n), 2),
            (legacy("village/savanna/houses/savanna_small_house_3", n), 2),
            (legacy("village/savanna/houses/savanna_small_house_4", n), 2),
            (legacy("village/savanna/houses/savanna_small_house_5", n), 2),
            (legacy("village/savanna/houses/savanna_small_house_6", n), 2),
            (legacy("village/savanna/houses/savanna_small_house_7", n), 2),
            (legacy("village/savanna/houses/savanna_small_house_8", n), 2),
            (legacy("village/savanna/houses/savanna_medium_house_1", n), 2),
            (legacy("village/savanna/houses/savanna_medium_house_2", n), 2),
            (legacy("village/savanna/houses/savanna_butchers_shop_1", n), 2),
            (legacy("village/savanna/houses/savanna_butchers_shop_2", n), 2),
            (legacy("village/savanna/houses/savanna_tool_smith_1", n), 2),
            (legacy("village/savanna/houses/savanna_fletcher_house_1", n), 2),
            (legacy("village/savanna/houses/savanna_shepherd_1", n), 7),
            (legacy("village/savanna/houses/savanna_armorer_1", n), 1),
            (legacy("village/savanna/houses/savanna_fisher_cottage_1", n), 3),
            (legacy("village/savanna/houses/savanna_tannery_1", n), 2),
            (legacy("village/savanna/houses/savanna_cartographer_1", n), 2),
            (legacy("village/savanna/houses/savanna_library_1", n), 2),
            (legacy("village/savanna/houses/savanna_mason_1", n), 2),
            (legacy("village/savanna/houses/savanna_weaponsmith_1", n), 2),
            (legacy("village/savanna/houses/savanna_weaponsmith_2", n), 2),
            (legacy("village/savanna/houses/savanna_temple_1", n), 2),
            (legacy("village/savanna/houses/savanna_temple_2", n), 3),
            (legacy("village/savanna/houses/savanna_large_farm_1", fm), 4),
            (legacy("village/savanna/houses/savanna_large_farm_2", fm), 6),
            (legacy("village/savanna/houses/savanna_small_farm", fm), 4),
            (legacy("village/savanna/houses/savanna_animal_pen_1", n), 2),
            (legacy("village/savanna/houses/savanna_animal_pen_2", n), 2),
            (legacy("village/savanna/houses/savanna_animal_pen_3", n), 2),
            (PoolElement::Empty, 5),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/savanna/zombie/houses",
        "village/savanna/zombie/terminators",
        vec![
            (legacy("village/savanna/zombie/houses/savanna_small_house_1", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_small_house_2", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_small_house_3", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_small_house_4", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_small_house_5", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_small_house_6", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_small_house_7", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_small_house_8", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_medium_house_1", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_medium_house_2", zs), 2),
            (legacy("village/savanna/houses/savanna_butchers_shop_1", zs), 2),
            (legacy("village/savanna/houses/savanna_butchers_shop_2", zs), 2),
            (legacy("village/savanna/houses/savanna_tool_smith_1", zs), 2),
            (legacy("village/savanna/houses/savanna_fletcher_house_1", zs), 2),
            (legacy("village/savanna/houses/savanna_shepherd_1", zs), 2),
            (legacy("village/savanna/houses/savanna_armorer_1", zs), 1),
            (legacy("village/savanna/houses/savanna_fisher_cottage_1", zs), 2),
            (legacy("village/savanna/houses/savanna_tannery_1", zs), 2),
            (legacy("village/savanna/houses/savanna_cartographer_1", zs), 2),
            (legacy("village/savanna/houses/savanna_library_1", zs), 2),
            (legacy("village/savanna/houses/savanna_mason_1", zs), 2),
            (legacy("village/savanna/houses/savanna_weaponsmith_1", zs), 2),
            (legacy("village/savanna/houses/savanna_weaponsmith_2", zs), 2),
            (legacy("village/savanna/houses/savanna_temple_1", zs), 1),
            (legacy("village/savanna/houses/savanna_temple_2", zs), 3),
            (legacy("village/savanna/houses/savanna_large_farm_1", zs), 4),
            (legacy("village/savanna/zombie/houses/savanna_large_farm_2", zs), 4),
            (legacy("village/savanna/houses/savanna_small_farm", zs), 4),
            (legacy("village/savanna/houses/savanna_animal_pen_1", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_animal_pen_2", zs), 2),
            (legacy("village/savanna/zombie/houses/savanna_animal_pen_3", zs), 2),
            (PoolElement::Empty, 5),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/savanna/terminators",
        "empty",
        vec![
            (legacy("village/plains/terminators/terminator_01", st), 1),
            (legacy("village/plains/terminators/terminator_02", st), 1),
            (legacy("village/plains/terminators/terminator_03", st), 1),
            (legacy("village/plains/terminators/terminator_04", st), 1),
            (legacy("village/savanna/terminators/terminator_05", st), 1),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/savanna/zombie/terminators",
        "empty",
        vec![
            (legacy("village/plains/terminators/terminator_01", st), 1),
            (legacy("village/plains/terminators/terminator_02", st), 1),
            (legacy("village/plains/terminators/terminator_03", st), 1),
            (legacy("village/plains/terminators/terminator_04", st), 1),
            (legacy("village/savanna/zombie/terminators/terminator_05", st), 1),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/savanna/trees",
        "empty",
        vec![(feature("acacia"), 1)],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/savanna/decor",
        "empty",
        vec![
            (legacy("village/savanna/savanna_lamp_post_01", n), 4),
            (feature("acacia"), 4),
            (feature("pile_hay"), 4),
            (feature("pile_melon"), 1),
            (PoolElement::Empty, 4),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/savanna/zombie/decor",
        "empty",
        vec![
            (legacy("village/savanna/savanna_lamp_post_01", zs), 4),
            (feature("acacia"), 4),
            (feature("pile_hay"), 4),
            (feature("pile_melon"), 1),
            (PoolElement::Empty, 4),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/savanna/villagers",
        "empty",
        vec![
            (legacy("village/savanna/villagers/nitwit", n), 1),
            (legacy("village/savanna/villagers/baby", n), 1),
            (legacy("village/savanna/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/savanna/zombie/villagers",
        "empty",
        vec![
            (legacy("village/savanna/zombie/villagers/nitwit", n), 1),
            (legacy("village/savanna/zombie/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));
}

fn register_snowy_pools(reg: &mut StructurePoolRegistry) {
    let n = ProcessorSet::None;
    let st = ProcessorSet::StreetSnowyTaiga;
    let fm = ProcessorSet::FarmSnowy;
    let zs = ProcessorSet::ZombieSnowy;

    reg.register(StructurePool::new(
        "village/snowy/town_centers",
        "empty",
        vec![
            (legacy("village/snowy/town_centers/snowy_meeting_point_1", n), 100),
            (legacy("village/snowy/town_centers/snowy_meeting_point_2", n), 50),
            (legacy("village/snowy/town_centers/snowy_meeting_point_3", n), 150),
            (legacy("village/snowy/zombie/town_centers/snowy_meeting_point_1", n), 2),
            (legacy("village/snowy/zombie/town_centers/snowy_meeting_point_2", n), 1),
            (legacy("village/snowy/zombie/town_centers/snowy_meeting_point_3", n), 3),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/snowy/streets",
        "village/snowy/terminators",
        vec![
            (legacy("village/snowy/streets/corner_01", st), 2),
            (legacy("village/snowy/streets/corner_02", st), 2),
            (legacy("village/snowy/streets/corner_03", st), 2),
            (legacy("village/snowy/streets/square_01", st), 2),
            (legacy("village/snowy/streets/straight_01", st), 4),
            (legacy("village/snowy/streets/straight_02", st), 4),
            (legacy("village/snowy/streets/straight_03", st), 4),
            (legacy("village/snowy/streets/straight_04", st), 7),
            (legacy("village/snowy/streets/straight_06", st), 4),
            (legacy("village/snowy/streets/straight_08", st), 4),
            (legacy("village/snowy/streets/crossroad_02", st), 1),
            (legacy("village/snowy/streets/crossroad_03", st), 2),
            (legacy("village/snowy/streets/crossroad_04", st), 2),
            (legacy("village/snowy/streets/crossroad_05", st), 2),
            (legacy("village/snowy/streets/crossroad_06", st), 2),
            (legacy("village/snowy/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/snowy/zombie/streets",
        "village/snowy/terminators",
        vec![
            (legacy("village/snowy/zombie/streets/corner_01", st), 2),
            (legacy("village/snowy/zombie/streets/corner_02", st), 2),
            (legacy("village/snowy/zombie/streets/corner_03", st), 2),
            (legacy("village/snowy/zombie/streets/square_01", st), 2),
            (legacy("village/snowy/zombie/streets/straight_01", st), 4),
            (legacy("village/snowy/zombie/streets/straight_02", st), 4),
            (legacy("village/snowy/zombie/streets/straight_03", st), 4),
            (legacy("village/snowy/zombie/streets/straight_04", st), 7),
            (legacy("village/snowy/zombie/streets/straight_06", st), 4),
            (legacy("village/snowy/zombie/streets/straight_08", st), 4),
            (legacy("village/snowy/zombie/streets/crossroad_02", st), 1),
            (legacy("village/snowy/zombie/streets/crossroad_03", st), 2),
            (legacy("village/snowy/zombie/streets/crossroad_04", st), 2),
            (legacy("village/snowy/zombie/streets/crossroad_05", st), 2),
            (legacy("village/snowy/zombie/streets/crossroad_06", st), 2),
            (legacy("village/snowy/zombie/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/snowy/houses",
        "village/snowy/terminators",
        vec![
            (legacy("village/snowy/houses/snowy_small_house_1", n), 2),
            (legacy("village/snowy/houses/snowy_small_house_2", n), 2),
            (legacy("village/snowy/houses/snowy_small_house_3", n), 2),
            (legacy("village/snowy/houses/snowy_small_house_4", n), 3),
            (legacy("village/snowy/houses/snowy_small_house_5", n), 2),
            (legacy("village/snowy/houses/snowy_small_house_6", n), 2),
            (legacy("village/snowy/houses/snowy_small_house_7", n), 2),
            (legacy("village/snowy/houses/snowy_small_house_8", n), 2),
            (legacy("village/snowy/houses/snowy_medium_house_1", n), 2),
            (legacy("village/snowy/houses/snowy_medium_house_2", n), 2),
            (legacy("village/snowy/houses/snowy_medium_house_3", n), 2),
            (legacy("village/snowy/houses/snowy_butchers_shop_1", n), 2),
            (legacy("village/snowy/houses/snowy_butchers_shop_2", n), 2),
            (legacy("village/snowy/houses/snowy_tool_smith_1", n), 2),
            (legacy("village/snowy/houses/snowy_fletcher_house_1", n), 2),
            (legacy("village/snowy/houses/snowy_shepherds_house_1", n), 3),
            (legacy("village/snowy/houses/snowy_armorer_house_1", n), 1),
            (legacy("village/snowy/houses/snowy_armorer_house_2", n), 1),
            (legacy("village/snowy/houses/snowy_fisher_cottage", n), 2),
            (legacy("village/snowy/houses/snowy_tannery_1", n), 2),
            (legacy("village/snowy/houses/snowy_cartographer_house_1", n), 2),
            (legacy("village/snowy/houses/snowy_library_1", n), 2),
            (legacy("village/snowy/houses/snowy_masons_house_1", n), 2),
            (legacy("village/snowy/houses/snowy_masons_house_2", n), 2),
            (legacy("village/snowy/houses/snowy_weapon_smith_1", n), 2),
            (legacy("village/snowy/houses/snowy_temple_1", n), 2),
            (legacy("village/snowy/houses/snowy_farm_1", fm), 3),
            (legacy("village/snowy/houses/snowy_farm_2", fm), 3),
            (legacy("village/snowy/houses/snowy_animal_pen_1", n), 2),
            (legacy("village/snowy/houses/snowy_animal_pen_2", n), 2),
            (PoolElement::Empty, 6),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/snowy/zombie/houses",
        "village/snowy/terminators",
        vec![
            (legacy("village/snowy/zombie/houses/snowy_small_house_1", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_small_house_2", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_small_house_3", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_small_house_4", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_small_house_5", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_small_house_6", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_small_house_7", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_small_house_8", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_medium_house_1", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_medium_house_2", zs), 2),
            (legacy("village/snowy/zombie/houses/snowy_medium_house_3", zs), 1),
            (legacy("village/snowy/houses/snowy_butchers_shop_1", zs), 2),
            (legacy("village/snowy/houses/snowy_butchers_shop_2", zs), 2),
            (legacy("village/snowy/houses/snowy_tool_smith_1", zs), 2),
            (legacy("village/snowy/houses/snowy_fletcher_house_1", zs), 2),
            (legacy("village/snowy/houses/snowy_shepherds_house_1", zs), 2),
            (legacy("village/snowy/houses/snowy_armorer_house_1", zs), 1),
            (legacy("village/snowy/houses/snowy_armorer_house_2", zs), 1),
            (legacy("village/snowy/houses/snowy_fisher_cottage", zs), 2),
            (legacy("village/snowy/houses/snowy_tannery_1", zs), 2),
            (legacy("village/snowy/houses/snowy_cartographer_house_1", zs), 2),
            (legacy("village/snowy/houses/snowy_library_1", zs), 2),
            (legacy("village/snowy/houses/snowy_masons_house_1", zs), 2),
            (legacy("village/snowy/houses/snowy_masons_house_2", zs), 2),
            (legacy("village/snowy/houses/snowy_weapon_smith_1", zs), 2),
            (legacy("village/snowy/houses/snowy_temple_1", zs), 2),
            (legacy("village/snowy/houses/snowy_farm_1", zs), 3),
            (legacy("village/snowy/houses/snowy_farm_2", zs), 3),
            (legacy("village/snowy/houses/snowy_animal_pen_1", zs), 2),
            (legacy("village/snowy/houses/snowy_animal_pen_2", zs), 2),
            (PoolElement::Empty, 6),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/snowy/terminators",
        "empty",
        vec![
            (legacy("village/plains/terminators/terminator_01", st), 1),
            (legacy("village/plains/terminators/terminator_02", st), 1),
            (legacy("village/plains/terminators/terminator_03", st), 1),
            (legacy("village/plains/terminators/terminator_04", st), 1),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/snowy/trees",
        "empty",
        vec![(feature("spruce"), 1)],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/snowy/decor",
        "empty",
        vec![
            (legacy("village/snowy/snowy_lamp_post_01", n), 4),
            (legacy("village/snowy/snowy_lamp_post_02", n), 4),
            (legacy("village/snowy/snowy_lamp_post_03", n), 1),
            (feature("spruce"), 4),
            (feature("pile_snow"), 4),
            (feature("pile_ice"), 1),
            (PoolElement::Empty, 9),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/snowy/zombie/decor",
        "empty",
        vec![
            (legacy("village/snowy/snowy_lamp_post_01", zs), 1),
            (legacy("village/snowy/snowy_lamp_post_02", zs), 1),
            (legacy("village/snowy/snowy_lamp_post_03", zs), 1),
            (feature("spruce"), 4),
            (feature("pile_snow"), 4),
            (feature("pile_ice"), 4),
            (PoolElement::Empty, 7),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/snowy/villagers",
        "empty",
        vec![
            (legacy("village/snowy/villagers/nitwit", n), 1),
            (legacy("village/snowy/villagers/baby", n), 1),
            (legacy("village/snowy/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/snowy/zombie/villagers",
        "empty",
        vec![
            (legacy("village/snowy/zombie/villagers/nitwit", n), 1),
            (legacy("village/snowy/zombie/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));
}

fn register_taiga_pools(reg: &mut StructurePoolRegistry) {
    let n = ProcessorSet::None;
    let m10 = ProcessorSet::Mossify10Percent;
    let st = ProcessorSet::StreetSnowyTaiga;
    let fm = ProcessorSet::FarmTaiga;
    let zt = ProcessorSet::ZombieTaiga;

    reg.register(StructurePool::new(
        "village/taiga/town_centers",
        "empty",
        vec![
            (legacy("village/taiga/town_centers/taiga_meeting_point_1", m10), 49),
            (legacy("village/taiga/town_centers/taiga_meeting_point_2", m10), 49),
            (legacy("village/taiga/zombie/town_centers/taiga_meeting_point_1", zt), 1),
            (legacy("village/taiga/zombie/town_centers/taiga_meeting_point_2", zt), 1),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/taiga/streets",
        "village/taiga/terminators",
        vec![
            (legacy("village/taiga/streets/corner_01", st), 2),
            (legacy("village/taiga/streets/corner_02", st), 2),
            (legacy("village/taiga/streets/corner_03", st), 2),
            (legacy("village/taiga/streets/straight_01", st), 4),
            (legacy("village/taiga/streets/straight_02", st), 4),
            (legacy("village/taiga/streets/straight_03", st), 4),
            (legacy("village/taiga/streets/straight_04", st), 7),
            (legacy("village/taiga/streets/straight_05", st), 7),
            (legacy("village/taiga/streets/straight_06", st), 4),
            (legacy("village/taiga/streets/crossroad_01", st), 1),
            (legacy("village/taiga/streets/crossroad_02", st), 1),
            (legacy("village/taiga/streets/crossroad_03", st), 2),
            (legacy("village/taiga/streets/crossroad_04", st), 2),
            (legacy("village/taiga/streets/crossroad_05", st), 2),
            (legacy("village/taiga/streets/crossroad_06", st), 2),
            (legacy("village/taiga/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/taiga/zombie/streets",
        "village/taiga/terminators",
        vec![
            (legacy("village/taiga/zombie/streets/corner_01", st), 2),
            (legacy("village/taiga/zombie/streets/corner_02", st), 2),
            (legacy("village/taiga/zombie/streets/corner_03", st), 2),
            (legacy("village/taiga/zombie/streets/straight_01", st), 4),
            (legacy("village/taiga/zombie/streets/straight_02", st), 4),
            (legacy("village/taiga/zombie/streets/straight_03", st), 4),
            (legacy("village/taiga/zombie/streets/straight_04", st), 7),
            (legacy("village/taiga/zombie/streets/straight_05", st), 7),
            (legacy("village/taiga/zombie/streets/straight_06", st), 4),
            (legacy("village/taiga/zombie/streets/crossroad_01", st), 1),
            (legacy("village/taiga/zombie/streets/crossroad_02", st), 1),
            (legacy("village/taiga/zombie/streets/crossroad_03", st), 2),
            (legacy("village/taiga/zombie/streets/crossroad_04", st), 2),
            (legacy("village/taiga/zombie/streets/crossroad_05", st), 2),
            (legacy("village/taiga/zombie/streets/crossroad_06", st), 2),
            (legacy("village/taiga/zombie/streets/turn_01", st), 3),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/taiga/houses",
        "village/taiga/terminators",
        vec![
            (legacy("village/taiga/houses/taiga_small_house_1", m10), 4),
            (legacy("village/taiga/houses/taiga_small_house_2", m10), 4),
            (legacy("village/taiga/houses/taiga_small_house_3", m10), 4),
            (legacy("village/taiga/houses/taiga_small_house_4", m10), 4),
            (legacy("village/taiga/houses/taiga_small_house_5", m10), 4),
            (legacy("village/taiga/houses/taiga_medium_house_1", m10), 2),
            (legacy("village/taiga/houses/taiga_medium_house_2", m10), 2),
            (legacy("village/taiga/houses/taiga_medium_house_3", m10), 2),
            (legacy("village/taiga/houses/taiga_medium_house_4", m10), 2),
            (legacy("village/taiga/houses/taiga_butcher_shop_1", m10), 2),
            (legacy("village/taiga/houses/taiga_tool_smith_1", m10), 2),
            (legacy("village/taiga/houses/taiga_fletcher_house_1", m10), 2),
            (legacy("village/taiga/houses/taiga_shepherds_house_1", m10), 2),
            (legacy("village/taiga/houses/taiga_armorer_house_1", m10), 1),
            (legacy("village/taiga/houses/taiga_armorer_2", m10), 1),
            (legacy("village/taiga/houses/taiga_fisher_cottage_1", m10), 3),
            (legacy("village/taiga/houses/taiga_tannery_1", m10), 2),
            (legacy("village/taiga/houses/taiga_cartographer_house_1", m10), 2),
            (legacy("village/taiga/houses/taiga_library_1", m10), 2),
            (legacy("village/taiga/houses/taiga_masons_house_1", m10), 2),
            (legacy("village/taiga/houses/taiga_weaponsmith_1", m10), 2),
            (legacy("village/taiga/houses/taiga_weaponsmith_2", m10), 2),
            (legacy("village/taiga/houses/taiga_temple_1", m10), 2),
            (legacy("village/taiga/houses/taiga_large_farm_1", fm), 6),
            (legacy("village/taiga/houses/taiga_large_farm_2", fm), 6),
            (legacy("village/taiga/houses/taiga_small_farm_1", m10), 1),
            (legacy("village/taiga/houses/taiga_animal_pen_1", m10), 2),
            (PoolElement::Empty, 6),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/taiga/zombie/houses",
        "village/taiga/terminators",
        vec![
            (legacy("village/taiga/zombie/houses/taiga_small_house_1", zt), 4),
            (legacy("village/taiga/zombie/houses/taiga_small_house_2", zt), 4),
            (legacy("village/taiga/zombie/houses/taiga_small_house_3", zt), 4),
            (legacy("village/taiga/zombie/houses/taiga_small_house_4", zt), 4),
            (legacy("village/taiga/zombie/houses/taiga_small_house_5", zt), 4),
            (legacy("village/taiga/zombie/houses/taiga_medium_house_1", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_medium_house_2", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_medium_house_3", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_medium_house_4", zt), 2),
            (legacy("village/taiga/houses/taiga_butcher_shop_1", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_tool_smith_1", zt), 2),
            (legacy("village/taiga/houses/taiga_fletcher_house_1", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_shepherds_house_1", zt), 2),
            (legacy("village/taiga/houses/taiga_armorer_house_1", zt), 1),
            (legacy("village/taiga/zombie/houses/taiga_fisher_cottage_1", zt), 2),
            (legacy("village/taiga/houses/taiga_tannery_1", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_cartographer_house_1", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_library_1", zt), 2),
            (legacy("village/taiga/houses/taiga_masons_house_1", zt), 2),
            (legacy("village/taiga/houses/taiga_weaponsmith_1", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_weaponsmith_2", zt), 2),
            (legacy("village/taiga/zombie/houses/taiga_temple_1", zt), 2),
            (legacy("village/taiga/houses/taiga_large_farm_1", zt), 6),
            (legacy("village/taiga/zombie/houses/taiga_large_farm_2", zt), 6),
            (legacy("village/taiga/houses/taiga_small_farm_1", zt), 1),
            (legacy("village/taiga/houses/taiga_animal_pen_1", zt), 2),
            (PoolElement::Empty, 6),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/taiga/terminators",
        "empty",
        vec![
            (legacy("village/plains/terminators/terminator_01", st), 1),
            (legacy("village/plains/terminators/terminator_02", st), 1),
            (legacy("village/plains/terminators/terminator_03", st), 1),
            (legacy("village/plains/terminators/terminator_04", st), 1),
        ],
        Projection::TerrainMatching,
    ));

    reg.register(StructurePool::new(
        "village/taiga/decor",
        "empty",
        vec![
            (legacy("village/taiga/taiga_lamp_post_1", n), 10),
            (legacy("village/taiga/taiga_decoration_1", n), 4),
            (legacy("village/taiga/taiga_decoration_2", n), 1),
            (legacy("village/taiga/taiga_decoration_3", n), 1),
            (legacy("village/taiga/taiga_decoration_4", n), 1),
            (legacy("village/taiga/taiga_decoration_5", n), 2),
            (legacy("village/taiga/taiga_decoration_6", n), 1),
            (feature("spruce"), 4),
            (feature("pine"), 4),
            (feature("pile_pumpkin"), 2),
            (feature("patch_taiga_grass"), 4),
            (feature("patch_berry_bush"), 1),
            (PoolElement::Empty, 4),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/taiga/zombie/decor",
        "empty",
        vec![
            (legacy("village/taiga/taiga_decoration_1", zt), 4),
            (legacy("village/taiga/taiga_decoration_2", zt), 1),
            (legacy("village/taiga/taiga_decoration_3", zt), 1),
            (legacy("village/taiga/taiga_decoration_4", zt), 1),
            (feature("spruce"), 4),
            (feature("pine"), 4),
            (feature("pile_pumpkin"), 2),
            (feature("patch_taiga_grass"), 4),
            (feature("patch_berry_bush"), 1),
            (PoolElement::Empty, 4),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/taiga/villagers",
        "empty",
        vec![
            (legacy("village/taiga/villagers/nitwit", n), 1),
            (legacy("village/taiga/villagers/baby", n), 1),
            (legacy("village/taiga/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));

    reg.register(StructurePool::new(
        "village/taiga/zombie/villagers",
        "empty",
        vec![
            (legacy("village/taiga/zombie/villagers/nitwit", n), 1),
            (legacy("village/taiga/zombie/villagers/unemployed", n), 10),
        ],
        Projection::Rigid,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_variants_register_exact_pool_counts() {
        let reg = build_all_village_pools();
        // empty + 6 common + 11 plains + 11 desert + 12 savanna + 11 snowy + 10 taiga = 62
        assert_eq!(reg.len(), 62);
        for v in [
            VillageVariant::Plains,
            VillageVariant::Desert,
            VillageVariant::Savanna,
            VillageVariant::Snowy,
            VillageVariant::Taiga,
        ] {
            let p = reg.get(start_pool_for_variant(v)).expect("start pool missing");
            assert!(p.element_count() > 0);
        }
        assert_eq!(reg.get("village/plains/town_centers").unwrap().element_count(), 204);
        assert_eq!(reg.get("village/desert/town_centers").unwrap().element_count(), 250);
        assert_eq!(reg.get("village/savanna/town_centers").unwrap().element_count(), 459);
        assert_eq!(reg.get("village/snowy/town_centers").unwrap().element_count(), 306);
        assert_eq!(reg.get("village/taiga/town_centers").unwrap().element_count(), 100);
    }

    #[test]
    fn all_template_ids_exist_in_client_jar_when_present() {
        let jar = r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar";
        let Ok(file) = std::fs::File::open(jar) else {
            return;
        };
        let mut zip = zip::ZipArchive::new(file).expect("open client.jar");
        let mut present = std::collections::HashSet::new();
        for i in 0..zip.len() {
            if let Ok(entry) = zip.by_index(i) {
                let Ok(name) = entry.name() else {
                    continue;
                };
                if let Some(rest) = name.strip_prefix("data/minecraft/structures/") {
                    if let Some(id) = rest.strip_suffix(".nbt") {
                        present.insert(id.to_string());
                    }
                }
            }
        }

        let reg = build_all_village_pools();
        let mut missing = Vec::new();
        for key in reg.keys() {
            let pool = reg.get(key).unwrap();
            for (elem, _w) in &pool.weighted_elements {
                if let Some(tid) = elem.template_id() {
                    if !present.contains(tid) {
                        missing.push((key.to_string(), tid.to_string()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing templates in client.jar: {missing:?}");
    }

    #[test]
    fn real_jar_jigsaw_generates_all_five_village_variants() {
        let jar = r"C:\Users\X\Documents\Antigravity\minecraft-1.16.1\jars\minecraft-1.16.1-client-obf.jar";
        let Some(mut mgr) = crate::structure_template::TemplateManager::open_jar_optional(jar) else {
            return;
        };
        for (idx, variant) in [
            VillageVariant::Plains,
            VillageVariant::Desert,
            VillageVariant::Savanna,
            VillageVariant::Snowy,
            VillageVariant::Taiga,
        ]
        .into_iter()
        .enumerate()
        {
            let mut crng = crate::rng::ChunkRandom::new();
            crng.set_carver_seed(12345 + idx as i64, 4, -6);
            let pieces = generate_village_pieces(
                variant,
                4,
                -6,
                crng.as_java_random_mut(),
                &mut mgr,
                |_x, _z| 64,
            );
            let streets = pieces.iter().filter(|p| p.template_id.contains("/streets/")).count();
            let houses = pieces.iter().filter(|p| p.template_id.contains("/houses/")).count();
            let term = pieces.iter().filter(|p| p.template_id.contains("/terminators/")).count();
            println!("{variant:?}: total={} streets={streets} houses={houses} terminators={term}", pieces.len());
            assert!(
                pieces.len() >= 10,
                "{variant:?} generated too few pieces: {}",
                pieces.len()
            );
            assert!(streets > 0, "{variant:?} had 0 streets");
            assert!(houses > 0, "{variant:?} had 0 houses (total={}, term={term})", pieces.len());
        }
    }
}
