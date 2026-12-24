//! What things are worth, in coins: Shion is stronger the less she carries, Jo'on's trades show it.
//!
//! An item's worth is how hard it is to come by: what it is made of, how rare it is, whether more
//! can ever be had (renewable), and whether anything crafts it. An item nothing crafts and the
//! world never makes again (gilded blackstone, a heavy core) is dear; once a machine can make it,
//! list it in `TECH_MADE` and it is priced as the renewable thing it has become.
//!
//! The same file is in Alice Dolls (`native-sdk/src/value.rs`): change both.

use mod_api::{Compound, Tag};

/// Worth of one item, by exact id. Rows are (id, coins, renewable, craftable).
pub const PRICES: &[(&str, f32, bool, bool)] = &[
    // Earth and wood: next to nothing.
    ("minecraft:dirt", 0.01, true, false),
    ("minecraft:cobblestone", 0.01, true, false),
    ("minecraft:cobbled_deepslate", 0.01, true, false),
    ("minecraft:netherrack", 0.01, true, false),
    ("minecraft:stone", 0.02, true, true),
    ("minecraft:sand", 0.02, true, false),
    ("minecraft:gravel", 0.02, true, false),
    ("minecraft:stick", 0.02, true, true),
    ("minecraft:torch", 0.1, true, true),
    // Ores and what they give.
    ("minecraft:coal", 0.5, true, false),
    ("minecraft:copper_ingot", 0.5, true, true),
    ("minecraft:raw_copper", 0.4, false, false),
    ("minecraft:raw_iron", 2.5, false, false),
    ("minecraft:iron_ingot", 3.0, true, true),
    ("minecraft:iron_nugget", 0.33, true, true),
    ("minecraft:iron_block", 27.0, true, true),
    ("minecraft:raw_gold", 5.0, false, false),
    ("minecraft:gold_ingot", 6.0, true, true),
    ("minecraft:gold_nugget", 0.66, true, true),
    ("minecraft:gold_block", 54.0, true, true),
    ("minecraft:redstone", 0.5, true, false),
    ("minecraft:lapis_lazuli", 1.0, true, false),
    ("minecraft:quartz", 1.0, false, false),
    ("minecraft:amethyst_shard", 2.0, true, false),
    ("minecraft:emerald", 10.0, true, false),
    ("minecraft:emerald_block", 90.0, true, true),
    ("minecraft:diamond", 40.0, false, false),
    ("minecraft:diamond_block", 360.0, false, true),
    ("minecraft:ancient_debris", 150.0, false, false),
    ("minecraft:netherite_scrap", 150.0, false, true),
    ("minecraft:netherite_ingot", 650.0, false, true),
    ("minecraft:netherite_block", 5850.0, false, true),
    // Mob drops.
    ("minecraft:ender_pearl", 5.0, true, false),
    ("minecraft:blaze_rod", 6.0, true, false),
    ("minecraft:ghast_tear", 20.0, true, false),
    ("minecraft:shulker_shell", 60.0, true, false),
    ("minecraft:phantom_membrane", 8.0, true, false),
    ("minecraft:rabbit_foot", 8.0, true, false),
    ("minecraft:dragon_breath", 40.0, true, false),
    ("minecraft:wither_skeleton_skull", 250.0, true, false),
    ("minecraft:nether_star", 1500.0, true, false),
    ("minecraft:totem_of_undying", 300.0, true, false),
    ("minecraft:echo_shard", 80.0, false, false),
    ("minecraft:heart_of_the_sea", 500.0, false, false),
    ("minecraft:nautilus_shell", 30.0, true, false),
    ("minecraft:breeze_rod", 15.0, true, false),
    // Found, never made: the world has only so many.
    ("minecraft:gilded_blackstone", 200.0, false, false),
    ("minecraft:enchanted_golden_apple", 1200.0, false, false),
    ("minecraft:heavy_core", 1500.0, false, false),
    ("minecraft:elytra", 2000.0, false, false),
    ("minecraft:dragon_egg", 5000.0, false, false),
    ("minecraft:dragon_head", 800.0, false, false),
    ("minecraft:sniffer_egg", 400.0, false, false),
    ("minecraft:budding_amethyst", 5000.0, false, false),
    ("minecraft:spawner", 5000.0, false, false),
    ("minecraft:trial_spawner", 5000.0, false, false),
    ("minecraft:reinforced_deepslate", 3000.0, false, false),
    ("minecraft:sponge", 80.0, false, false),
    ("minecraft:wet_sponge", 80.0, false, false),
    ("minecraft:saddle", 150.0, false, false),
    ("minecraft:name_tag", 100.0, true, false),
    ("minecraft:trident", 600.0, true, false),
    ("minecraft:chainmail_helmet", 60.0, true, false),
    ("minecraft:chainmail_chestplate", 100.0, true, false),
    ("minecraft:chainmail_leggings", 90.0, true, false),
    ("minecraft:chainmail_boots", 50.0, true, false),
    ("minecraft:iron_horse_armor", 80.0, false, false),
    ("minecraft:golden_horse_armor", 120.0, false, false),
    ("minecraft:diamond_horse_armor", 300.0, false, false),
    ("minecraft:trial_key", 50.0, true, false),
    ("minecraft:ominous_trial_key", 200.0, true, false),
    ("minecraft:ominous_bottle", 30.0, true, false),
    // Made of the dear things above.
    ("minecraft:golden_apple", 60.0, true, true),
    ("minecraft:beacon", 1600.0, true, true),
    ("minecraft:conduit", 4200.0, false, true),
    ("minecraft:end_crystal", 70.0, true, true),
    ("minecraft:mace", 1600.0, false, true),
    ("minecraft:recovery_compass", 700.0, false, true),
    ("minecraft:shulker_box", 125.0, true, true),
    ("minecraft:experience_bottle", 10.0, true, false),
    ("minecraft:enchanting_table", 85.0, false, true),
    ("minecraft:anvil", 95.0, true, true),
    ("minecraft:turtle_helmet", 150.0, true, true),
    ("minecraft:spyglass", 4.0, true, true),
    ("minecraft:lodestone", 660.0, false, true),
];

