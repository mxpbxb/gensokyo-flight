//! What Lunatic characters can do beyond their heart and perk: effects they always have (hidden,
//! topped up each second), what their melee hits do, healing those near them, and seeing what's
//! about. One row a character in [`ABILITIES`]: change a row to change her.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use mod_api::{EntityRef, PlayerRef, ServerHost};

/// An effect: its id and level (0 is I).
pub type Effect = (&'static str, u8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ability {
    pub character: &'static str,
    /// What she says it does, for the list.
    pub about: &'static str,
    /// Always on her.
    pub effects: &'static [Effect],
    /// Put on whom her melee hits, for this many ticks.
    pub on_hit: &'static [(&'static str, u8, i32)],
    /// Seconds her melee hits set them burning.
    pub ignite: i32,
    /// Melee damage added.
    pub melee: f32,
    /// Healing players near her, herself too: (blocks, health, every so many ticks).
    pub heal_near: Option<(f64, f32, u64)>,
    /// Mobs this near her glow for her.
    pub see: f64,
}

const NONE: Ability = Ability {
    character: "",
    about: "",
    effects: &[],
    on_hit: &[],
    ignite: 0,
    melee: 0.0,
    heal_near: None,
    see: 0.0,
};

pub const ABILITIES: &[Ability] = &[
    Ability {
        character: "lunatic:fujiwara_no_mokou",
        about: "Fire Resistance; her hits set things on fire",
        effects: &[("minecraft:fire_resistance", 0)],
        ignite: 5,
        ..NONE
    },
    Ability {
        character: "lunatic:yagokoro_eirin",
        about: "Heals everyone within 8 blocks, herself too",
        heal_near: Some((8.0, 1.0, 40)),
        ..NONE
    },
    Ability {
        character: "lunatic:kazami_yuuka",
        about: "Strength I",
        effects: &[("minecraft:strength", 0)],
        ..NONE
    },
    Ability {
        character: "lunatic:daiyousei",
        about: "Heals players within 5 blocks, a little",
        heal_near: Some((5.0, 1.0, 80)),
        ..NONE
    },
    Ability {
        character: "lunatic:cirno",
        about: "Her hits freeze: Slowness II",
        on_hit: &[("minecraft:slowness", 1, 60)],
        ..NONE
    },
    Ability {
        character: "lunatic:letty_whiterock",
        about: "Resistance I; her hits chill: Slowness I",
        effects: &[("minecraft:resistance", 0)],
        on_hit: &[("minecraft:slowness", 0, 60)],
        ..NONE
    },
    Ability {
        character: "lunatic:izayoi_sakuya",
        about: "Haste II and Speed I",
        effects: &[("minecraft:haste", 1), ("minecraft:speed", 0)],
        ..NONE
    },
    Ability {
        character: "lunatic:remilia_scarlet",
        about: "Strength I and Night Vision",
        effects: &[("minecraft:strength", 0), ("minecraft:night_vision", 0)],
        ..NONE
    },
    Ability {
        character: "lunatic:rumia",
        about: "Night Vision; her hits blind",
        effects: &[("minecraft:night_vision", 0)],
        on_hit: &[("minecraft:blindness", 0, 60)],
        ..NONE
    },
    Ability {
        character: "lunatic:chen",
        about: "Speed I and Jump Boost I",
        effects: &[("minecraft:speed", 0), ("minecraft:jump_boost", 0)],
        ..NONE
    },
    Ability {
        character: "lunatic:konpaku_youmu",
        about: "Her melee hits do 2 more",
        melee: 2.0,
        ..NONE
    },
    Ability {
        character: "lunatic:yakumo_ran",
        about: "Resistance I and Haste I",
        effects: &[("minecraft:resistance", 0), ("minecraft:haste", 0)],
        ..NONE
    },
    Ability {
        character: "lunatic:yakumo_yukari",
        about: "Resistance I; sees mobs within 24 blocks",
        effects: &[("minecraft:resistance", 0)],
        see: 24.0,
        ..NONE
    },
    Ability {
        character: "lunatic:wriggle_nightbug",
        about: "Night Vision; her hits poison",
        effects: &[("minecraft:night_vision", 0)],
        on_hit: &[("minecraft:poison", 0, 60)],
        ..NONE
    },
    Ability {
        character: "lunatic:shameimaru_aya",
        about: "Speed II",
        effects: &[("minecraft:speed", 1)],
        ..NONE
    },
    Ability {
        character: "lunatic:nagae_iku",
        about: "Her hits shock: Slowness II and Weakness",
        on_hit: &[("minecraft:slowness", 1, 40), ("minecraft:weakness", 0, 40)],
        ..NONE
    },
    Ability {
        character: "lunatic:komeiji_satori",
        about: "Reads minds: sees mobs within 16 blocks",
        see: 16.0,
        ..NONE
    },
    Ability {
        character: "lunatic:kaku_seiga",
        about: "Slips through: Speed I and Jump Boost I",
        effects: &[("minecraft:speed", 0), ("minecraft:jump_boost", 0)],
        ..NONE
    },
    Ability {
        character: "lunatic:ibaraki_kasen",
        about: "Strength I and Regeneration",
        effects: &[("minecraft:strength", 0)],
        heal_near: Some((0.5, 1.0, 40)),
        ..NONE
    },
    Ability {
        character: "lunatic:minamitsu_murasa",
        about: "Water Breathing and Dolphin's Grace",
        effects: &[("minecraft:water_breathing", 0), ("minecraft:dolphins_grace", 0)],
        ..NONE
    },
    Ability {
        character: "lunatic:moriya_suwako",
        about: "Water Breathing and Jump Boost II",
        effects: &[("minecraft:water_breathing", 0), ("minecraft:jump_boost", 1)],
        ..NONE
    },
    Ability {
        character: "lunatic:tatara_kogasa",
        about: "Slow Falling (her umbrella); her hits startle: Slowness I",
        effects: &[("minecraft:slow_falling", 0)],
        on_hit: &[("minecraft:slowness", 0, 30)],
        ..NONE
    },
    Ability {
        character: "lunatic:kijin_seija",
        about: "Her hits turn things round: Nausea and Weakness",
        on_hit: &[("minecraft:nausea", 0, 80), ("minecraft:weakness", 0, 60)],
        ..NONE
    },
    Ability {
        character: "lunatic:clownpiece",
        about: "Fire Resistance and Night Vision; her hits set things on fire",
        effects: &[("minecraft:fire_resistance", 0), ("minecraft:night_vision", 0)],
        ignite: 3,
        ..NONE
    },
    Ability {
        character: "lunatic:kudamaki_tsukasa",
        about: "Luck II",
        effects: &[("minecraft:luck", 1)],
        ..NONE
    },
];

