//! Gensokyo Flight: in Gensokyo, Caps Lock takes you into the air. Your heart's PE and your food pay for
//! it, your Lunatic character sets how fast you fly and what your heart is like, and Shift is focus.

mod abilities;
mod boost;
mod spare;
pub mod characters;
mod heart;
mod motion;
mod roster;
mod value;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, AttributeModifier, AttributeOperation,
    ClientHost, Compound, Flow, GameMode, Holder, LevelRandomHost, ModifierLifetime, PayloadBytes,
    PayloadId, PlayerRef, Registrar, RegistrationContext, ServerHost, ServerTickEvent,
    ServerTickPhase, Tag, Text,
};

use heart::Heart;
use roster::{Kind, Perk, Special, Stats};

/// The Gensokyo Portal's dimension.
pub const GENSOKYO: &str = "gensokyo_portal:gensokyo";
/// PE a second, flying; hovering, half.
pub const FLY_PE: f32 = 2.0;
/// Food exhaustion a second, flying (four a food point): the food goes with the PE.
const FLY_FOOD: f32 = 4.0;
/// Focus: danmaku and spell cards, melee, and armour.
const FOCUS_SHOT: f32 = 1.5;
const FOCUS_MELEE: f32 = 2.0;
const FOCUS_ARMOR: f64 = 0.5;
/// Focus: the hitbox, toward its middle.
const FOCUS_SIZE: f32 = 0.6;
const ARMOR: &str = "minecraft:armor";
const ARMOR_ID: &str = "gensokyo_flight_native:focus_armor";
const MAX_HEALTH: &str = "minecraft:max_health";
const HEALTH_ID: &str = "gensokyo_flight_native:character_health";

/// Tags on each player for other mods to read: their heart's special (Touhou Items reads Range).
pub const SPECIAL_TAG: &str = "gensokyo_flight.special.";
pub const RANGE_TAG: &str = "gensokyo_flight.special.range";

const STATE: &str = "gensokyo_flight_native:state";
const KEYS: &str = "gensokyo_flight_native:keys";

#[derive(Default)]
struct Mod;

#[derive(Clone, Copy, Default)]
struct Flier {
    on: bool,
    focus: bool,
    heart: Heart,
    last: Option<[f64; 3]>,
    armor: f64,
    sent: u64,
}

#[derive(Default)]
struct Server {
    fliers: HashMap<u128, Flier>,
    /// Flying for free, by command.
    free: HashSet<u128>,
    /// Allowed to fly in the overworld too, by command.
    overworld: HashSet<u128>,
}

pub const OVERWORLD: &str = "minecraft:overworld";

fn flies_in(dimension: &str, overworld: bool) -> bool {
    dimension == GENSOKYO || (overworld && dimension == OVERWORLD)
}

static SERVER: LazyLock<Mutex<Server>> = LazyLock::new(Default::default);
/// Entity ids: players in Gensokyo (no fall damage), and those in focus with their special.
static GROUNDLESS: LazyLock<Mutex<HashSet<i32>>> = LazyLock::new(Default::default);
static FOCUSED: LazyLock<Mutex<HashSet<i32>>> = LazyLock::new(Default::default);
static SPECIALS: LazyLock<Mutex<HashMap<i32, Special>>> = LazyLock::new(Default::default);
static TICKS: AtomicU64 = AtomicU64::new(0);
static PERKS: LazyLock<Mutex<HashMap<i32, Perk>>> = LazyLock::new(Default::default);
/// Entity ids: how much harder each player's danmaku strikes, from their heart.
static HEARTFELT: LazyLock<Mutex<HashMap<i32, f32>>> = LazyLock::new(Default::default);
/// Each player's melee bonus from what they hold (`roster::WEAPON_BONUS`), by entity id.
static WEAPON: LazyLock<Mutex<HashMap<i32, f32>>> = LazyLock::new(Default::default);
/// Struck by Reisen's danmaku since the last tick: a mob loses its wits a moment, a player sees black.
static STUNNED: LazyLock<Mutex<Vec<i32>>> = LazyLock::new(Default::default);
/// Mobs Reisen stunned, and the tick they wake.
static FROZEN: LazyLock<Mutex<Vec<(u32, u64)>>> = LazyLock::new(Default::default);
/// Shion: each level of poverty (0 to 5) a little faster and quicker to heal; every 90 seconds her
/// danmaku is charged with misfortune for 10.
static POOR: LazyLock<Mutex<HashMap<u128, Poor>>> = LazyLock::new(Default::default);
/// Charged Shions by entity id, and their poverty.
static CHARGED: LazyLock<Mutex<HashMap<i32, u8>>> = LazyLock::new(Default::default);
/// Struck by charged danmaku since the last tick, and the striker's poverty.
static CURSED: LazyLock<Mutex<Vec<(i32, u8)>>> = LazyLock::new(Default::default);
const SHION_SPEED: f64 = 0.04;
const SHION_SPEED_ID: &str = "gensokyo_flight_native:shion_speed";
const SHION_HEAL_EVERY: [u64; 6] = [0, 80, 60, 50, 40, 30];
const MISFORTUNE_EVERY: u64 = 90 * 20;
const MISFORTUNE_FOR: u64 = 10 * 20;
const MISFORTUNE_HARM: f32 = 0.08;
const MISFORTUNE_TICKS: i32 = 40;

#[derive(Clone, Copy, Default)]
struct Poor {
    level: u8,
    ready: u64,
    until: u64,
}
const REISEN_SHOT: f32 = 1.1;
const STUN_TICKS: u64 = 20;
const BLIND_TICKS: i32 = 60;
const LEAP_MIN: u8 = 4;
const LEAP_MAX: u8 = 20;
const LEAP_BASE: f32 = 0.45;
const LEAP_PER: f32 = 0.0175;

