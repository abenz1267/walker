use crate::{keybinds::Action, providers::Provider};

#[derive(Debug)]
pub struct History {
    name: &'static str,
}

impl History {
    pub fn new() -> Self {
        Self { name: "history" }
    }
}

impl Provider for History {
    fn get_name(&self) -> &str {
        self.name
    }

    fn get_keybind_hint(&self, actions: &[String]) -> Vec<Action> {
        let mut hints = self.get_actions();
        hints.retain(|hint| actions.contains(&hint.action));
        hints.sort_by_key(|hint| hint.default.unwrap_or(false));
        hints
    }

    fn get_item_layout(&self) -> String {
        include_str!("../../resources/themes/default/item_history.xml").to_string()
    }
}
