//! Port of `punchy.client.menu.mc.MenuScreen`: the menu screen's
//! host-side state — the model plus the shell widgets' states.

use crate::client::menu::core::menu_state::MenuState;
use crate::client::menu::core::ui::shell_search::ShellSearch;
use crate::client::menu::core::ui::tab_list::TabList;

/// The menu screen's state.
#[derive(Clone, Debug, Default)]
pub struct MenuScreen {
    pub state: MenuState,
    pub tabs: TabList,
    pub search: ShellSearch,
}

impl MenuScreen {
    pub fn open(tab_ids: Vec<String>) -> Self {
        let mut tabs = TabList::default();
        tabs.tab_ids = tab_ids;
        Self {
            state: MenuState::open(),
            tabs,
            search: ShellSearch::default(),
        }
    }
}
