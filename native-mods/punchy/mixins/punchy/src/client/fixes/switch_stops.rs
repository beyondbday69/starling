//! Port of `punchy.client.fixes.SwitchStops`: the "switching
//! stops the current action" fix — in vanilla Java, switching
//! the held item cancels item use; Punchy's clips keyed to the
//! old item must stop too, and this is the decision both the
//! engine glue and the hand pass consult.

/// Whether an item switch stops the in-progress action clips
/// (swing/use) for the hand: yes when the item actually changed
/// (a same-item slot switch does not stop, matching the fix's
/// Java behaviour).
pub fn switch_stops_action(old_item: &str, new_item: &str) -> bool {
    old_item != new_item
}