pub fn of(character: Option<&str>) -> Option<&'static Ability> {
    let c = character?;
    ABILITIES.iter().find(|a| a.character == c)
}

/// Entity id of each player online with an ability, as of the last tick.
static HOLDERS: LazyLock<Mutex<HashMap<i32, &'static Ability>>> = LazyLock::new(Default::default);
/// Melee hits waiting for their effects: (hit entity, hitter's ability).
static HITS: LazyLock<Mutex<Vec<(i32, &'static Ability)>>> = LazyLock::new(Default::default);

/// Each tick, for everyone online: their abilities kept up.
pub fn tick(host: &mut dyn ServerHost, players: &[(PlayerRef, Option<String>)], tick: u64) {
    let mut holders = HashMap::new();
    for (p, character) in players {
        let Some(a) = of(character.as_deref()) else { continue };
        let entity = p.entity();
        holders.insert(entity.id() as i32, a);
        if tick % 20 == 0 {
            give(host, entity, a.effects, 60, false);
        }
        if let Some((range, heal, every)) = a.heal_near
            && every > 0
            && tick % every == 0
        {
            for e in near(host, entity, range, true) {
                if let Some(living) = host.living(e)
                    && living.health(host).is_some_and(|h| h > 0.0)
                {
                    living.heal(host, heal);
                }
            }
        }
        if a.see > 0.0 && tick % 20 == 0 {
            for e in near(host, entity, a.see, false) {
                give(host, e, &[("minecraft:glowing", 0)], 30, false);
            }
        }
    }
    if let Ok(mut h) = HOLDERS.lock() {
        *h = holders;
    }
    let hits: Vec<(i32, &'static Ability)> = HITS.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default();
    for (id, a) in hits {
        let Some(e) = u32::try_from(id).ok().and_then(|id| host.entity(id)) else { continue };
        for &(effect, level, ticks) in a.on_hit {
            give(host, e, &[(effect, level)], ticks, true);
        }
        if a.ignite > 0 && e.fire_immune(host) != Some(true) {
            let _ = e.set_remaining_fire_ticks(host, a.ignite * 20);
        }
    }
}

fn give(host: &mut dyn ServerHost, e: EntityRef, effects: &[Effect], ticks: i32, shown: bool) {
    let Some(living) = host.living(e) else { return };
    for &(id, level) in effects {
        if let Some(key) = host.effect_key(id) {
            living.add_effect(host, &mod_api::ActiveEffect::new(key, ticks, i32::from(level), !shown, shown, shown));
        }
    }
}

/// Living things within `range` blocks of `of`: players (her too) when `players`, else mobs.
fn near(host: &dyn ServerHost, of: EntityRef, range: f64, players: bool) -> Vec<EntityRef> {
    let Some(level) = of.level(host) else { return Vec::new() };
    let Some(at) = of.position(host) else { return Vec::new() };
    let (min, max) = ([at[0] - range, at[1] - range, at[2] - range], [at[0] + range, at[1] + range, at[2] + range]);
    let online: Vec<u32> = host.players().server_players().iter().map(|p| p.entity().id()).collect();
    level
        .entities_in(host, min, max)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| online.contains(&e.id()) == players && (players || host.mob(*e).is_some()))
        .take(64)
        .collect()
}

/// From the damage hook: `hitter`'s melee hit on `hit`. The melee damage she adds.
pub fn melee_hit(hitter: i32, hit: i32) -> f32 {
    let Some(a) = HOLDERS.lock().ok().and_then(|h| h.get(&hitter).copied()) else { return 0.0 };
    if (!a.on_hit.is_empty() || a.ignite > 0)
        && let Ok(mut h) = HITS.lock()
        && h.len() < 64
    {
        h.push((hit, a));
    }
    a.melee
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_character_once_and_each_does_something() {
        for (i, a) in ABILITIES.iter().enumerate() {
            assert!(a.character.starts_with("lunatic:"), "{}", a.character);
            assert!(ABILITIES[..i].iter().all(|b| b.character != a.character), "{} twice", a.character);
            assert!(!a.about.is_empty());
            assert!(
                !a.effects.is_empty() || !a.on_hit.is_empty() || a.ignite > 0 || a.melee > 0.0 || a.heal_near.is_some() || a.see > 0.0,
                "{} does nothing",
                a.character
            );
        }
        assert!(of(Some("lunatic:yagokoro_eirin")).is_some_and(|a| a.heal_near.is_some()));
        assert!(of(Some("lunatic:fujiwara_no_mokou")).is_some_and(|a| a.ignite > 0));
        assert!(of(Some("lunatic:hakurei_reimu")).is_none());
        assert!(of(None).is_none());
    }
}
