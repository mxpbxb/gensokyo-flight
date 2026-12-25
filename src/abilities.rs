//! What Lunatic characters can do beyond their heart and perk, as asked for: Eirin's group heal and
//! Mokou's burning hits, Tsukasa's lucky hits. One row a character in [`ABILITIES`].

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
    /// Lucky hits, Vault Hunters' way: the chance (0-1) a melee hit, and an arrow or a single
    /// danmaku shot, does [`LUCKY_HARM`] times its damage.
    pub lucky: Option<(f32, f32)>,
}

/// What a lucky hit multiplies a hit's damage by.
pub const LUCKY_HARM: f32 = 2.0;
/// A volley (a burst, a spread) rolls for luck once: hits closer together than this are one.
const VOLLEY: std::time::Duration = std::time::Duration::from_millis(250);

pub const ABILITIES: &[Ability] = &[
    Ability {
        character: "lunatic:fujiwara_no_mokou",
        about: "Her melee hits set things on fire",
        ignite: 5,
        group_heal: None,
        lucky: None,
    },
    Ability {
        character: "lunatic:yagokoro_eirin",
        about: "A big heal for everyone near her, every 60 seconds",
        ignite: 0,
        group_heal: Some((10.0, 10.0, 1200)),
        lucky: None,
    },
    Ability {
        character: "lunatic:kudamaki_tsukasa",
        about: "Lucky hits: now and then a hit does double, mostly in melee",
        ignite: 0,
        group_heal: None,
        lucky: Some((0.15, 0.05)),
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
/// Lucky hits to tell their hitter of.
static LUCKY: LazyLock<Mutex<Vec<i32>>> = LazyLock::new(Default::default);
/// Each lucky hitter's last shot rolled for luck.
static LAST_SHOT: LazyLock<Mutex<HashMap<i32, std::time::Instant>>> = LazyLock::new(Default::default);
static SEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x9E37_79B9_7F4A_7C15);

fn roll() -> f32 {
    let mut x = SEED.load(std::sync::atomic::Ordering::Relaxed);
    if x == 0x9E37_79B9_7F4A_7C15 {
        x ^= std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.store(x, std::sync::atomic::Ordering::Relaxed);
    (x >> 40) as f32 / (1u64 << 24) as f32
}

/// From the damage hook: what `hitter`'s hit is multiplied by for luck. A melee hit, or a shot:
/// an arrow (`arrow`) or a danmaku shot (`danmaku`), one roll a volley; nothing else is lucky.
pub fn lucky(hitter: i32, melee: bool, arrow: bool, danmaku: bool) -> f32 {
    let Some((melee_chance, shot_chance)) = HOLDERS.lock().ok().and_then(|h| h.get(&hitter).copied()).and_then(|a| a.lucky) else {
        return 1.0;
    };
    let chance = if melee {
        melee_chance
    } else if arrow || danmaku {
        let now = std::time::Instant::now();
        let Ok(mut last) = LAST_SHOT.lock() else { return 1.0 };
        if last.get(&hitter).is_some_and(|t| now.duration_since(*t) < VOLLEY) {
            return 1.0;
        }
        last.insert(hitter, now);
        shot_chance
    } else {
        return 1.0;
    };
    if roll() >= chance {
        return 1.0;
    }
    LUCKY.lock().ok().map(|mut l| if l.len() < 64 { l.push(hitter) });
    LUCKY_HARM
}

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
    let lucky: Vec<i32> = LUCKY.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
    for id in lucky {
        let Some((p, _)) = players.iter().find(|(p, _)| p.entity().id() as i32 == id) else { continue };
        let _ = p.action_bar(host, mod_api::Text::literal("Lucky hit!"));
        let entity = p.entity();
        if let (Some(level), Some(at)) = (entity.level(host), entity.position(host)) {
            level.play_sound(host, "minecraft:entity.player.attack.crit", at, mod_api::SoundSource::Players, 1.0, 1.4);
        }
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
        assert_eq!(ABILITIES.len(), 3);
        assert!(of(Some("lunatic:kudamaki_tsukasa")).is_some_and(|a| a.lucky.is_some_and(|(m, s)| m > s)));
        let r: Vec<f32> = (0..1000).map(|_| roll()).collect();
        assert!(r.iter().all(|x| (0.0..1.0).contains(x)) && r.iter().filter(|x| **x < 0.15).count() > 80);
        assert!(of(Some("lunatic:yagokoro_eirin")).is_some_and(|a| a.group_heal.is_some_and(|g| g.2 == 1200)));
        assert!(of(Some("lunatic:fujiwara_no_mokou")).is_some_and(|a| a.ignite > 0));
        assert!(of(Some("lunatic:hakurei_reimu")).is_none());
        assert!(healed_kind("minecraft:cow") && healed_kind("alice_dolls:doll") && !healed_kind("minecraft:zombie"));
    }
}
