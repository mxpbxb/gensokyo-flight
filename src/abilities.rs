//! What Lunatic characters can do beyond their heart and perk, as asked for: Eirin's group heal and
//! Mokou's burning hits. One row a character in [`ABILITIES`].

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use mod_api::{EntityRef, PlayerRef, ServerHost};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ability {
    pub character: &'static str,
    /// What it does, for the list.
    pub about: &'static str,
    /// Seconds her melee hits set them burning (no fire is placed, so none spreads).
    pub ignite: i32,
    /// A big heal on a recharge: (blocks, health, recharge in ticks). It goes off when anyone near
    /// her is hurt: players (her too), passive animals and Alice dolls.
    pub group_heal: Option<(f64, f32, u64)>,
}

pub const ABILITIES: &[Ability] = &[
    Ability {
        character: "lunatic:fujiwara_no_mokou",
        about: "Her melee hits set things on fire",
        ignite: 5,
        group_heal: None,
    },
    Ability {
        character: "lunatic:yagokoro_eirin",
        about: "A big heal for everyone near her, every 60 seconds",
        ignite: 0,
        group_heal: Some((10.0, 10.0, 1200)),
    },
];

pub fn of(character: Option<&str>) -> Option<&'static Ability> {
    let c = character?;
    ABILITIES.iter().find(|a| a.character == c)
}

/// The animals a group heal reaches, by the end of their id (Touhou Items' passive list).
const PASSIVE: [&str; 28] = [
    "cow", "pig", "sheep", "chicken", "horse", "donkey", "mule", "rabbit", "villager", "wandering_trader", "cat", "wolf",
    "parrot", "fox", "bee", "axolotl", "goat", "llama", "turtle", "frog", "camel", "sniffer", "armadillo", "mooshroom",
    "ocelot", "panda", "polar_bear", "strider",
];

pub fn healed_kind(kind: &str) -> bool {
    kind.starts_with("alice_dolls") || PASSIVE.contains(&kind.rsplit(':').next().unwrap_or(kind))
}

/// Entity id of each player online with an ability, as of the last tick.
static HOLDERS: LazyLock<Mutex<HashMap<i32, &'static Ability>>> = LazyLock::new(Default::default);
/// Melee hits waiting to burn: (hit entity, seconds).
static HITS: LazyLock<Mutex<Vec<(i32, i32)>>> = LazyLock::new(Default::default);
/// When each healer's group heal is ready again (server tick).
static READY_AT: LazyLock<Mutex<HashMap<u128, u64>>> = LazyLock::new(Default::default);

/// Each tick, for everyone online.
pub fn tick(host: &mut dyn ServerHost, players: &[(PlayerRef, Option<String>)], tick: u64) {
    let mut holders = HashMap::new();
    for (p, character) in players {
        let Some(a) = of(character.as_deref()) else { continue };
        let entity = p.entity();
        holders.insert(entity.id() as i32, a);
        if let Some((range, heal, recharge)) = a.group_heal
            && tick % 10 == 0
            && READY_AT.lock().ok().and_then(|r| r.get(&p.uuid()).copied()).is_none_or(|t| tick >= t)
        {
            let near = near(host, entity, range);
            let hurt = near.iter().any(|e| {
                host.living(*e).is_some_and(|l| match (l.health(host), l.max_health(host)) {
                    (Some(h), Some(m)) => h > 0.0 && h < m,
                    _ => false,
                })
            });
            if hurt {
                for e in near {
                    if let Some(living) = host.living(e)
                        && living.health(host).is_some_and(|h| h > 0.0)
                    {
                        living.heal(host, heal);
                    }
                }
                if let Ok(mut r) = READY_AT.lock() {
                    r.insert(p.uuid(), tick + recharge);
                }
            }
        }
    }
    if let Ok(mut h) = HOLDERS.lock() {
        *h = holders;
    }
    let hits: Vec<(i32, i32)> = HITS.lock().map(|mut h| std::mem::take(&mut *h)).unwrap_or_default();
    for (id, seconds) in hits {
        let Some(e) = u32::try_from(id).ok().and_then(|id| host.entity(id)) else { continue };
        if e.fire_immune(host) != Some(true) {
            let _ = e.set_remaining_fire_ticks(host, seconds * 20);
        }
    }
}

/// Players (her too), passive animals and Alice dolls within `range` blocks of `of`.
fn near(host: &dyn ServerHost, of: EntityRef, range: f64) -> Vec<EntityRef> {
    let Some(level) = of.level(host) else { return Vec::new() };
    let Some(at) = of.position(host) else { return Vec::new() };
    let (min, max) = ([at[0] - range, at[1] - range, at[2] - range], [at[0] + range, at[1] + range, at[2] + range]);
    let online: Vec<u32> = host.players().server_players().iter().map(|p| p.entity().id()).collect();
    level
        .entities_in(host, min, max)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| online.contains(&e.id()) || e.kind(host).is_some_and(|k| healed_kind(&k.id(host))))
        .take(64)
        .collect()
}

/// From the damage hook: `hitter`'s melee hit on `hit`. The melee damage she adds (none yet).
pub fn melee_hit(hitter: i32, hit: i32) -> f32 {
    let Some(a) = HOLDERS.lock().ok().and_then(|h| h.get(&hitter).copied()) else { return 0.0 };
    if a.ignite > 0
        && let Ok(mut h) = HITS.lock()
        && h.len() < 64
    {
        h.push((hit, a.ignite));
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_asked() {
        assert_eq!(ABILITIES.len(), 2);
        assert!(of(Some("lunatic:yagokoro_eirin")).is_some_and(|a| a.group_heal.is_some_and(|g| g.2 == 1200)));
        assert!(of(Some("lunatic:fujiwara_no_mokou")).is_some_and(|a| a.ignite > 0));
        assert!(of(Some("lunatic:hakurei_reimu")).is_none());
        assert!(healed_kind("minecraft:cow") && healed_kind("alice_dolls:doll") && !healed_kind("minecraft:zombie"));
    }
}