/// Worth by the end of an id, for whole families. First match wins.
pub const FAMILIES: &[(&str, f32, bool, bool)] = &[
    ("_smithing_template", 150.0, false, false),
    ("_pottery_sherd", 25.0, false, false),
    ("_banner_pattern", 20.0, true, true),
    ("_shulker_box", 125.0, true, true),
    ("_head", 100.0, true, false),
    ("_skull", 100.0, true, false),
];

/// Worth by the start of an id: the ores' tools and armour. First match wins.
pub const MATERIALS: &[(&str, f32, bool, bool)] = &[
    ("minecraft:netherite_", 700.0, false, true),
    ("minecraft:diamond_", 160.0, false, true),
    ("minecraft:golden_", 30.0, true, true),
    ("minecraft:iron_", 15.0, true, true),
    ("minecraft:music_disc_", 100.0, false, false),
    ("minecraft:leather_", 2.0, true, true),
    ("minecraft:stone_", 0.1, true, true),
    ("minecraft:wooden_", 0.1, true, true),
];

/// Things a machine of ours makes after all: priced as though renewable and craftable.
pub const TECH_MADE: &[&str] = &[];

/// Anything not listed: vanilla things are cheap; another mod's (dolls, machines, Touhou items) a little dearer.
const VANILLA: f32 = 0.1;
const MODDED: f32 = 2.0;
/// Each enchantment level, and the treasures villagers and tables never give.
const PER_LEVEL: f32 = 15.0;
const TREASURE: f32 = 150.0;
const TREASURES: &[&str] = &[
    "minecraft:mending",
    "minecraft:frost_walker",
    "minecraft:soul_speed",
    "minecraft:swift_sneak",
    "minecraft:wind_burst",
];

