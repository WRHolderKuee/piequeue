//! ZSG / ZRSG seed filter rules, presets, and matrix column definitions.

use serde::{Deserialize, Serialize};

/// Per-column filter rule mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FilterMode {
    #[default]
    Any,
    Require,
    Exclude,
}

impl FilterMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Any => Self::Require,
            Self::Require => Self::Exclude,
            Self::Exclude => Self::Any,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any",
            Self::Require => "Require",
            Self::Exclude => "Exclude",
        }
    }

    pub fn short_symbol(self) -> &'static str {
        match self {
            Self::Any => "·",
            Self::Require => "+",
            Self::Exclude => "−",
        }
    }

    #[inline]
    pub fn matches(self, present: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Require => present,
            Self::Exclude => !present,
        }
    }
}

/// All 20 Seed Matrix columns tracked by PieQueue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ColumnId {
    Furnace = 0,
    LikelyBlacksmith = 1,
    Campfire = 2,
    TundraVillage = 3,
    TaigaVillage = 4,
    SnowBiome = 5,
    Igloo = 6,
    ElderGuardian = 7,
    Monument = 8,
    BuriedTreasure = 9,
    BeachBiome = 10,
    ParticlesLavaOrCrying = 11,
    LavaNearby = 12,
    CryingObsidianNearby = 13,
    RuinedPortal = 14,
    ChestEntitySpike = 15,
    Shipwreck = 16,
    DesertPyramid = 17,
    JungleTemple = 18,
    PillagerOutpost = 19,
}

impl ColumnId {
    pub const COUNT: usize = 20;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Furnace,
        Self::LikelyBlacksmith,
        Self::Campfire,
        Self::TundraVillage,
        Self::TaigaVillage,
        Self::SnowBiome,
        Self::Igloo,
        Self::ElderGuardian,
        Self::Monument,
        Self::BuriedTreasure,
        Self::BeachBiome,
        Self::ParticlesLavaOrCrying,
        Self::LavaNearby,
        Self::CryingObsidianNearby,
        Self::RuinedPortal,
        Self::ChestEntitySpike,
        Self::Shipwreck,
        Self::DesertPyramid,
        Self::JungleTemple,
        Self::PillagerOutpost,
    ];

    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn bit(self) -> u32 {
        1u32 << (self as u8)
    }

    pub fn def(self) -> &'static ColumnDef {
        &COLUMNS[self.index()]
    }
}

/// Display metadata for a single horizontal Seed Matrix column.
#[derive(Clone, Copy, Debug)]
pub struct ColumnDef {
    pub id: ColumnId,
    pub short_header: &'static str,
    pub full_label: &'static str,
    pub tooltip: &'static str,
    pub is_biome_tag: bool,
    /// Bright color when feature/tag is present (green = positive, white/cyan/amber = tag).
    pub active_rgb: [u8; 3],
    /// Dimmed color when detected outside tight pie-chart RD threshold.
    pub dim_rgb: [u8; 3],
}

const GREEN_POS: [u8; 3] = [34, 197, 94]; // #22C55E
const GREEN_DIM: [u8; 3] = [20, 83, 45];
const WHITE_TAG: [u8; 3] = [255, 255, 255]; // #FFFFFF
const WHITE_DIM: [u8; 3] = [90, 90, 90];
const CYAN_TAG: [u8; 3] = [125, 211, 252]; // #7DD3FC
const CYAN_DIM: [u8; 3] = [38, 78, 99];
const AMBER_TAG: [u8; 3] = [250, 204, 21]; // #FACC15
const AMBER_DIM: [u8; 3] = [96, 76, 10];

