// Whose steps the server is about to walk again.
fn wolf_shield_replayed(game: &mut Game<'_>, conn: u32) {
    let player = game.lan.as_ref().and_then(|host| host.hub.guest(conn)).map(|g| g.uuid);
    mod_gensokyo_flight_native::wolf::replays(player);
}
