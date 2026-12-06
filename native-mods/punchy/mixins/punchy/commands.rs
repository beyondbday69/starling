// native_hooks::Game::native_commands (a hook point): registers
// `/punchy` for chat completion.
fn punchy_commands(commands: &mut Vec<&'static str>) {
    if !commands.contains(&crate::game::punchy_glue::COMMAND_PUNCHY) {
        commands.push(crate::game::punchy_glue::COMMAND_PUNCHY);
    }
}