/// How hard a thing is to come by, beside what it is worth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worth {
    pub coins: f32,
    pub renewable: bool,
    pub craftable: bool,
}

impl Worth {
    /// A word for how rare: what the trade screen shows.
    pub fn rarity(&self) -> &'static str {
        match (self.renewable, self.craftable, self.coins) {
            (false, false, c) if c >= 100.0 => "Irreplaceable",
            (false, _, _) => "Finite",
            (true, _, c) if c >= 500.0 => "Rare",
            (true, _, c) if c >= 20.0 => "Uncommon",
            _ => "Common",
        }
    }
}

/// What one of `id` is worth, before enchantments and contents.
pub fn worth(id: &str) -> Worth {
    let row = PRICES
        .iter()
        .find(|r| r.0 == id)
        .or_else(|| FAMILIES.iter().find(|r| id.ends_with(r.0)))
        .or_else(|| MATERIALS.iter().find(|r| id.starts_with(r.0)));
    let mut w = match row {
        Some(&(_, coins, renewable, craftable)) => Worth { coins, renewable, craftable },
        None => Worth {
            coins: if id.starts_with("minecraft:") { VANILLA } else { MODDED },
            renewable: true,
            craftable: true,
        },
    };
    if TECH_MADE.contains(&id) && !(w.renewable && w.craftable) {
        w.coins *= 0.25;
        w.renewable = true;
        w.craftable = true;
    }
    w
}

fn text(t: Option<&Tag>) -> Option<String> {
    match t? {
        Tag::String(s) => Some(s.to_string_lossy()),
        _ => None,
    }
}

fn number(t: Option<&Tag>) -> Option<i64> {
    match t? {
        Tag::Byte(v) => Some(i64::from(*v)),
        Tag::Short(v) => Some(i64::from(*v)),
        Tag::Int(v) => Some(i64::from(*v)),
        Tag::Long(v) => Some(*v),
        _ => None,
    }
}

fn enchant_coins(t: Option<&Tag>) -> f32 {
    let Some(Tag::Compound(c)) = t else { return 0.0 };
    // 1.21: {levels: {id: level}}; later: {id: level}.
    let levels = match c.get(&"levels".into()) {
        Some(Tag::Compound(l)) => l,
        _ => c,
    };
    levels
        .iter()
        .map(|(id, lv)| {
            let id = id.to_string_lossy();
            let lv = number(Some(lv)).unwrap_or(0).max(0) as f32;
            lv * PER_LEVEL + if TREASURES.contains(&id.as_str()) { TREASURE } else { 0.0 }
        })
        .sum()
}

/// What a saved stack (`ItemStack::to_nbt`: id, count, components) is worth, all of it: each
/// item, its enchantments, and whatever it holds (a backpack's or shulker box's slots, a bundle).
pub fn stack_coins(stack: &Compound) -> f32 {
    stack_coins_deep(stack, 0)
}

fn stack_coins_deep(stack: &Compound, depth: u8) -> f32 {
    let Some(id) = text(stack.get(&"id".into())) else { return 0.0 };
    let count = number(stack.get(&"count".into()).or_else(|| stack.get(&"Count".into()))).unwrap_or(1).max(1) as f32;
    let mut one = worth(&id).coins;
    let mut inside = 0.0;
    if let Some(Tag::Compound(c)) = stack.get(&"components".into()) {
        one += enchant_coins(c.get(&"minecraft:enchantments".into()));
        one += enchant_coins(c.get(&"minecraft:stored_enchantments".into()));
        if depth < 3 {
            if let Some(Tag::List(slots)) = c.get(&"minecraft:container".into()) {
                for s in slots {
                    if let Tag::Compound(s) = s
                        && let Some(Tag::Compound(item)) = s.get(&"item".into())
                    {
                        inside += stack_coins_deep(item, depth + 1);
                    }
                }
            }
            if let Some(Tag::List(items)) = c.get(&"minecraft:bundle_contents".into()) {
                for item in items {
                    if let Tag::Compound(item) = item {
                        inside += stack_coins_deep(item, depth + 1);
                    }
                }
            }
        }
    }
    one * count + inside
}