/// Canonical descriptor table matching `ColumnId` discriminant order.
pub const COLUMNS: [ColumnDef; ColumnId::COUNT] = [
    ColumnDef {
        id: ColumnId::Furnace,
        short_header: "FUR",
        full_label: "Furnace",
        tooltip: "Tickable furnace block entity spike within furnace RD (blacksmith/snowy house/igloo).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::LikelyBlacksmith,
        short_header: "BS",
        full_label: "Likely Blacksmith",
        tooltip: "Furnace spike consistent with plains/desert weaponsmith (not excluded by tundra/igloo).",
        is_biome_tag: false,
        active_rgb: [0, 230, 118],
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::Campfire,
        short_header: "CMP",
        full_label: "Campfire",
        tooltip: "Campfire block entity present within campfire RD (commonly taiga village).",
        is_biome_tag: true,
        active_rgb: AMBER_TAG,
        dim_rgb: AMBER_DIM,
    },
    ColumnDef {
        id: ColumnId::TundraVillage,
        short_header: "TV",
        full_label: "Tundra Village",
        tooltip: "Snowy tundra village near spawn (regular houses contain furnaces).",
        is_biome_tag: true,
        active_rgb: WHITE_TAG,
        dim_rgb: WHITE_DIM,
    },
    ColumnDef {
        id: ColumnId::TaigaVillage,
        short_header: "TAV",
        full_label: "Taiga Village",
        tooltip: "Taiga or snowy taiga village near spawn (often contains campfires).",
        is_biome_tag: true,
        active_rgb: WHITE_TAG,
        dim_rgb: WHITE_DIM,
    },
    ColumnDef {
        id: ColumnId::SnowBiome,
        short_header: "SNO",
        full_label: "Snow Biome",
        tooltip: "Snowy tundra, snowy taiga, ice spikes, or snowy mountains near spawn.",
        is_biome_tag: true,
        active_rgb: WHITE_TAG,
        dim_rgb: WHITE_DIM,
    },
    ColumnDef {
        id: ColumnId::Igloo,
        short_header: "IGL",
        full_label: "Igloo",
        tooltip: "Igloo near spawn (always contains a furnace; 50% chance of basement).",
        is_biome_tag: true,
        active_rgb: WHITE_TAG,
        dim_rgb: WHITE_DIM,
    },
    ColumnDef {
        id: ColumnId::ElderGuardian,
        short_header: "EG",
        full_label: "Elder Guardian",
        tooltip: "Elder Guardian entity spike (3 per Ocean Monument).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::Monument,
        short_header: "MON",
        full_label: "Ocean Monument",
        tooltip: "Valid Ocean Monument placement within monument RD.",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::BuriedTreasure,
        short_header: "BT",
        full_label: "Buried Treasure",
        tooltip: "Buried treasure chest (`nextFloat() < 0.01`, salt 10387320) near spawn.",
        is_biome_tag: false,
        active_rgb: [0, 230, 118],
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::BeachBiome,
        short_header: "BCH",
        full_label: "Beach Biome",
        tooltip: "Beach or snowy beach biome near spawn (valid for Buried Treasure).",
        is_biome_tag: true,
        active_rgb: CYAN_TAG,
        dim_rgb: CYAN_DIM,
    },
    ColumnDef {
        id: ColumnId::ParticlesLavaOrCrying,
        short_header: "PRT",
        full_label: "Particles (Lava/Crying)",
        tooltip: "Local animateTick particle emitters from lava or crying obsidian within particle radius.",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::LavaNearby,
        short_header: "LAV",
        full_label: "Lava Nearby",
        tooltip: "Lava blocks near spawn (surface pool, blacksmith, or ruined portal).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::CryingObsidianNearby,
        short_header: "CRY",
        full_label: "Crying Obsidian",
        tooltip: "Crying obsidian blocks near spawn (ruined portal 15% per obsidian block).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::RuinedPortal,
        short_header: "RP",
        full_label: "Ruined Portal",
        tooltip: "Ruined portal structure near spawn.",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::ChestEntitySpike,
        short_header: "CHS",
        full_label: "Chest Spike",
        tooltip: "Block entity renderer chest spike in entities pie chart (BT/shipwreck/village/temple).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::Shipwreck,
        short_header: "SHP",
        full_label: "Shipwreck",
        tooltip: "Shipwreck structure near spawn (wood + supply/food/treasure chests).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::DesertPyramid,
        short_header: "DT",
        full_label: "Desert Pyramid",
        tooltip: "Desert temple/pyramid near spawn (TNT + 4 loot chests).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::JungleTemple,
        short_header: "JT",
        full_label: "Jungle Temple",
        tooltip: "Jungle pyramid/temple near spawn.",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::PillagerOutpost,
        short_header: "OUT",
        full_label: "Pillager Outpost",
        tooltip: "Pillager outpost near spawn (excluding villages within 10 chunks).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
];

pub fn column_def(id: ColumnId) -> &'static ColumnDef {
    id.def()
}