/// Each player's heart, kept with them: its PE (below 0 in debt) and whether it has woken.
static KEPT: AttachmentType<(f32, bool)> = AttachmentType {
    namespace: "gensokyo_flight_native",
    name: "heart",
    default: || (0.0, false),
    codec: Some(AttachmentCodec {
        encode: encode_heart,
        decode: decode_heart,
    }),
    copy_on_death: true,
    sync: false,
};

fn encode_heart(h: &(f32, bool)) -> Result<Compound, AttachmentError> {
    Ok([
        ("pe".into(), Tag::Float(h.0.to_bits())),
        ("awake".into(), Tag::Byte(i8::from(h.1))),
    ]
    .into())
}

fn decode_heart(data: &Compound) -> Result<(f32, bool), AttachmentError> {
    match (data.get(&"pe".into()), data.get(&"awake".into())) {
        (Some(Tag::Float(pe)), Some(Tag::Byte(awake))) => Ok((f32::from_bits(*pe), *awake != 0)),
        _ => Err(AttachmentError::Decode),
    }
}

/// The heart's PE and its most, each second, for Kappa Tech's heart item to show.
static SHOWN: AttachmentType<(i32, i32)> = AttachmentType {
    namespace: "gensokyo_flight_native",
    name: "heart_shown",
    default: || (0, 0),
    codec: Some(AttachmentCodec { encode: encode_shown, decode: decode_shown }),
    copy_on_death: true,
    sync: false,
};

fn encode_shown(s: &(i32, i32)) -> Result<Compound, AttachmentError> {
    Ok([("pe".into(), Tag::Int(s.0)), ("max".into(), Tag::Int(s.1))].into())
}

fn decode_shown(data: &Compound) -> Result<(i32, i32), AttachmentError> {
    match (data.get(&"pe".into()), data.get(&"max".into())) {
        (Some(Tag::Int(pe)), Some(Tag::Int(max))) => Ok((*pe, *max)),
        _ => Err(AttachmentError::Decode),
    }
}

/// PE Apples eaten (Kappa Tech counts them here): taken into the heart.
static APPLES: AttachmentType<i32> = AttachmentType {
    namespace: "kappa_tech",
    name: "pe_apple",
    default: || 0,
    codec: Some(AttachmentCodec {
        encode: encode_apples,
        decode: decode_apples,
    }),
    copy_on_death: true,
    sync: false,
};

fn encode_apples(n: &i32) -> Result<Compound, AttachmentError> {
    Ok([("apples".into(), Tag::Int(*n))].into())
}

fn decode_apples(data: &Compound) -> Result<i32, AttachmentError> {
    match data.get(&"apples".into()) {
        Some(Tag::Int(n)) => Ok(*n),
        _ => Err(AttachmentError::Decode),
    }
}

/// PE given by Kappa Tech's command, taken into the heart.
static GIFTS: AttachmentType<i32> = AttachmentType {
    namespace: "kappa_tech",
    name: "pe_gift",
    default: || 0,
    codec: Some(AttachmentCodec { encode: encode_toll, decode: decode_toll }),
    copy_on_death: true,
    sync: false,
};

/// PE the Doll Charger took from hearts (Kappa Tech puts it in the charger).
static TOLLS: AttachmentType<i32> = AttachmentType {
    namespace: "kappa_tech",
    name: "charger_toll",
    default: || 0,
    codec: Some(AttachmentCodec { encode: encode_toll, decode: decode_toll }),
    copy_on_death: true,
    sync: false,
};

fn encode_toll(pe: &i32) -> Result<Compound, AttachmentError> {
    Ok([("pe".into(), Tag::Int(*pe))].into())
}

fn decode_toll(data: &Compound) -> Result<i32, AttachmentError> {
    match data.get(&"pe".into()) {
        Some(Tag::Int(n)) => Ok(*n),
        _ => Err(AttachmentError::Decode),
    }
}

/// The PE one PE Apple gives a heart: 3 for the smallest (12 PE), in step with its size.
fn apple_pe(stats: &Stats) -> f32 {
    3.0 * stats.max / 12.0
}

const DOLL_CHARGER: &str = "kappa_tech:doll_charger";

/// Whether the player at `at` stands on (or in) a Doll Charger.
fn on_charger(host: &dyn ServerHost, p: PlayerRef, at: Option<[f64; 3]>) -> bool {
    let (Some(at), Some(level)) = (at, p.level(host)) else {
        return false;
    };
    [0.0, 0.2].iter().any(|d| {
        let pos = [
            at[0].floor() as i32,
            (at[1] - d).floor() as i32,
            at[2].floor() as i32,
        ];
        level.block(host, pos).map(|b| b.id(host)).as_deref() == Some(DOLL_CHARGER)
    })
}

/// Rabbits: Jump Boost I (and Tewi Luck I), hidden, kept topped up.
/// A rabbit's constant gifts, kept as attribute bonuses so no effect shows for them: Jump Boost
/// I's lift and safe fall, and for Tewi Luck I's luck.
fn rabbit_effects(host: &mut dyn ServerHost, entity: mod_api::EntityRef, perk: Perk) {
    let Some(living) = host.living(entity) else { return };
    let rabbit = perk.rabbit();
    let gifts = [
        ("gensokyo_flight_native:rabbit_jump", "minecraft:jump_strength", 0.1, rabbit),
        ("gensokyo_flight_native:rabbit_fall", "minecraft:safe_fall_distance", 1.0, rabbit),
        ("gensokyo_flight_native:tewi_luck", "minecraft:luck", 1.0, perk == Perk::Tewi),
    ];
    for (name, attribute, amount, on) in gifts {
        let Some(id) = mod_api::Identifier::parse_namespaced(name) else { continue };
        let has = living.attribute_modifiers(host, attribute).unwrap_or_default().iter().any(|m| m.id == id);
        if on && !has {
            let m = AttributeModifier::new(id, amount, AttributeOperation::AddValue);
            let _ = living.replace_attribute_modifier(host, attribute, m, ModifierLifetime::Transient);
        } else if !on && has {
            let _ = living.remove_attribute_modifier(host, attribute, &id);
        }
    }
}

