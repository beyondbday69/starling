// 3D GUI's row in Options > Mods.
fn gui3d_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::gui3d_glue as glue;
    mods.push(crate::game::native_hooks::NativeMod {
        id: glue::ID.into(),
        title: format!("3D GUI {}", glue::VERSION),
        description: glue::DESCRIPTION.into(),
        keys: vec![],
    });
}