/// Shion's poverty, 0 (well off) to 5 (nothing to her name): the lower of what she carries and
/// how much armour she wears.
pub fn poverty(coins: f32, armor: f64) -> u8 {
    let by_coins = match coins {
        c if c < 10.0 => 5,
        c if c < 60.0 => 4,
        c if c < 250.0 => 3,
        c if c < 1000.0 => 2,
        c if c < 4000.0 => 1,
        _ => 0,
    };
    let by_armor = match armor {
        a if a <= 0.0 => 5,
        a if a <= 5.0 => 4,
        a if a <= 10.0 => 3,
        a if a <= 15.0 => 2,
        a if a <= 20.0 => 1,
        _ => 0,
    };
    by_coins.min(by_armor)
}

/// Jo'on's wealth, 0 (broke) to 5 (rolling in it): what she carries.
pub fn wealth(coins: f32) -> u8 {
    match coins {
        c if c >= 20_000.0 => 5,
        c if c >= 8000.0 => 4,
        c if c >= 3000.0 => 3,
        c if c >= 1000.0 => 2,
        c if c >= 250.0 => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: &str, count: i32) -> Compound {
        Tag::compound([("id", Tag::String(id.into())), ("count", Tag::Int(count))])
            .into_compound()
    }

    trait IntoCompound {
        fn into_compound(self) -> Compound;
    }
    impl IntoCompound for Tag {
        fn into_compound(self) -> Compound {
            match self {
                Tag::Compound(c) => c,
                _ => Compound::new(),
            }
        }
    }

    #[test]
    fn the_found_things_are_dear_and_the_dug_things_cheap() {
        assert!(worth("minecraft:gilded_blackstone").coins > worth("minecraft:gold_block").coins);
        assert_eq!(worth("minecraft:gilded_blackstone").rarity(), "Irreplaceable");
        assert_eq!(worth("minecraft:cobblestone").rarity(), "Common");
        assert_eq!(worth("minecraft:netherite_sword").coins, 700.0);
        assert_eq!(worth("minecraft:diamond_pickaxe").coins, 160.0);
        assert_eq!(worth("minecraft:diamond").coins, 40.0);
        assert_eq!(worth("minecraft:wild_armor_trim_smithing_template").coins, 150.0);
        assert_eq!(worth("thkaguyamod:gohei").coins, MODDED);
        assert!(stack_coins(&stack("minecraft:cobblestone", 64)) < 1.0);
    }

    #[test]
    fn enchantments_and_contents_count() {
        let mut sword = stack("minecraft:iron_sword", 1);
        let levels = Tag::compound([("minecraft:mending", Tag::Int(1)), ("minecraft:sharpness", Tag::Int(5))]);
        let comps = Tag::compound([("minecraft:enchantments", Tag::compound([("levels", levels)]))]);
        sword.insert("components".into(), comps);
        assert_eq!(stack_coins(&sword), 15.0 + 6.0 * PER_LEVEL + TREASURE);
        let slot = Tag::compound([("slot", Tag::Int(0)), ("item", Tag::Compound(stack("minecraft:diamond", 10)))]);
        let mut pack = stack("horizon_backpacks:backpack", 1);
        pack.insert("components".into(), Tag::compound([("minecraft:container", Tag::List(vec![slot]))]));
        assert_eq!(stack_coins(&pack), MODDED + 400.0);
    }

    #[test]
    fn poverty_is_the_lower_of_purse_and_armour() {
        assert_eq!(poverty(0.0, 0.0), 5);
        assert_eq!(poverty(0.0, 20.0), 1);
        assert_eq!(poverty(5000.0, 0.0), 0);
        assert_eq!(poverty(100.0, 4.0), 3);
        assert_eq!(wealth(0.0), 0);
        assert_eq!(wealth(25_000.0), 5);
    }
}