/// The player's perk as a tag (for other mods: Alice Dolls' hearts wait less for Tewi); others' gone.
fn tag_perk(host: &mut dyn ServerHost, entity: mod_api::EntityRef, perk: Perk) {
    let want = perk.tag();
    let tags = entity.tags(host).unwrap_or_default();
    for t in tags.iter().filter(|t| t.starts_with("gensokyo_flight.perk.") && Some(t.as_str()) != want) {
        let _ = entity.remove_tag(host, t);
    }
    if let Some(w) = want
        && !tags.iter().any(|t| t == w)
    {
        let _ = entity.add_tag(host, w);
    }
}

fn curse(host: &mut dyn ServerHost) {
    let hit: Vec<(i32, u8)> = CURSED.lock().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default();
    for (id, level) in hit {
        let Some(living) = u32::try_from(id).ok().and_then(|id| host.entity(id)).and_then(|e| host.living(e)) else {
            continue;
        };
        let ticks = MISFORTUNE_TICKS * i32::from(level.max(1));
        let strong = i32::from(level >= 4);
        for (effect, amp) in [("minecraft:unluck", strong), ("minecraft:weakness", 0), ("minecraft:slowness", strong)] {
            if let Some(key) = host.effect_key(effect) {
                living.add_effect(host, &mod_api::ActiveEffect::new(key, ticks, amp, false, true, true));
            }
        }
    }
}

fn stun(host: &mut dyn ServerHost, tick: u64) {
    curse(host);
    let hit: Vec<i32> = STUNNED.lock().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default();
    let players = host.players().server_players();
    for id in hit {
        let Ok(id) = u32::try_from(id) else { continue };
        let Some(e) = host.entity(id) else { continue };
        if players.iter().any(|p| p.entity().id() == id) {
            if let (Some(living), Some(key)) = (host.living(e), host.effect_key("minecraft:blindness")) {
                living.add_effect(host, &mod_api::ActiveEffect::new(key, BLIND_TICKS, 0, false, true, true));
            }
        } else if let Some(mob) = host.mob(e) {
            let already = FROZEN.lock().is_ok_and(|f| f.iter().any(|(m, _)| *m == id));
            if already {
                FROZEN.lock().ok().map(|mut f| f.iter_mut().filter(|(m, _)| *m == id).for_each(|(_, t)| *t = tick + STUN_TICKS));
            } else if mob.no_ai(host) == Some(false) && mob.set_no_ai(host, true) {
                FROZEN.lock().ok().map(|mut f| f.push((id, tick + STUN_TICKS)));
            }
        }
    }
    let woke: Vec<u32> = FROZEN
        .lock()
        .map(|mut f| {
            let (due, keep): (Vec<_>, Vec<_>) = f.drain(..).partition(|(_, t)| *t <= tick);
            *f = keep;
            due.into_iter().map(|(m, _)| m).collect()
        })
        .unwrap_or_default();
    for id in woke {
        if let Some(mob) = host.entity(id).and_then(|e| host.mob(e)) {
            let _ = mob.set_no_ai(host, false);
        }
    }
}

/// Extra hearts (`roster::EXTRA_HEALTH`), saved with the player; gone when the character changes.
fn extra_health(host: &mut dyn ServerHost, entity: mod_api::EntityRef, perk: Perk) {
    let Some(living) = host.living(entity) else { return };
    let Some(id) = mod_api::Identifier::parse_namespaced(HEALTH_ID) else { return };
    let extra = roster::extra_health(perk);
    let has = living
        .attribute_modifiers(host, MAX_HEALTH)
        .unwrap_or_default()
        .iter()
        .find(|m| m.id == id)
        .map(|m| m.amount);
    if extra > 0.0 {
        if has != Some(extra) {
            let m = AttributeModifier::new(id, extra, AttributeOperation::AddValue);
            let _ = living.replace_attribute_modifier(host, MAX_HEALTH, m, ModifierLifetime::Permanent);
        }
    } else if has.is_some() {
        let _ = living.remove_attribute_modifier(host, MAX_HEALTH, &id);
    }
}

/// What a player carries is worth: every slot, armour and off hand too, backpacks with what is in them.
fn carried_coins(host: &dyn ServerHost, p: PlayerRef) -> f32 {
    p.inventory_slots(host)
        .unwrap_or_default()
        .iter()
        .filter_map(|(_, s)| s.to_nbt(host))
        .map(|n| value::stack_coins(&n))
        .sum()
}

fn shion(host: &mut dyn ServerHost, p: PlayerRef, tick: u64, armor_given: f64) -> Option<u8> {
    let uuid = p.uuid();
    let living = host.living(p.entity())?;
    let mut poor = POOR.lock().ok()?.get(&uuid).copied().unwrap_or_default();
    if tick % 20 == 0 {
        let armor = living.attribute_value(host, ARMOR).unwrap_or(0.0) - armor_given;
        poor.level = value::poverty(carried_coins(host, p), armor);
        if let Some(id) = mod_api::Identifier::parse_namespaced(SHION_SPEED_ID) {
            let speed = SHION_SPEED * f64::from(poor.level);
            let m = AttributeModifier::new(id, speed, AttributeOperation::AddMultipliedBase);
            let _ = living.replace_attribute_modifier(host, "minecraft:movement_speed", m, ModifierLifetime::Transient);
        }
    }
    let every = SHION_HEAL_EVERY[usize::from(poor.level.min(5))];
    if every > 0 && tick % every == 0 && living.health(host).is_some_and(|h| h > 0.0) {
        living.heal(host, 1.0);
    }
    if poor.level > 0 && tick >= poor.ready {
        poor.ready = tick + MISFORTUNE_EVERY;
        poor.until = tick + MISFORTUNE_FOR;
        let _ = p.action_bar(host, Text::literal("Misfortune gathers in your danmaku"));
    }
    POOR.lock().ok()?.insert(uuid, poor);
    (tick < poor.until).then_some(poor.level)
}

