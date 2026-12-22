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

/// The 5 pure F3+Shift Pie Chart columns displayed in the Seed Matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ColumnId {
    Furnace = 0,
    Campfire = 1,
    ElderGuardian = 2,
    ParticlesLavaOrCrying = 3,
    ChestEntitySpike = 4,
}

impl ColumnId {
    pub const COUNT: usize = 5;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Furnace,
        Self::Campfire,
        Self::ElderGuardian,
        Self::ParticlesLavaOrCrying,
        Self::ChestEntitySpike,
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
const AMBER_TAG: [u8; 3] = [250, 204, 21]; // #FACC15
const AMBER_DIM: [u8; 3] = [96, 76, 10];

/// Canonical descriptor table matching `ColumnId` discriminant order (5 pie charts only).
pub const COLUMNS: [ColumnDef; ColumnId::COUNT] = [
    ColumnDef {
        id: ColumnId::Furnace,
        short_header: "FUR",
        full_label: "Furnace",
        tooltip: "root.tick.level.entities.blockEntities → furnace (FOV-independent tickable BE).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::Campfire,
        short_header: "CMP",
        full_label: "Campfire",
        tooltip: "root.tick.level.entities.blockEntities → campfire (FOV-independent; filters taiga villages).",
        is_biome_tag: true,
        active_rgb: AMBER_TAG,
        dim_rgb: AMBER_DIM,
    },
    ColumnDef {
        id: ColumnId::ElderGuardian,
        short_header: "EG",
        full_label: "Elder Guardian",
        tooltip: "root.gameRenderer.level.entities → entities → Elder Guardian (3 per Ocean Monument).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::ParticlesLavaOrCrying,
        short_header: "PRT",
        full_label: "Particles",
        tooltip: "PREVIEW-ONLY binary check (Front/Back FOV + F5): particles present or not (never spoils which block/entity emitted them).",
        is_biome_tag: false,
        active_rgb: GREEN_POS,
        dim_rgb: GREEN_DIM,
    },
    ColumnDef {
        id: ColumnId::ChestEntitySpike,
        short_header: "ENT",
        full_label: "Entities",
        tooltip: "PREVIEW-ONLY check (Front/Back FOV + F5): root.gameRenderer.level.entities — blockentities slice spike % vs total entities.",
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
            FilterPreset::TwoRdBlacksmithNoTundraIgloo => "2RD Furnace (no tundra/igloo)",
            FilterPreset::BlacksmithMonument => "Furnace + Monument",
            FilterPreset::BuriedTreasureBeach => "Buried Treasure (beach)",
            FilterPreset::RuinedPortalLavaCrying => "Ruined Portal + Lava/Crying",
            FilterPreset::VillageBlacksmith => "Furnace (no campfire)",
            FilterPreset::Custom => "Custom",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::AllSeeds => "No filter rules applied — show every scanned seed.",
            Self::TwoRdBlacksmithNoTundraIgloo => {
                "Require Furnace pie-chart spike, exclude Snowy Tundra Village & Igloo."
            }
            Self::BlacksmithMonument => {
                "Require Furnace pie-chart spike + Ocean Monument / Elder Guardian."
            }
            Self::BuriedTreasureBeach => {
                "Require Buried Treasure + Beach biome + Chest entity spike."
            }
            Self::RuinedPortalLavaCrying => {
                "Require Ruined Portal + Lava/Crying Obsidian particles."
            }
            Self::VillageBlacksmith => {
                "Require Furnace pie-chart spike (excludes campfire/taiga hits)."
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
                f.tundra_village = FilterMode::Exclude;
                f.igloo = FilterMode::Exclude;
            }
            FilterPreset::BlacksmithMonument => {
                f.furnace = FilterMode::Require;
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
            ColumnId::Campfire => self.campfire,
            ColumnId::ElderGuardian => self.elder_guardian,
            ColumnId::ParticlesLavaOrCrying => self.particles_lava_or_crying,
            ColumnId::ChestEntitySpike => self.chest_entity_spike,
        }
    }

    pub fn set(&mut self, col: ColumnId, mode: FilterMode) {
        match col {
            ColumnId::Furnace => self.furnace = mode,
            ColumnId::Campfire => self.campfire = mode,
            ColumnId::ElderGuardian => self.elder_guardian = mode,
            ColumnId::ParticlesLavaOrCrying => self.particles_lava_or_crying = mode,
            ColumnId::ChestEntitySpike => self.chest_entity_spike = mode,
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

    /// Fast bitmask matching against compact 19-bit column feature flags.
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

/// Evaluate a single pie-chart matrix column flag from an `mc116::SeedReport`.
#[inline]
pub fn column_value(report: &mc116::SeedReport, col: ColumnId) -> bool {
    let f = &report.features;
    match col {
        ColumnId::Furnace => f.furnace,
        ColumnId::Campfire => f.campfire,
        ColumnId::ElderGuardian => f.elder_guardian,
        ColumnId::ParticlesLavaOrCrying => f.particles_lava_or_crying,
        ColumnId::ChestEntitySpike => f.chest_entity_spike,
    }
}

/// Pack all 5 pie-chart Matrix column booleans from an `mc116::SeedReport` into a compact `u32`.
#[inline]
pub fn row_bits(report: &mc116::SeedReport) -> u32 {
    let f = &report.features;
    let mut bits = 0u32;
    if f.furnace {
        bits |= ColumnId::Furnace.bit();
    }
    if f.campfire {
        bits |= ColumnId::Campfire.bit();
    }
    if f.elder_guardian {
        bits |= ColumnId::ElderGuardian.bit();
    }
    if f.particles_lava_or_crying {
        bits |= ColumnId::ParticlesLavaOrCrying.bit();
    }
    if f.chest_entity_spike {
        bits |= ColumnId::ChestEntitySpike.bit();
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

/// Count how many positive (green) features are set in a 19-bit row mask.
#[inline]
pub fn count_positive_hits(bits: u32) -> u8 {
    (bits & POSITIVE_FEATURE_MASK).count_ones() as u8
}