/// Built-in ZRSG / ZSG filter presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum FilterPreset {
    #[default]
    AllSeeds,
    TwoRdBlacksmithNoTundraIgloo,
    BlacksmithMonument,
    BuriedTreasureBeach,
    RuinedPortalLavaCrying,
    VillageBlacksmith,
    Custom,
}

impl FilterPreset {
    pub const ALL: &'static [Self] = &[
        Self::AllSeeds,
        Self::TwoRdBlacksmithNoTundraIgloo,
        Self::BlacksmithMonument,
        Self::BuriedTreasureBeach,
        Self::RuinedPortalLavaCrying,
        Self::VillageBlacksmith,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AllSeeds => "All Seeds",
            Self::TwoRdBlacksmithNoTundraIgloo => "2RD Blacksmith (no tundra/igloo)",
            Self::BlacksmithMonument => "Blacksmith + Monument",
            Self::BuriedTreasureBeach => "Buried Treasure (beach)",
            Self::RuinedPortalLavaCrying => "Ruined Portal + Lava/Crying",
            Self::VillageBlacksmith => "Village + Blacksmith",
            Self::Custom => "Custom",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::AllSeeds => "No filter rules applied — show every scanned seed.",
            Self::TwoRdBlacksmithNoTundraIgloo => {
                "Require Furnace + Likely Blacksmith, exclude Snowy Tundra Village & Igloo."
            }
            Self::BlacksmithMonument => {
                "Require Likely Blacksmith + Ocean Monument / Elder Guardian."
            }
            Self::BuriedTreasureBeach => {
                "Require Buried Treasure + Beach biome + Chest entity spike."
            }
            Self::RuinedPortalLavaCrying => {
                "Require Ruined Portal + Lava/Crying Obsidian particles."
            }
            Self::VillageBlacksmith => {
                "Require Furnace + Likely Blacksmith (excludes campfire/taiga-only hits)."
            }
            Self::Custom => "User-customized per-column filter rules.",
        }
    }
}

/// Complete per-column filter state for ZRSG/ZSG seed matrix filtering.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeedFilter {
    pub preset: FilterPreset,
    pub furnace: FilterMode,
    pub likely_blacksmith: FilterMode,
    pub campfire: FilterMode,
    pub tundra_village: FilterMode,
    pub taiga_village: FilterMode,
    pub snow_biome: FilterMode,
    pub igloo: FilterMode,
    pub elder_guardian: FilterMode,
    pub monument: FilterMode,
    pub buried_treasure: FilterMode,
    pub beach_biome: FilterMode,
    pub particles_lava_or_crying: FilterMode,
    pub lava_nearby: FilterMode,
    pub crying_obsidian_nearby: FilterMode,
    pub ruined_portal: FilterMode,
    pub chest_entity_spike: FilterMode,
    pub shipwreck: FilterMode,
    pub desert_pyramid: FilterMode,
    pub jungle_temple: FilterMode,
    pub pillager_outpost: FilterMode,
    pub min_positive_hits: u32,
    pub only_matches: bool,
}

impl Default for SeedFilter {
    fn default() -> Self {
        Self::from_preset(FilterPreset::AllSeeds)
    }
}