/// Shion's speed, gone when she is someone else.
fn unshion(host: &mut dyn ServerHost, p: PlayerRef) {
    if POOR.lock().ok().and_then(|mut m| m.remove(&p.uuid())).is_some()
        && let (Some(living), Some(id)) = (host.living(p.entity()), mod_api::Identifier::parse_namespaced(SHION_SPEED_ID))
    {
        let _ = living.remove_attribute_modifier(host, "minecraft:movement_speed", &id);
    }
}

fn stats_of(player: u128) -> Stats {
    roster::stats(characters::of(player).as_deref())
}

fn is_creative(host: &dyn ServerHost, p: PlayerRef) -> bool {
    matches!(p.game_mode(host), Some(GameMode::Creative))
}

/// Into the air, or back down.
fn set_flying(host: &mut dyn ServerHost, p: PlayerRef, on: bool, stats: &Stats) {
    let Some(mut a) = p.abilities(host) else {
        return;
    };
    let creative = matches!(
        p.game_mode(host),
        Some(GameMode::Creative | GameMode::Spectator)
    );
    if on {
        a.may_fly = true;
        a.flying = true;
        a.fly_speed = motion::fly_speed(stats.speed);
    } else {
        a.may_fly = creative;
        a.flying = creative && a.flying;
        a.fly_speed = 0.05;
    }
    let _ = p.set_abilities(host, a);
}

fn set_armor(host: &mut dyn ServerHost, p: PlayerRef, f: &mut Flier) {
    let Some(living) = host.living(p.entity()) else {
        return;
    };
    let Some(id) = mod_api::Identifier::parse_namespaced(ARMOR_ID) else {
        return;
    };
    let _ = living.remove_attribute_modifier(host, ARMOR, &id);
    let base = living.attribute_value(host, ARMOR).unwrap_or(0.0);
    f.armor = if f.focus && f.on {
        base * FOCUS_ARMOR
    } else {
        0.0
    };
    if f.armor > 0.0 {
        let m = AttributeModifier::new(id, f.armor, AttributeOperation::AddValue);
        let _ = living.add_attribute_modifier(host, ARMOR, m, ModifierLifetime::Transient);
    }
}

