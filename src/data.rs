// AUTO-GENERATED from vanilla game tables (item_pendulum / skill_lot / skill_type_lot).
// Every hash was extracted directly from the base .tbl bytes - do not hand-edit.

// (display name, string-hash id as stored in the .tbl)
pub type Trait = (&'static str, u32);

pub const MAINS: &[Trait] = &[
    ("Health", 0xF372F096),
    ("Stun Power", 0xCEB700EE),
    ("Critical Hit Rate", 0x8D78A19B),
    ("Weak Point DMG", 0x6B694D6D),
];

pub const TRAITS: &[Trait] = &[
    ("Aegis", 0xE0ABFDFE),
    ("ATK", 0x50079A1C),
    ("ATK Down Resistance", 0x4BF2E191),
    ("Autorevive", 0x95F3FA86),
    ("Berserker", 0x70395731),
    ("Blight Resistance", 0x9702860F),
    ("Break Assassin", 0xAC9674C1),
    ("Burn Resistance", 0x7C84A6B3),
    ("Cascade", 0x05F2ECDC),
    ("Charged Attack DMG", 0x1C360C63),
    ("Combo Booster", 0xF17850B9),
    ("Combo Finisher DMG", 0xA7A45F28),
    ("Concentrated Fire", 0xB360801D),
    ("Critical Hit DMG", 0xC0979A17),
    ("Critical Hit Rate", 0x8D78A19B),
    ("Darkflame Resistance", 0xDD4A701E),
    ("DEF Down Resistance", 0x66DE60B1),
    ("Dizzy Resistance", 0x3759A5B9),
    ("DMG Cap", 0xDC584F60),
    ("Dodge Payback", 0x7C2E4D64),
    ("Drain", 0x7CCFF74F),
    ("Enmity", 0x3F488339),
    ("Fast Learner", 0xF687C5EF),
    ("Firm Stance", 0xB6E31F76),
    ("Garrison", 0xE6CDBA9C),
    ("Glaciate Resistance", 0xFB572681),
    ("Glass Cannon", 0xA8A3163B),
    ("Greater Aegis", 0x48A95B8D),
    ("Guard Payback", 0x3C2B57B0),
    ("Guts", 0xE69A4694),
    ("Head Start", 0x1568E0E4),
    ("Held Under Resistance", 0x1DC9D7E7),
    ("HP", 0xF372F096),
    ("Improved Guard", 0x0AA20846),
    ("Improved Healing", 0x9389CC06),
    ("Injury to Insult", 0x4F1A3683),
    ("Less Is More", 0x82CE278D),
    ("Life on the Line", 0x8F502F0D),
    ("Linked Together", 0x3FEC5F80),
    ("Low Profile", 0xDC607D75),
    ("Lucky Charge", 0xC35B111B),
    ("Nimble Defense", 0x09AA7DB5),
    ("Nimble Onslaught", 0xD2C8E10A),
    ("Overdrive Assassin", 0xA9D17F55),
    ("Paralysis Resistance", 0x2242921F),
    ("Path to Mastery", 0x5E422AE5),
    ("Poison Resistance", 0x973B49AF),
    ("Potion Hoarder", 0x24883AF3),
    ("Power Hungry", 0xDC225C96),
    ("Precise Resilience", 0x29B292A8),
    ("Precise Wrath", 0x7EDD69D0),
    ("Provoke", 0x6018372B),
    ("Quick Charge", 0x84078CB0),
    ("Quick Cooldown", 0x318D12E9),
    ("Regen", 0x6085DA25),
    ("Rupie Tycoon", 0xC86F3082),
    ("Sandtomb Resistance", 0xD54F8CA7),
    ("SBA Sealed Resistance", 0xCFB48782),
    ("Skill Sealed Resistance", 0x50B453DD),
    ("Skilled Assault", 0xEAE321EB),
    ("Slow Resistance", 0xA2FA9685),
    ("Stamina", 0x2FC8FBFF),
    ("Steady Focus", 0x0053599E),
    ("Steel Nerves", 0x1470F860),
    ("Stronghold", 0x74AA75D6),
    ("Stun Power", 0xCEB700EE),
    ("Supplementary DMG", 0x57AB5B10),
    ("Throw DMG", 0x8D078597),
    ("Tyranny", 0x71F11A9B),
    ("Uplift", 0xB5FF9FD3),
    ("Weak Point DMG", 0x6B694D6D),
];

// (pendulum row Key hash, gacha_lot pool Key hash, MAINS index of this slot's family)
// The item NAME is fixed per family, so a stone can only go in a slot of its own main.
// Each family has exactly 3 droppable Legendary slots (one per pool).
pub const SLOTS: &[(u32, u32, usize)] = &[
    (0x09E6F629, 0xD2CCD4EC, 1),  // ITEM_25_0131  Dread         (Stun Power)
    (0x71173866, 0xD2CCD4EC, 2),  // ITEM_26_0131  Vitality      (Critical Hit Rate)
    (0x667EE1D3, 0xD2CCD4EC, 0),  // ITEM_27_0131  Fortification (Health)
    (0x202A0DB9, 0xD2CCD4EC, 3),  // ITEM_28_0131  Sequestration (Weak Point DMG)
    (0xBCDBC4B6, 0xFB27D2E3, 1),  // ITEM_25_0130  Dread
    (0x3EF6DEF5, 0xFB27D2E3, 2),  // ITEM_26_0130  Vitality
    (0xBE6124AD, 0xFB27D2E3, 0),  // ITEM_27_0130  Fortification
    (0x0BD373A4, 0xFB27D2E3, 3),  // ITEM_28_0130  Sequestration
    (0x3CB3EB94, 0xBD1CBF1C, 1),  // 3CB3EB94      Dread
    (0x31291925, 0xBD1CBF1C, 2),  // 31291925      Vitality
    (0xB359B5B2, 0xBD1CBF1C, 0),  // B359B5B2      Fortification
    (0xF6E684FA, 0xBD1CBF1C, 3),  // F6E684FA      Sequestration
];

// In-game wrightstone item name per MAINS index (name is fixed by family).
pub const STONE_NAMES: &[&str] = &[
    "Fortification Wrightstone", // 0 Health
    "Dread Wrightstone",         // 1 Stun Power
    "Vitality Wrightstone",      // 2 Critical Hit Rate
    "Sequestration Wrightstone", // 3 Weak Point DMG
];

// Droppable slots per family (all 4 families have the same count).
pub const PER_TYPE: usize = 3;

pub const RATE_GROUP: u32 = 0x67716D8A;
pub const POOLS: &[u32] = &[0xD2CCD4EC, 0xFB27D2E3, 0xBD1CBF1C];