impl SeedFilter {
    pub fn from_preset(preset: FilterPreset) -> Self {
        let mut f = Self {
            preset,
            furnace: FilterMode::Any,
            likely_blacksmith: FilterMode::Any,
            campfire: FilterMode::Any,
            tundra_village: FilterMode::Any,
            taiga_village: FilterMode::Any,
            snow_biome: FilterMode::Any,
            igloo: FilterMode::Any,
            elder_guardian: FilterMode::Any,
            monument: FilterMode::Any,
            buried_treasure: FilterMode::Any,
            beach_biome: FilterMode::Any,
            particles_lava_or_crying: FilterMode::Any,
            lava_nearby: FilterMode::Any,
            crying_obsidian_nearby: FilterMode::Any,
            ruined_portal: FilterMode::Any,
            chest_entity_spike: FilterMode::Any,
            shipwreck: FilterMode::Any,
            desert_pyramid: FilterMode::Any,
            jungle_temple: FilterMode::Any,
            pillager_outpost: FilterMode::Any,
            min_positive_hits: 0,
            only_matches: true,
        };
        match preset {
            FilterPreset::AllSeeds => {}
            FilterPreset::TwoRdBlacksmithNoTundraIgloo => {
                f.furnace = FilterMode::Require;
                f.likely_blacksmith = FilterMode::Require;
                f.tundra_village = FilterMode::Exclude;
                f.igloo = FilterMode::Exclude;
            }
            FilterPreset::BlacksmithMonument => {
                f.likely_blacksmith = FilterMode::Require;
                f.monument = FilterMode::Require;
                f.elder_guardian = FilterMode::Require;
            }
            FilterPreset::BuriedTreasureBeach => {
                f.buried_treasure = FilterMode::Require;
                f.beach_biome = FilterMode::Require;
                f.chest_entity_spike = FilterMode::Require;
            }
            FilterPreset::RuinedPortalLavaCrying => {
                f.ruined_portal = FilterMode::Require;
                f.particles_lava_or_crying = FilterMode::Require;
            }
            FilterPreset::VillageBlacksmith => {
                f.furnace = FilterMode::Require;
                f.likely_blacksmith = FilterMode::Require;
                f.campfire = FilterMode::Exclude;
            }
            FilterPreset::Custom => {}
        }
        f
    }

    pub fn apply_preset(&mut self, preset: FilterPreset) {
        let only_matches = self.only_matches;
        *self = Self::from_preset(preset);
        self.only_matches = only_matches;
    }

    pub fn get(&self, col: ColumnId) -> FilterMode {
        match col {
            ColumnId::Furnace => self.furnace,
            ColumnId::LikelyBlacksmith => self.likely_blacksmith,
            ColumnId::Campfire => self.campfire,
            ColumnId::TundraVillage => self.tundra_village,
            ColumnId::TaigaVillage => self.taiga_village,
            ColumnId::SnowBiome => self.snow_biome,
            ColumnId::Igloo => self.igloo,
            ColumnId::ElderGuardian => self.elder_guardian,
            ColumnId::Monument => self.monument,
            ColumnId::BuriedTreasure => self.buried_treasure,
            ColumnId::BeachBiome => self.beach_biome,
            ColumnId::ParticlesLavaOrCrying => self.particles_lava_or_crying,
            ColumnId::LavaNearby => self.lava_nearby,
            ColumnId::CryingObsidianNearby => self.crying_obsidian_nearby,
            ColumnId::RuinedPortal => self.ruined_portal,
            ColumnId::ChestEntitySpike => self.chest_entity_spike,
            ColumnId::Shipwreck => self.shipwreck,
            ColumnId::DesertPyramid => self.desert_pyramid,
            ColumnId::JungleTemple => self.jungle_temple,
            ColumnId::PillagerOutpost => self.pillager_outpost,
        }
    }

