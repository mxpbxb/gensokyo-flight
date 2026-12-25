// Paying a spell: an awake heart's PE, then saturation (food once it is gone).
fn flight_spell_pay(game: &mut Game<'_>, cost: Cost) -> std::ops::ControlFlow<()> {
    let points = match cost {
        Cost::Levels(n) | Cost::Hunger(n) => n,
    };
    let Some(mut take) = mod_gensokyo_flight_native::spells::pay(points) else {
        return std::ops::ControlFlow::Continue(());
    };
    if let Some(body) = game.player.as_mut() {
        let food = &mut body.health.food;
        let from_saturation = take.min(food.saturation.max(0.0));
        food.saturation -= from_saturation;
        take -= from_saturation;
        if take > 1e-4 {
            food.food = (food.food - take.ceil() as i32).max(0);
            food.saturation = food.saturation.min(food.food as f32);
        }
    }
    std::ops::ControlFlow::Break(())
}
