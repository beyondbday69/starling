//! Port of `punchy.client.menu.api.MenuBuilder`: collects tabs
//! from providers into a `MenuModel`.

use super::menu_model::MenuModel;
use super::tab_builder::TabBuilder;
use super::tab_spec::TabSpec;

/// The menu builder.
#[derive(Default)]
pub struct MenuBuilder {
    tabs: Vec<TabSpec>,
}

impl MenuBuilder {
    /// Start a tab; the closure fills it through its builder.
    pub fn tab(&mut self, id: &str, build: impl FnOnce(&mut TabBuilder)) {
        let mut builder = TabBuilder::new(id);
        build(&mut builder);
        self.tabs.push(builder.build());
    }

    pub fn add_tab(&mut self, tab: TabSpec) {
        self.tabs.push(tab);
    }

    pub fn build(self) -> MenuModel {
        MenuModel { tabs: self.tabs }
    }
}