    pub fn set(&mut self, col: ColumnId, mode: FilterMode) {
        match col {
            ColumnId::Furnace => self.furnace = mode,
            ColumnId::LikelyBlacksmith => self.likely_blacksmith = mode,
            ColumnId::Campfire => self.campfire = mode,
            ColumnId::TundraVillage => self.tundra_village = mode,
            ColumnId::TaigaVillage => self.taiga_village = mode,
            ColumnId::SnowBiome => self.snow_biome = mode,
            ColumnId::Igloo => self.igloo = mode,
            ColumnId::ElderGuardian => self.elder_guardian = mode,
            ColumnId::Monument => self.monument = mode,
            ColumnId::BuriedTreasure => self.buried_treasure = mode,
            ColumnId::BeachBiome => self.beach_biome = mode,
            ColumnId::ParticlesLavaOrCrying => self.particles_lava_or_crying = mode,
            ColumnId::LavaNearby => self.lava_nearby = mode,
            ColumnId::CryingObsidianNearby => self.crying_obsidian_nearby = mode,
            ColumnId::RuinedPortal => self.ruined_portal = mode,
            ColumnId::ChestEntitySpike => self.chest_entity_spike = mode,
            ColumnId::Shipwreck => self.shipwreck = mode,
            ColumnId::DesertPyramid => self.desert_pyramid = mode,
            ColumnId::JungleTemple => self.jungle_temple = mode,
            ColumnId::PillagerOutpost => self.pillager_outpost = mode,
        }
        self.preset = self.detect_preset();
    }

    pub fn cycle(&mut self, col: ColumnId) {
        let next = self.get(col).cycle();
        self.set(col, next);
    }

    pub fn clear_all(&mut self) {
        self.apply_preset(FilterPreset::AllSeeds);
    }

    pub fn active_rule_count(&self) -> usize {
        ColumnId::ALL
            .iter()
            .filter(|&&c| self.get(c) != FilterMode::Any)
            .count()
            + usize::from(self.min_positive_hits > 0)
    }

    /// Detect if the current rule set matches a built-in preset, else `Custom`.
    pub fn detect_preset(&self) -> FilterPreset {
        for &p in FilterPreset::ALL {
            if p == FilterPreset::Custom {
                continue;
            }
            let cand = Self::from_preset(p);
            if self.rules_equal(&cand) {
                return p;
            }
        }
        FilterPreset::Custom
    }

    fn rules_equal(&self, other: &Self) -> bool {
        self.min_positive_hits == other.min_positive_hits
            && ColumnId::ALL
                .iter()
                .all(|&c| self.get(c) == other.get(c))
    }

    /// Fast bitmask matching against compact 20-bit column feature flags.
    #[inline]
    pub fn matches_bits(&self, bits: u32) -> bool {
        let (req, exc) = self.masks();
        if (bits & req) != req {
            return false;
        }
        if (bits & exc) != 0 {
            return false;
        }
        if self.min_positive_hits > 0 {
            let pos = (bits & POSITIVE_FEATURE_MASK).count_ones();
            if pos < self.min_positive_hits {
                return false;
            }
        }
        true
    }

    /// Match directly against an `mc116::SeedReport`.
    #[inline]
    pub fn matches(&self, report: &mc116::SeedReport) -> bool {
        self.matches_bits(row_bits(report))
    }

    /// Precompute `(require_mask, exclude_mask)` for ultra-fast batch filtering.
    #[inline]
    pub fn masks(&self) -> (u32, u32) {
        let mut req = 0u32;
        let mut exc = 0u32;
        for col in ColumnId::ALL {
            match self.get(col) {
                FilterMode::Any => {}
                FilterMode::Require => req |= col.bit(),
                FilterMode::Exclude => exc |= col.bit(),
            }
        }
        (req, exc)
    }
}

