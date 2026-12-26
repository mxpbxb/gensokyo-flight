//! What may not be placed or used in Gensokyo: anything of Alice Dolls, Kappa Tech or Yukari Gaps
//! (their items, blocks and creatures).

use mod_api::{EntityInteractEvent, Flow, HostSide, InteractionResult, RightClickBlockEvent, RightClickItemEvent, ServerHost, Text};

/// The mods kept out of Gensokyo, by namespace.
const BANNED: [&str; 5] = ["alice_dolls", "alice_dolls_native", "kappa_tech", "yukari_gap", "yukari_gap_native"];

const SAID: &str = "That doesn't work in Gensokyo";

/// Whether `id` (`namespace:path`) belongs to a mod kept out of Gensokyo.
pub fn banned(id: &str) -> bool {
    id.split_once(':').is_some_and(|(ns, _)| BANNED.contains(&ns))
}

fn dimension_of(host: &dyn ServerHost, player: u128) -> Option<&'static str> {
    host.player(player).and_then(|p| p.entity().level(host)).map(|l| l.dimension_id())
}

fn in_gensokyo(host: &dyn ServerHost, player: u128) -> bool {
    dimension_of(host, player) == Some(crate::GENSOKYO)
}

fn refuse(host: &mut dyn ServerHost, player: u128) {
    if let Some(p) = host.player(player) {
        let _ = p.action_bar(host, Text::literal(SAID));
    }
}

pub fn right_click_item(host: HostSide<'_>, event: &mut RightClickItemEvent<'_>) -> Flow {
    let HostSide::Server(host) = host else { return Flow::Continue };
    if !banned(&event.click.stack.item().id(host)) || !in_gensokyo(host, event.click.player) {
        return Flow::Continue;
    }
    refuse(host, event.click.player);
    *event.cancellation_result = InteractionResult::Fail;
    Flow::Cancel
}

pub fn right_click_block(host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
    let HostSide::Server(host) = host else { return Flow::Continue };
    let player = event.click.player;
    let Some(dim) = dimension_of(host, player) else { return Flow::Continue };
    if dim != crate::GENSOKYO {
        return Flow::Continue;
    }
    let holding = event.click.stack.is_some_and(|s| banned(&s.item().id(host)));
    let block = host.level(dim).and_then(|l| l.block(host, event.click.pos)).is_some_and(|k| banned(&k.id(host)));
    if !holding && !block {
        return Flow::Continue;
    }
    refuse(host, player);
    *event.cancellation_result = InteractionResult::Fail;
    Flow::Cancel
}

pub fn entity_place(host: &mut dyn ServerHost, event: &mut mod_api::EntityPlaceEvent) -> Flow {
    let Some(placer) = event.placer else { return Flow::Continue };
    let in_gensokyo = placer.level(host).is_some_and(|l| l.dimension_id() == crate::GENSOKYO);
    let block = host.block_state_string(event.state).map(|s| s.split('[').next().unwrap_or_default().to_owned());
    if in_gensokyo && block.as_deref().is_some_and(banned) {
        return Flow::Cancel;
    }
    Flow::Continue
}

pub fn entity_interact(host: HostSide<'_>, event: &mut EntityInteractEvent<'_>) -> Option<InteractionResult> {
    let HostSide::Server(host) = host else { return None };
    if event.dimension != crate::GENSOKYO {
        return None;
    }
    let holding = event.stack.is_some_and(|s| banned(&s.item().id(host)));
    (banned(event.kind) || holding).then_some(InteractionResult::Fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_mods_are_kept_out() {
        for id in ["alice_dolls:shanghai_doll", "alice_dolls_native:doll", "kappa_tech:terminal", "yukari_gap:gap", "yukari_gap_native:gap"] {
            assert!(banned(id), "{id}");
        }
        for id in ["minecraft:stone", "gensokyo_flight_native:pe_apple", "thkaguyamod:gohei", "alice_dollsx:a", "kappa_techno:b", "stone"] {
            assert!(!banned(id), "{id}");
        }
    }
}
