//! Port of `punchy.client.menu.api.MenuRegistry`: the registered
//! providers, in registration order.

use super::menu_provider::MenuProvider;

/// The provider registry.
#[derive(Default)]
pub struct MenuRegistry {
    providers: Vec<Box<dyn MenuProvider>>,
}

impl MenuRegistry {
    /// Java's `MenuRegistry.global()`: a fresh registry with Punchy's
    /// own provider registered (the glue keeps one per menu open).
    pub fn with_punchy() -> Self {
        let mut registry = Self::default();
        registry.register(Box::new(
            crate::client::menu::punchy::punchy_menu::PunchyMenu,
        ));
        registry
    }

    pub fn register(&mut self, provider: Box<dyn MenuProvider>) {
        self.providers.push(provider);
    }

    pub fn providers(&self) -> &[Box<dyn MenuProvider>] {
        &self.providers
    }

    /// Build the full model from every provider.
    pub fn build_model(
        &self,
        ctx: &mut super::menu_context::MenuContext,
    ) -> super::menu_model::MenuModel {
        let mut builder = super::menu_builder::MenuBuilder::default();
        for provider in &self.providers {
            provider.build(ctx, &mut builder);
        }
        builder.build()
    }
}