/// Evaluate a single matrix column flag from an `mc116::SeedReport`.
#[inline]
pub fn column_value(report: &mc116::SeedReport, col: ColumnId) -> bool {
    let f = &report.features;
    match col {
        ColumnId::Furnace => f.furnace,
        ColumnId::LikelyBlacksmith => f.likely_blacksmith,
        ColumnId::Campfire => f.campfire,
        ColumnId::TundraVillage => f.tundra_village,
        ColumnId::TaigaVillage => f.taiga_village,
        ColumnId::SnowBiome => f.snow_biome,
        ColumnId::Igloo => f.igloo,
        ColumnId::ElderGuardian => f.elder_guardian,
        ColumnId::Monument => f.monument,
        ColumnId::BuriedTreasure => f.buried_treasure,
        ColumnId::BeachBiome => f.beach_biome,
        ColumnId::ParticlesLavaOrCrying => f.particles_lava_or_crying,
        ColumnId::LavaNearby => f.lava_nearby,
        ColumnId::CryingObsidianNearby => f.crying_obsidian_nearby,
        ColumnId::RuinedPortal => f.ruined_portal,
        ColumnId::ChestEntitySpike => f.chest_entity_spike,
        ColumnId::Shipwreck => f.shipwreck,
        ColumnId::DesertPyramid => f.desert_pyramid,
        ColumnId::JungleTemple => f.jungle_temple,
        ColumnId::PillagerOutpost => f.pillager_outpost,
    }
}

/// Pack all 20 Seed Matrix column booleans from an `mc116::SeedReport` into a compact `u32`.
#[inline]
pub fn row_bits(report: &mc116::SeedReport) -> u32 {
    let f = &report.features;
    let mut bits = 0u32;
    if f.furnace {
        bits |= ColumnId::Furnace.bit();
    }
    if f.likely_blacksmith {
        bits |= ColumnId::LikelyBlacksmith.bit();
    }
    if f.campfire {
        bits |= ColumnId::Campfire.bit();
    }
    if f.tundra_village {
        bits |= ColumnId::TundraVillage.bit();
    }
    if f.taiga_village {
        bits |= ColumnId::TaigaVillage.bit();
    }
    if f.snow_biome {
        bits |= ColumnId::SnowBiome.bit();
    }
    if f.igloo {
        bits |= ColumnId::Igloo.bit();
    }
    if f.elder_guardian {
        bits |= ColumnId::ElderGuardian.bit();
    }
    if f.monument {
        bits |= ColumnId::Monument.bit();
    }
    if f.buried_treasure {
        bits |= ColumnId::BuriedTreasure.bit();
    }
    if f.beach_biome {
        bits |= ColumnId::BeachBiome.bit();
    }
    if f.particles_lava_or_crying {
        bits |= ColumnId::ParticlesLavaOrCrying.bit();
    }
    if f.lava_nearby {
        bits |= ColumnId::LavaNearby.bit();
    }
    if f.crying_obsidian_nearby {
        bits |= ColumnId::CryingObsidianNearby.bit();
    }
    if f.ruined_portal {
        bits |= ColumnId::RuinedPortal.bit();
    }
    if f.chest_entity_spike {
        bits |= ColumnId::ChestEntitySpike.bit();
    }
    if f.shipwreck {
        bits |= ColumnId::Shipwreck.bit();
    }
    if f.desert_pyramid {
        bits |= ColumnId::DesertPyramid.bit();
    }
    if f.jungle_temple {
        bits |= ColumnId::JungleTemple.bit();
    }
    if f.pillager_outpost {
        bits |= ColumnId::PillagerOutpost.bit();
    }
    bits
}

/// Bitmask covering all positive (green) feature columns (excludes biome/campfire tags).
pub const POSITIVE_FEATURE_MASK: u32 = {
    let mut m = 0u32;
    let mut i = 0;
    while i < ColumnId::COUNT {
        if !COLUMNS[i].is_biome_tag {
            m |= 1u32 << i;
        }
        i += 1;
    }
    m
};

/// Count how many positive (green) features are set in a 20-bit row mask.
#[inline]
pub fn count_positive_hits(bits: u32) -> u8 {
    (bits & POSITIVE_FEATURE_MASK).count_ones() as u8
}