fn server_tick(host: &mut dyn ServerHost, tick: u64) {
    let players = host.players().server_players();
    characters::online(players.iter().map(|p| p.uuid()).collect());
    let with_characters: Vec<_> = players.iter().map(|p| (*p, characters::of(p.uuid()))).collect();
    abilities::tick(host, &with_characters, tick);
    let mut groundless = HashSet::new();
    let mut focused = HashSet::new();
    let mut specials = HashMap::new();
    let mut perks = HashMap::new();
    let mut weapon = HashMap::new();
    let mut charged = HashMap::new();
    let mut heartfelt = HashMap::new();
    stun(host, tick);
    let Ok(mut s) = SERVER.lock() else { return };
    let online: HashSet<u128> = players.iter().map(|p| p.uuid()).collect();
    s.fliers.retain(|k, _| online.contains(k));
    for p in players {
        let uuid = p.uuid();
        let entity = p.entity();
        let id = entity.id() as i32;
        let stats = stats_of(uuid);
        let creative = is_creative(host, p);
        let endless = creative || s.free.contains(&uuid);
        let wide = s.overworld.contains(&uuid);
        let here = p.level(host).is_some_and(|l| flies_in(&l.dimension_id(), wide));
        let at = entity.position(host);
        let mut f = match s.fliers.get(&uuid) {
            Some(f) => *f,
            None => {
                let (pe, awake) = KEPT
                    .get_existing(host, Holder::Player(uuid))
                    .ok()
                    .flatten()
                    .unwrap_or((0.0, false));
                Flier {
                    heart: Heart::kept(pe, awake),
                    ..Flier::default()
                }
            }
        };
        // PE Apples and given PE go into the heart in every mode.
        if tick % 10 == 0 {
            let eaten = APPLES
                .get_existing(host, Holder::Player(uuid))
                .ok()
                .flatten()
                .unwrap_or(0);
            if eaten > 0 && APPLES.set(host, Holder::Player(uuid), 0).is_ok() {
                f.heart.gain(eaten as f32 * apple_pe(&stats), &stats);
            }
            let gift = GIFTS.get_existing(host, Holder::Player(uuid)).ok().flatten().unwrap_or(0);
            if gift > 0 && GIFTS.set(host, Holder::Player(uuid), 0).is_ok() {
                f.heart.gain(gift as f32, &stats);
            }
        }
        // Creative (or free): flight never runs out and needs no woken heart, and the heart itself
        // is left as survival keeps it.
        if !endless {
            f.heart.tick(0.05, &stats);
            if tick % 10 == 0 {
                if on_charger(host, p, at) && f.heart.pay_toll() {
                    let owed = TOLLS.get_existing(host, Holder::Player(uuid)).ok().flatten().unwrap_or(0);
                    let _ = TOLLS.set(host, Holder::Player(uuid), owed.saturating_add(heart::CHARGER_TOLL as i32));
                }
            }
        }
        if tick % 20 == 0 {
            let _ = KEPT.set(host, Holder::Player(uuid), (f.heart.pe, f.heart.awake));
            let _ = SHOWN.set(host, Holder::Player(uuid), (f.heart.shown().floor() as i32, stats.max.round() as i32));
            let full = f.heart.awake && f.heart.pe >= stats.max - 0.001;
            spare::second(host, uuid, full, stats.rate());
            spare::broom(host, p, stats.special == Special::Vexp);
        }
        heartfelt.insert(id, spare::danmaku_share(if endless { stats.max } else { f.heart.pe }, stats.max));
        if f.on && !here {
            f.on = false;
            f.focus = false;
            set_flying(host, p, false, &stats);
            set_armor(host, p, &mut f);
        }
        if f.on {
            let moved = match (f.last, at) {
                (Some(a), Some(b)) => (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>() > 0.0025,
                _ => false,
            };
            let mut keep = true;
            if !endless {
                let pe = if moved { FLY_PE } else { FLY_PE / 2.0 } / 20.0;
                let food = p.food(host);
                if !f.heart.spend(pe, &stats)
                    || !f.heart.usable()
                    || food.as_ref().is_some_and(|f| f.level <= 0)
                {
                    keep = false;
                } else if let Some(food) = food {
                    let _ = p.set_exhaustion(host, food.exhaustion + FLY_FOOD / 20.0);
                }
            }
            if keep {
                // Double-tapping jump drops creative flight: not this.
                if p.abilities(host).is_some_and(|a| !a.flying || !a.may_fly) {
                    set_flying(host, p, true, &stats);
                }
                if tick % 20 == 0 {
                    set_armor(host, p, &mut f);
                }
            } else {
                f.on = false;
                f.focus = false;
                set_flying(host, p, false, &stats);
                set_armor(host, p, &mut f);
                let _ = p.action_bar(host, Text::literal("Your heart is spent: you fall"));
            }
        }
        f.last = at;
        if here {
            groundless.insert(id);
        }
        if f.on && f.focus {
            focused.insert(id);
        }
        specials.insert(id, stats.special);
        let perk = Perk::of(characters::of(uuid).as_deref());
        perks.insert(id, perk);
        if perk == Perk::Shion {
            if let Some(level) = shion(host, p, tick, f.armor) {
                charged.insert(id, level);
            }
        } else if tick % 20 == 0 {
            unshion(host, p);
        }
        if roster::WEAPON_BONUS.iter().any(|r| r.0 == perk) {
            let held = host
                .living(entity)
                .and_then(|l| l.equipment(host, mod_api::EquipmentSlot::MainHand))
                .map(|s| s.item().id(host))
                .unwrap_or_default();
            let bonus = roster::weapon_bonus(perk, &held);
            if bonus != 0.0 {
                weapon.insert(id, bonus);
            }
        }
        for &(_, heal, every) in roster::REGEN.iter().filter(|r| r.0 == perk) {
            if tick % every == 0
                && let Some(living) = host.living(entity)
                && living.health(host).is_some_and(|h| h > 0.0)
            {
                living.heal(host, heal);
            }
        }
        if tick % 20 == 0 {
            tag_special(host, entity, stats.special);
            tag_perk(host, entity, perk);
            rabbit_effects(host, entity, perk);
            extra_health(host, entity, perk);
        }
        if tick % 2 == 0 {
            let state = encode(&ClientState {
                here,
                hidden: boost::granted(host, uuid),
                on: f.on,
                focus: f.focus,
                endless,
                kind: stats.kind,
                special: stats.special,
                speed: stats.speed,
                locked: !endless && f.heart.locked > 0.0,
                pe: f.heart.shown(),
                max: stats.max,
                perk,
            });
            let _ = p.send_payload(host, &PayloadId(STATE.into()), PayloadBytes(state));
            f.sent = tick;
        }
        s.fliers.insert(uuid, f);
    }
    drop(s);
    if let Ok(mut g) = GROUNDLESS.lock() {
        *g = groundless;
    }
    if let Ok(mut g) = FOCUSED.lock() {
        *g = focused;
    }
    if let Ok(mut g) = SPECIALS.lock() {
        *g = specials;
    }
    if let Ok(mut g) = PERKS.lock() {
        *g = perks;
    }
    if let Ok(mut g) = WEAPON.lock() {
        *g = weapon;
    }
    if let Ok(mut g) = CHARGED.lock() {
        *g = charged;
    }
    if let Ok(mut g) = HEARTFELT.lock() {
        *g = heartfelt;
    }
}

/// The player's special as a tag, `gensokyo_flight.special.range` and the like; others' gone.
fn tag_special(host: &mut dyn ServerHost, entity: mod_api::EntityRef, special: Special) {
    let want = (special != Special::None)
        .then(|| format!("{SPECIAL_TAG}{}", special.name().to_lowercase()));
    let tags = entity.tags(host).unwrap_or_default();
    for t in tags
        .iter()
        .filter(|t| t.starts_with(SPECIAL_TAG) && Some(t.as_str()) != want.as_deref())
    {
        let _ = entity.remove_tag(host, t);
    }
    if let Some(w) = want
        && !tags.contains(&w)
    {
        let _ = entity.add_tag(host, &w);
    }
}

/// A blow struck by hand, not a shot or a card.
fn is_melee(damage_type: &str, direct: i32, causing: i32) -> bool {
    let t = damage_type.rsplit(':').next().unwrap_or(damage_type);
    direct == causing
        && matches!(
            t,
            "player_attack"
                | "mob_attack"
                | "mob_attack_no_aggro"
                | "sting"
                | "mace_smash"
                | "spear"
        )
}

/// From a client: Caps Lock pressed (toggle), and whether Shift is held.
fn keys(host: &mut dyn ServerHost, player: PlayerRef, toggle: bool, focus: bool) {
    let uuid = player.uuid();
    let stats = stats_of(uuid);
    let creative = is_creative(host, player);
    let Ok(mut s) = SERVER.lock() else { return };
    let endless = creative || s.free.contains(&uuid);
    let wide = s.overworld.contains(&uuid);
    let here = player.level(host).is_some_and(|l| flies_in(&l.dimension_id(), wide));
    let mut f = s.fliers.get(&uuid).copied().unwrap_or_default();
    if toggle && here {
        if f.on {
            f.on = false;
            f.focus = false;
            set_flying(host, player, false, &stats);
        } else if endless || f.heart.usable() {
            f.on = true;
            set_flying(host, player, true, &stats);
        } else {
            let _ = player.action_bar(host, Text::literal("Your heart is spent: wait for it"));
        }
    }
    let focus = focus && f.on;
    if focus != f.focus || toggle {
        f.focus = focus;
        set_armor(host, player, &mut f);
    }
    s.fliers.insert(uuid, f);
}

// ---- What a client knows ----

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ClientState {
    here: bool,
    /// Their heart is not shown: they are in another mod's form, with its own.
    hidden: bool,
    on: bool,
    focus: bool,
    endless: bool,
    kind: Kind,
    special: Special,
    speed: f32,
    locked: bool,
    pe: f32,
    max: f32,
    perk: Perk,
}

impl Default for Kind {
    fn default() -> Self {
        Kind::Balanced
    }
}

impl Default for Special {
    fn default() -> Self {
        Special::None
    }
}

fn encode(s: &ClientState) -> Vec<u8> {
    let flags = u8::from(s.here)
        | u8::from(s.on) << 1
        | u8::from(s.focus) << 2
        | u8::from(s.endless) << 3
        | u8::from(s.locked) << 4
        | u8::from(s.hidden) << 5;
    let mut b = vec![
        flags,
        s.kind.code(),
        s.special.code(),
        (s.speed * 100.0).round() as u8,
    ];
    b.extend_from_slice(&s.pe.to_le_bytes());
    b.extend_from_slice(&s.max.to_le_bytes());
    b.push(s.perk.code());
    b
}

fn decode(b: &[u8]) -> Option<ClientState> {
    if b.len() < 12 {
        return None;
    }
    let f = b[0];
    Some(ClientState {
        here: f & 1 != 0,
        on: f & 2 != 0,
        focus: f & 4 != 0,
        endless: f & 8 != 0,
        locked: f & 16 != 0,
        hidden: f & 32 != 0,
        kind: Kind::from_code(b[1]),
        special: Special::from_code(b[2]),
        speed: f32::from(b[3]) / 100.0,
        pe: f32::from_le_bytes(b[4..8].try_into().ok()?),
        max: f32::from_le_bytes(b[8..12].try_into().ok()?),
        perk: Perk::from_code(b.get(12).copied().unwrap_or(0)),
    })
}

#[derive(Default)]
struct Client {
    state: ClientState,
    caps_was: bool,
    focus_sent: bool,
    /// Caps Lock pressed, and Shift pressed or let go: to send.
    toggle: bool,
    focus_changed: bool,
    /// The vertical speed this tick's flight wants, if forward or back is held.
    climb: Option<f32>,
    own: Option<i32>,
    /// A rabbit holding jump on the ground: ticks held, and the leap to make on letting go.
    charge: u8,
    holding: bool,
    leap: Option<f32>,
}

static CLIENT: LazyLock<Mutex<Client>> = LazyLock::new(Default::default);

fn movement_input(host: &dyn ClientHost, e: &mut mod_api::MovementInputEvent) {
    let Ok(mut c) = CLIENT.lock() else { return };
    if c.state.perk.rabbit() && !c.state.on {
        let grounded = host.local_player().and_then(|p| p.entity().on_ground(host)).unwrap_or(false);
        if e.jump && grounded {
            c.charge = (c.charge + 1).min(LEAP_MAX);
            c.holding = true;
            e.jump = false;
        } else if !e.jump && c.holding {
            if c.charge >= LEAP_MIN {
                c.leap = Some(LEAP_BASE + LEAP_PER * f32::from(c.charge));
            } else {
                e.jump = true;
            }
            c.holding = false;
            c.charge = 0;
        } else if !grounded {
            c.holding = false;
            c.charge = 0;
        }
    }
    let caps = host.is_key_down(boost::CAPS_LOCK);
    let pressed = caps && !c.caps_was;
    c.caps_was = caps;
    if !c.state.here {
        c.climb = None;
        return;
    }
    // In Gensokyo Caps Lock is flight; Ctrl sprints on the ground, as anywhere.
    if pressed {
        c.toggle = true;
    }
    if c.state.on {
        e.sprint = false;
    }
    if !c.state.on {
        c.climb = None;
        return;
    }
    let focus = e.sneak;
    e.sneak = false;
    let pitch = host
        .local_player()
        .and_then(|p| p.entity().rotation(host))
        .map_or(0.0, |r| r[1]);
    let forward = e.forward;
    let (f, s) = motion::steer(forward, e.strafe, pitch, focus);
    e.forward = f;
    e.strafe = s;
    c.climb = (forward.abs() > 1.0e-3).then(|| motion::climb(forward, pitch, focus, c.state.speed));
    if focus != c.focus_sent {
        c.focus_sent = focus;
        c.focus_changed = true;
    }
}

fn send_keys(host: &mut dyn ClientHost, toggle: bool, focus: bool) {
    let _ = host.send_payload_to_server(
        &PayloadId(KEYS.into()),
        PayloadBytes(vec![u8::from(toggle), u8::from(focus)]),
    );
}

fn client_tick(host: &mut dyn ClientHost) {
    let own = host.local_player().map(|p| p.entity().id() as i32);
    let leap = CLIENT.lock().ok().and_then(|mut c| c.leap.take());
    if let Some(v) = leap {
        let vy = host.local_player().and_then(|p| p.entity().velocity(host)).map_or(0.0, |v| v[1] as f32);
        host.push_player([0.0, v / 0.98 - vy, 0.0]);
    }
    let (toggle, changed, focus, climb, on) = {
        let Ok(mut c) = CLIENT.lock() else { return };
        c.own = own;
        (
            std::mem::take(&mut c.toggle),
            std::mem::take(&mut c.focus_changed),
            c.focus_sent,
            c.climb.take(),
            c.state.on,
        )
    };
    if toggle || changed {
        send_keys(host, toggle, focus);
    }
    if on && let Some(want) = climb {
        let vy = host
            .local_player()
            .and_then(|p| p.entity().velocity(host))
            .map_or(0.0, |v| v[1] as f32);
        host.push_player([0.0, motion::push_to(want, vy), 0.0]);
    }
}

fn receive(bytes: &[u8]) {
    if let (Some(state), Ok(mut c)) = (decode(bytes), CLIENT.lock()) {
        if !state.on {
            c.focus_sent = false;
        }
        c.state = state;
    }
}

/// The heart over the hotbar, in Gensokyo or flying: a pip a PE, and the PE it holds. Never its
/// kind or special.
const STAR_EMPTY: &str = "gensokyo_flight_native:gui/pe_star_container";
const STAR_FULL: &str = "gensokyo_flight_native:gui/pe_star_full";
const STAR_HALF: &str = "gensokyo_flight_native:gui/pe_star_half";
const STAR: f32 = 7.0;
const STAR_ROW: usize = 20;

/// The heart over the hotbar, as purple stars, one a PE: only where you can fly (Gensokyo, or the
/// Overworld when `/thflight free … overworld` allows it).
fn draw_hud(draw: &mut dyn mod_api::DrawContext) {
    let Some(s) = CLIENT.lock().ok().map(|c| c.state) else {
        return;
    };
    if !s.here || s.hidden {
        return;
    }
    let [w, h] = draw.size();
    let left = (w / 2.0 - 91.0).round();
    let y = h - 59.0;
    let max = s.max.round().max(1.0) as usize;
    let pe = s.pe;
    let tint = s.locked.then_some(0xFFFF_6060);
    for k in 0..max {
        let px = left + (k % STAR_ROW) as f32 * (STAR + 2.0);
        let py = y - (k / STAR_ROW) as f32 * (STAR + 1.0);
        let at = [px, py, STAR, STAR];
        draw.sprite(STAR_EMPTY, [0.0, 0.0, STAR, STAR], at, None);
        let held = pe - k as f32;
        if held >= 0.75 {
            draw.sprite(STAR_FULL, [0.0, 0.0, STAR, STAR], at, tint);
        } else if held >= 0.25 {
            draw.sprite(STAR_HALF, [0.0, 0.0, STAR, STAR], at, tint);
        }
    }
    let rows = max.div_ceil(STAR_ROW) as f32;
    let pe_text = if s.endless {
        format!("∞  {:.0} / {:.0} PE", pe.floor(), s.max)
    } else {
        format!("{:.0} / {:.0} PE", pe.floor(), s.max)
    };
    let mode = match (s.on, s.focus) {
        (true, true) => " · FOCUS",
        (true, false) => " · FLYING",
        _ => " · Caps Lock: fly",
    };
    // Only the heart and what it holds: its kind and special stay hidden.
    let label = format!("Heart {pe_text}{mode}");
    draw.text(
        &label,
        [left, y - (STAR + 1.0) * (rows - 1.0) - 10.0],
        if s.locked { 0xFFFF_7070 } else { 0xFFE8_9CFF },
        true,
    );
}

// ---- The payloads ----

struct Packet(&'static str);

impl mod_api::IPayloadHandler for Packet {
    fn handle(
        &self,
        bytes: mod_api::PayloadBytes,
        context: &mut dyn mod_api::IPayloadContext,
    ) -> Result<(), mod_api::PayloadHandleError> {
        if self.0 == boost::SPENT {
            if let (Ok(player), Ok(host)) = (context.player(), context.server_host()) {
                boost::spent(host, player, &bytes.0);
            }
        } else if self.0 == boost::STATE {
            if context.client_host().is_ok() {
                boost::receive(&bytes.0);
            }
        } else if self.0 == KEYS {
            let toggle = bytes.0.first().is_some_and(|b| *b != 0);
            let focus = bytes.0.get(1).is_some_and(|b| *b != 0);
            if let Ok(player) = context.player() {
                if let Ok(host) = context.server_host() {
                    keys(host, player, toggle, focus);
                }
            }
        } else if context.client_host().is_ok() {
            receive(&bytes.0);
        }
        Ok(())
    }
}

#[mod_api::horizon_mod]
impl mod_api::Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let mut handlers = r.payload_handlers();
        let payloads = handlers.registrar("1");
        payloads
            .optional()
            .play_to_client(PayloadId(STATE.into()), Some(Arc::new(Packet(STATE))));
        payloads
            .optional()
            .play_to_server(PayloadId(KEYS.into()), Arc::new(Packet(KEYS)));
        payloads
            .optional()
            .play_to_client(PayloadId(boost::STATE.into()), Some(Arc::new(Packet(boost::STATE))));
        payloads
            .optional()
            .play_to_server(PayloadId(boost::SPENT.into()), Arc::new(Packet(boost::SPENT)));
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if matches!(
            event.phase,
            ServerTickPhase::ServerTickEnd {
                world_running: true
            }
        ) {
            server_tick(host, TICKS.fetch_add(1, Ordering::Relaxed));
            boost::server_tick(host);
        }
    }

    fn movement_input(&self, host: &dyn ClientHost, event: &mut mod_api::MovementInputEvent) {
        if boost::active() {
            boost::movement_input(host, event);
        } else {
            movement_input(host, event);
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut mod_api::ClientTickPostEvent) {
        if boost::active() {
            boost::client_tick(host);
        } else {
            client_tick(host);
        }
    }

    fn render_gui_post(&self, _: &dyn ClientHost, event: &mut mod_api::RenderGuiPostEvent<'_>) {
        draw_hud(&mut *event.draw);
    }

    /// No fall damage anywhere in Gensokyo.
    fn living_fall(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::LivingFallEvent<'_>,
    ) -> Flow {
        let id = event.entity as i32;
        let own = CLIENT
            .lock()
            .ok()
            .and_then(|c| (c.state.here).then_some(c.own).flatten());
        if GROUNDLESS.lock().is_ok_and(|g| g.contains(&id)) || own == Some(id) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    /// Focus shrinks the hitbox toward its middle.
    fn entity_size(&self, _: &dyn mod_api::Host, event: &mut mod_api::EntitySizeEvent<'_>) {
        let id = event.entity.id() as i32;
        let own = CLIENT
            .lock()
            .ok()
            .and_then(|c| (c.state.on && c.state.focus).then_some(c.own).flatten());
        if FOCUSED.lock().is_ok_and(|f| f.contains(&id)) || own == Some(id) {
            for v in event.size.iter_mut() {
                *v *= FOCUS_SIZE;
            }
        }
    }

    /// Focus: danmaku and spell cards half again as strong, melee twice. A Danmaku heart's shots
    /// a fifth stronger, always. No fall damage in Gensokyo.
    fn living_incoming_damage(
        &self,
        _: &mut dyn LevelRandomHost,
        event: &mut mod_api::LivingIncomingDamageEvent<'_>,
    ) -> Flow {
        if event.kind.ends_with(":fall")
            && GROUNDLESS.lock().is_ok_and(|g| g.contains(&event.entity))
        {
            return Flow::Cancel;
        }
        let causing = event.source.causing;
        if causing == 0 || causing == event.entity {
            return Flow::Continue;
        }
        let melee = is_melee(event.source.damage_type, event.source.direct, causing);
        let focus = FOCUSED.lock().is_ok_and(|f| f.contains(&causing));
        let special = SPECIALS
            .lock()
            .ok()
            .and_then(|s| s.get(&causing).copied())
            .unwrap_or(Special::None);
        let mut k = 1.0;
        if focus {
            k *= if melee { FOCUS_MELEE } else { FOCUS_SHOT };
        }
        if !melee && special == Special::Danmaku {
            k *= 1.0 + Special::Danmaku.share();
        }
        if !melee && let Some(share) = HEARTFELT.lock().ok().and_then(|h| h.get(&causing).copied()) {
            k *= 1.0 + share;
        }
        let perk = PERKS.lock().ok().and_then(|p| p.get(&causing).copied()).unwrap_or_default();
        if !melee && let Some(level) = CHARGED.lock().ok().and_then(|c| c.get(&causing).copied()) {
            k *= 1.0 + MISFORTUNE_HARM * f32::from(level);
            CURSED.lock().ok().map(|mut s| if s.len() < 64 { s.push((event.entity, level)) });
        }
        if !melee && perk == Perk::Reisen {
            k *= REISEN_SHOT;
            STUNNED.lock().ok().map(|mut s| if s.len() < 64 { s.push(event.entity) });
        }
        let bonus = if melee {
            WEAPON.lock().ok().and_then(|w| w.get(&causing).copied()).unwrap_or(0.0) + abilities::melee_hit(causing, event.entity)
        } else {
            0.0
        };
        let short = event.source.damage_type.rsplit(':').next().unwrap_or(event.source.damage_type);
        k *= abilities::lucky(causing, melee, short == "arrow", short == "thrown" && event.source.direct == 0);
        if !melee {
            abilities::shot_hit(causing, event.entity);
        }
        if k != 1.0 || bonus != 0.0 {
            let d = event.container.new_damage();
            event.container.set_new_damage((d + bonus) * k);
        }
        Flow::Continue
    }

    fn register_commands(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::RegisterCommandsEvent<'_>,
    ) {
        for line in [
            "thflight free <player:player> <free:boolean>",
            "thflight free <player:player> <free:boolean> gensokyo",
            "thflight free <player:player> <free:boolean> overworld",
        ] {
            event.commands.push(mod_api::Command::op(line, 2));
        }
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut mod_api::RunModCommandEvent<'_>,
    ) -> Flow {
        let c = event.command;
        if c.literals.first().map(|l| l.trim_start_matches('/')) != Some("thflight") {
            return Flow::Continue;
        }
        let mut player = None;
        let mut free = None;
        for a in &c.arguments {
            match &a.value {
                mod_api::CommandArgumentValue::Player(p) => player = Some(*p),
                mod_api::CommandArgumentValue::Boolean(b) => free = Some(*b),
                _ => {}
            }
        }
        let (Some(p), Some(free)) = (player, free) else {
            return Flow::Continue;
        };
        let overworld = c.literals.iter().any(|l| l == "overworld");
        if let Ok(mut s) = SERVER.lock() {
            if free {
                s.free.insert(p.uuid());
                if overworld {
                    s.overworld.insert(p.uuid());
                } else {
                    s.overworld.remove(&p.uuid());
                }
            } else {
                s.free.remove(&p.uuid());
                s.overworld.remove(&p.uuid());
            }
        }
        let name = p.name(host).unwrap_or_default();
        let line = match (free, overworld) {
            (true, true) => format!("{name} flies free in Gensokyo and the Overworld"),
            (true, false) => format!("{name} flies free in Gensokyo"),
            (false, _) => format!("{name}'s flight costs again, in Gensokyo only"),
        };
        let _ = p.tell(host, Text::literal(&line));
        Flow::Cancel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overworld_needs_the_command() {
        assert!(flies_in(GENSOKYO, false));
        assert!(!flies_in(OVERWORLD, false));
        assert!(flies_in(OVERWORLD, true));
        assert!(!flies_in("minecraft:the_nether", true));
    }

    #[test]
    fn the_state_crosses_whole() {
        let s = ClientState {
            here: true,
            hidden: false,
            on: true,
            focus: false,
            endless: false,
            kind: Kind::Quick,
            special: Special::Redline,
            speed: 1.25,
            locked: true,
            pe: 12.5,
            max: 18.0,
            perk: Perk::Reisen,
        };
        assert_eq!(decode(&encode(&s)), Some(s));
        assert_eq!(decode(&[1, 2]), None);
    }

    #[test]
    fn an_apple_fills_a_quarter_of_any_heart() {
        let small = roster::stats(Some("lunatic:cirno"));
        assert_eq!(small.max, 12.0);
        assert_eq!(apple_pe(&small), 3.0);
        let big = roster::stats(Some("lunatic:patchouli_knowledge"));
        assert_eq!(apple_pe(&big), 15.0);
    }

    #[test]
    fn shots_and_cards_are_not_melee() {
        assert!(is_melee("minecraft:player_attack", 7, 7));
        assert!(!is_melee("minecraft:thrown", 0, 7), "Touhou Items' danmaku");
        assert!(
            !is_melee("minecraft:thrown", 7, 7),
            "even named by its thrower"
        );
        assert!(!is_melee("minecraft:arrow", 9, 7));
        assert_eq!(
            RANGE_TAG,
            format!("{SPECIAL_TAG}{}", Special::Range.name().to_lowercase())
        );
    }
}
