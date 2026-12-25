//! What Lunatic characters can do beyond their heart and perk, as asked for: Eirin's group heal,
//! Mokou's burning hits and flames, Tsukasa's lucky hits and rush. One row a character in
//! [`ABILITIES`]. The heal, the flames and the rush are spells on Lunatic's Magic page: this mod's
//! `horizon/magic.json` defines them, and casting one puts its marker effect on the caster, which
//! [`tick`] sees and acts on.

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
    /// A big heal on a recharge, cast from the Magic page: (blocks, health, recharge in ticks), for
    /// players (her too), passive animals and Alice dolls.
    pub group_heal: Option<(f64, f32, u64)>,
    /// Lucky hits, Vault Hunters' way: the chance (0-1) a melee hit, and an arrow or a single
    /// danmaku shot, does [`LUCKY_HARM`] times its damage.
    pub lucky: Option<(f32, f32)>,
}

/// Tsukasa's rush: how long it runs and its recharge (from when it is used), in ticks.
pub const RUSH_TICKS: u64 = 90 * 20;
pub const RUSH_RECHARGE: u64 = 5 * 60 * 20;

/// Each rush level: the hits landed in the rush it takes, the melee and shot lucky chances it
/// gives, and the Weakness when the rush ends (amplifier, seconds).
pub const RUSH_LEVELS: [(u32, f32, f32, i32, i32); 5] = [
    (0, 0.20, 0.08, 1, 45),
    (20, 0.25, 0.10, 1, 30),
    (50, 0.30, 0.12, 0, 20),
    (90, 0.35, 0.14, 0, 10),
    (140, 0.40, 0.16, 0, 4),
];

/// The rush level (1-5) for `hits` landed.
pub fn rush_level(hits: u32) -> usize {
    RUSH_LEVELS.iter().rposition(|l| hits >= l.0).unwrap_or(0) + 1
}

/// The players in a rush: (the tick it began, hits landed), by entity id.
static RUSHING: LazyLock<Mutex<HashMap<i32, (u64, u32)>>> = LazyLock::new(Default::default);
/// When each player's rush is ready again (server tick), by player.
static RUSH_READY: LazyLock<Mutex<HashMap<u128, u64>>> = LazyLock::new(Default::default);
static NOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The tag Touhou Items puts on a player who used Tsukasa's note.
const RUSH_ASKED: &str = "gensokyo_flight.rush_asked";

/// Tsukasa uses her rush item: `Err` with the seconds left while it recharges.
pub fn start_rush(player: u128, entity: i32) -> Result<(), u64> {
    let now = NOW.load(std::sync::atomic::Ordering::Relaxed);
    if let Some(ready) = RUSH_READY.lock().ok().and_then(|r| r.get(&player).copied())
        && now < ready
    {
        return Err((ready - now).div_ceil(20));
    }
    RUSH_READY.lock().ok().map(|mut r| r.insert(player, now + RUSH_RECHARGE));
    RUSHING.lock().ok().map(|mut r| r.insert(entity, (now, 0)));
    Ok(())
}

/// The spells' marker effects, as `horizon/magic.json` names them.
pub const HEAL_SPELL: &str = "gensokyo_flight_native:group_heal";
pub const FLAMES_SPELL: &str = "gensokyo_flight_native:phoenix_flames";
pub const RUSH_SPELL: &str = "gensokyo_flight_native:lucky_rush";
/// Mokou's flames: how long her shots set things burning, and for how long each burns (seconds).
pub const FLAMES_TICKS: u64 = 30 * 20;
pub const FLAMES_BURN: i32 = 4;

/// Each player's spell markers seen last tick, so a cast is acted on once.
static MARKED: LazyLock<Mutex<std::collections::HashSet<(u128, &'static str)>>> = LazyLock::new(Default::default);
/// Mokou in her flames, until which tick, by entity id.
static FLAMING: LazyLock<Mutex<HashMap<i32, u64>>> = LazyLock::new(Default::default);

/// From the damage hook: `hitter`'s shot hit `hit`. Mokou's flames set it burning.
pub fn shot_hit(hitter: i32, hit: i32) {
    let now = NOW.load(std::sync::atomic::Ordering::Relaxed);
    if FLAMING.lock().ok().and_then(|f| f.get(&hitter).copied()).is_some_and(|until| now < until)
        && let Ok(mut h) = HITS.lock()
        && h.len() < 64
    {
        h.push((hit, FLAMES_BURN));
    }
}

/// What a lucky hit multiplies a hit's damage by.
pub const LUCKY_HARM: f32 = 2.0;
/// A volley (a burst, a spread) rolls for luck once: hits closer together than this are one.
const VOLLEY: std::time::Duration = std::time::Duration::from_millis(250);

pub const ABILITIES: &[Ability] = &[
    Ability {
        character: "lunatic:fujiwara_no_mokou",
        about: "Her melee hits set things on fire; Phoenix Flames (Magic page) sets her shots burning for 30 seconds",
        ignite: 5,
        group_heal: None,
        lucky: None,
    },
    Ability {
        character: "lunatic:yagokoro_eirin",
        about: "Group Heal (Magic page): a big heal for everyone near her, every 60 seconds",
        ignite: 0,
        group_heal: Some((10.0, 10.0, 1200)),
        lucky: None,
    },
    Ability {
        character: "lunatic:kudamaki_tsukasa",
        about: "Lucky hits: now and then a hit does double, mostly in melee; Lucky Rush (Magic page) for 90 seconds",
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
    let Some((mut melee_chance, mut shot_chance)) = HOLDERS.lock().ok().and_then(|h| h.get(&hitter).copied()).and_then(|a| a.lucky) else {
        return 1.0;
    };
    let rush = RUSHING.lock().ok().and_then(|r| r.get(&hitter).copied());
    if let Some((_, hits)) = rush {
        let l = RUSH_LEVELS[rush_level(hits) - 1];
        (melee_chance, shot_chance) = (l.1, l.2);
    }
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
    if rush.is_some()
        && let Ok(mut r) = RUSHING.lock()
        && let Some(e) = r.get_mut(&hitter)
    {
        e.1 += 1;
    }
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
    }
    if let Ok(mut h) = HOLDERS.lock() {
        *h = holders;
    }
    NOW.store(tick, std::sync::atomic::Ordering::Relaxed);
    spells(host, players, tick);
    for (p, character) in players {
        let entity = p.entity();
        if !entity.tags(host).unwrap_or_default().iter().any(|t| t == RUSH_ASKED) {
            continue;
        }
        let _ = entity.remove_tag(host, RUSH_ASKED);
        let text = if of(character.as_deref()).is_none_or(|a| a.lucky.is_none()) {
            "Only Tsukasa can use this".to_owned()
        } else {
            match start_rush(p.uuid(), entity.id() as i32) {
                Ok(()) => {
                    if let (Some(level), Some(at)) = (entity.level(host), entity.position(host)) {
                        level.play_sound(host, "minecraft:entity.fox.screech", at, mod_api::SoundSource::Players, 1.0, 1.2);
                    }
                    "Rush! 90 seconds of luck".to_owned()
                }
                Err(left) => format!("Rush recharging: {}:{:02}", left / 60, left % 60),
            }
        };
        let _ = p.action_bar(host, mod_api::Text::literal(text));
    }
    rush_tick(host, players, tick);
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

/// The Magic page's spells, cast: each marker effect newly on a player does its spell once.
fn spells(host: &mut dyn ServerHost, players: &[(PlayerRef, Option<String>)], tick: u64) {
    let mut now = std::collections::HashSet::new();
    for (p, character) in players {
        let Some(living) = host.living(p.entity()) else { continue };
        for spell in [HEAL_SPELL, FLAMES_SPELL, RUSH_SPELL] {
            let Some(key) = host.effect_key(spell) else { continue };
            if living.effect(host, key).is_none() {
                continue;
            }
            now.insert((p.uuid(), spell));
            if MARKED.lock().is_ok_and(|m| m.contains(&(p.uuid(), spell))) {
                continue;
            }
            let text = cast(host, *p, of(character.as_deref()), spell, tick);
            let _ = p.action_bar(host, mod_api::Text::literal(text));
        }
    }
    if let Ok(mut m) = MARKED.lock() {
        *m = now;
    }
}

fn cast(host: &mut dyn ServerHost, p: PlayerRef, a: Option<&'static Ability>, spell: &str, tick: u64) -> String {
    let entity = p.entity();
    let sound = |host: &mut dyn ServerHost, id: &str, pitch: f32| {
        if let (Some(level), Some(at)) = (entity.level(host), entity.position(host)) {
            level.play_sound(host, id, at, mod_api::SoundSource::Players, 1.0, pitch);
        }
    };
    match spell {
        HEAL_SPELL => {
            let Some((range, heal, recharge)) = a.and_then(|a| a.group_heal) else { return "Only Eirin can cast this".into() };
            if let Some(ready) = READY_AT.lock().ok().and_then(|r| r.get(&p.uuid()).copied())
                && tick < ready
            {
                return format!("Group heal recharging: {}s", (ready - tick).div_ceil(20));
            }
            for e in near(host, entity, range) {
                if let Some(living) = host.living(e)
                    && living.health(host).is_some_and(|h| h > 0.0)
                {
                    living.heal(host, heal);
                }
            }
            READY_AT.lock().ok().map(|mut r| r.insert(p.uuid(), tick + recharge));
            sound(host, "minecraft:block.beacon.power_select", 1.4);
            "Group heal!".into()
        }
        FLAMES_SPELL => {
            if a.is_none_or(|a| a.ignite == 0) {
                return "Only Mokou can cast this".into();
            }
            FLAMING.lock().ok().map(|mut f| f.insert(entity.id() as i32, tick + FLAMES_TICKS));
            sound(host, "minecraft:item.firecharge.use", 0.8);
            "Phoenix flames: 30 seconds of burning shots".into()
        }
        _ => {
            if a.is_none_or(|a| a.lucky.is_none()) {
                return "Only Tsukasa can cast this".into();
            }
            match start_rush(p.uuid(), entity.id() as i32) {
                Ok(()) => {
                    sound(host, "minecraft:entity.fox.screech", 1.2);
                    "Rush! 90 seconds of luck".into()
                }
                Err(left) => format!("Rush recharging: {}:{:02}", left / 60, left % 60),
            }
        }
    }
}

/// Rushes: the level on the action bar each second, and Weakness by level once one runs out.
fn rush_tick(host: &mut dyn ServerHost, players: &[(PlayerRef, Option<String>)], tick: u64) {
    let rushes: Vec<(i32, (u64, u32))> = RUSHING.lock().map(|r| r.iter().map(|(k, v)| (*k, *v)).collect()).unwrap_or_default();
    for (id, (began, hits)) in rushes {
        let Some((p, _)) = players.iter().find(|(p, _)| p.entity().id() as i32 == id) else {
            RUSHING.lock().ok().map(|mut r| r.remove(&id));
            continue;
        };
        let level = rush_level(hits);
        if tick >= began + RUSH_TICKS {
            RUSHING.lock().ok().map(|mut r| r.remove(&id));
            let (_, _, _, amp, secs) = RUSH_LEVELS[level - 1];
            if let (Some(living), Some(key)) = (host.living(p.entity()), host.effect_key("minecraft:weakness")) {
                living.add_effect(host, &mod_api::ActiveEffect::new(key, secs * 20, amp, false, true, true));
            }
            let _ = p.action_bar(host, mod_api::Text::literal(format!("Rush over at level {level}")));
        } else if (tick - began) % 20 == 0 {
            let left = (began + RUSH_TICKS - tick) / 20;
            let next = RUSH_LEVELS.get(level).map_or(String::new(), |n| format!(" · {} hits to level {}", n.0 - hits, level + 1));
            let _ = p.action_bar(host, mod_api::Text::literal(format!("Rush level {level} · {left}s{next}")));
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
        assert_eq!((rush_level(0), rush_level(19), rush_level(20), rush_level(139), rush_level(140), rush_level(999)), (1, 1, 2, 4, 5, 5));
        assert!(RUSH_LEVELS.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1 && w[0].4 > w[1].4));
        let r: Vec<f32> = (0..1000).map(|_| roll()).collect();
        assert!(r.iter().all(|x| (0.0..1.0).contains(x)) && r.iter().filter(|x| **x < 0.15).count() > 80);
        assert!(of(Some("lunatic:yagokoro_eirin")).is_some_and(|a| a.group_heal.is_some_and(|g| g.2 == 1200)));
        assert!(of(Some("lunatic:fujiwara_no_mokou")).is_some_and(|a| a.ignite > 0));
        assert!(of(Some("lunatic:hakurei_reimu")).is_none());
        assert!(healed_kind("minecraft:cow") && healed_kind("alice_dolls:doll") && !healed_kind("minecraft:zombie"));
    }
}
