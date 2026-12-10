use config::{Config, ConfigError, Environment, File, FileFormat};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use crate::{keybinds::Action, state::set_error};

static LOADED_CONFIG: OnceLock<Walker> = OnceLock::new();
const DEFAULT_CONFIG: &str = include_str!("../resources/config.toml");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmergencyEntry {
    pub text: String,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Walker {
    pub debug: bool,
    pub single_click_activation: bool,
    pub actions_as_menu: bool,
    pub force_keyboard_focus: bool,
    pub disable_mouse: bool,
    pub click_to_close: bool,
    pub close_when_open: bool,
    pub hide_quick_activation: bool,
    pub hide_action_hints: bool,
    pub hide_action_hints_dmenu: bool,
    pub hide_return_action: bool,
    pub keybind_symbols: bool,
    pub selection_wrap: bool,
    pub resume_last_query: bool,
    pub global_argument_delimiter: String,
    pub theme: String,
    pub exact_search_prefix: String,
    pub providers: Providers,
    pub installed_providers: Option<Vec<String>>,
    pub emergencies: Option<Vec<EmergencyEntry>>,
    pub keybinds: Keybinds,
    pub shell: Shell,
    pub as_window: bool,
    pub additional_theme_location: Option<String>,
    pub placeholders: Option<HashMap<String, Placeholder>>,
    pub columns: Option<HashMap<String, u32>>,
    pub page_jump_items: u32,
    pub autoplay_videos: bool,
    pub ext_background_effect_blur: bool,
    pub niri: Niri,
    pub blur_corner_radius: i32,
}

// Partial config for user overrides
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PartialWalker {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_last_query: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emergencies: Option<Vec<EmergencyEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub force_keyboard_focus: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub single_click_activation: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions_as_menu: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disable_mouse: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_quick_activation: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_action_hints: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_action_hints_dmenu: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autoplay_videos: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_return_action: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keybind_symbols: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click_to_close: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub close_when_open: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selection_wrap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_argument_delimiter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact_search_prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub providers: Option<PartialProviders>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_providers: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keybinds: Option<PartialKeybinds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shell: Option<PartialShell>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additional_theme_location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholders: Option<HashMap<String, Placeholder>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<HashMap<String, u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_jump_items: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_window: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext_background_effect_blur: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub niri: Option<PartialNiri>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur_corner_radius: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PartialProviders {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_results: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_history: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_preview: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefixes: Option<Vec<Prefix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clipboard: Option<PartialClipboard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sets: Option<HashMap<String, ProviderSet>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<HashMap<String, Vec<Action>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_results_provider: Option<HashMap<String, i32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub argument_delimiter: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PartialKeybinds {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub close: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub up: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub down: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toggle_exact: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_actions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_history: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resume_last_query: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quick_activate: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_down: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_up: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PartialShell {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor_top: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<Layer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor_bottom: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor_left: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor_right: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclusive_zone: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PartialClipboard {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct PartialNiri {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_on_empty_workspace: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_on_startup: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cmd_on_esc: Option<String>,
}

impl Walker {
    pub fn new() -> Result<Self, ConfigError> {
        let dirs = xdg::BaseDirectories::with_prefix("walker");
        Self::from_sources(
            dirs.find_config_file("config.toml").as_deref(),
            dirs.find_config_file("conf.d").as_deref(),
            Environment::with_prefix("WALKER").separator("_"),
            |error| {
                eprintln!("{error}");
                set_error(format!("Config: {error}"));
            },
        )
    }

    fn from_sources(
        config_file: Option<&Path>,
        fragment_dir: Option<&Path>,
        environment: Environment,
        mut report_error: impl FnMut(String),
    ) -> Result<Self, ConfigError> {
        let default_config = Config::builder()
            .add_source(File::from_str(DEFAULT_CONFIG, FileFormat::Toml))
            .build()?;

        let mut config: Walker = default_config.try_deserialize()?;

        if let Some(user_config_path) = config_file {
            let user_config = Config::builder()
                .add_source(File::from(user_config_path))
                .build()?;

            match user_config.try_deserialize() {
                Ok(res) => config.merge(res),
                Err(error) => report_error(error.to_string()),
            }
        }

        if let Some(dir) = fragment_dir.filter(|path| path.is_dir()) {
            for path in fragment_paths(dir, &mut report_error) {
                let fragment = Config::builder()
                    .add_source(File::from(path.as_path()).format(FileFormat::Toml))
                    .build()
                    .and_then(Config::try_deserialize::<PartialWalker>);
                match fragment {
                    Ok(partial) => config.merge(partial),
                    Err(error) => report_error(format!("{}: {error}", path.display())),
                }
            }
        }

        let env_config = Config::builder().add_source(environment).build()?;

        if let Ok(partial) = env_config.try_deserialize::<PartialWalker>() {
            config.merge(partial);
        }

        Ok(config)
    }

    fn merge(&mut self, partial: PartialWalker) {
        if let Some(v) = partial.debug {
            self.debug = v;
        }
        if let Some(v) = partial.resume_last_query {
            self.resume_last_query = v;
        }
        if let Some(v) = partial.emergencies {
            self.emergencies = Some(v);
        }
        if let Some(v) = partial.force_keyboard_focus {
            self.force_keyboard_focus = v;
        }
        if let Some(v) = partial.single_click_activation {
            self.single_click_activation = v;
        }
        if let Some(v) = partial.actions_as_menu {
            self.actions_as_menu = v;
        }
        if let Some(v) = partial.disable_mouse {
            self.disable_mouse = v;
        }
        if let Some(v) = partial.hide_quick_activation {
            self.hide_quick_activation = v;
        }
        if let Some(v) = partial.hide_action_hints {
            self.hide_action_hints = v;
        }
        if let Some(v) = partial.hide_action_hints_dmenu {
            self.hide_action_hints_dmenu = v;
        }
        if let Some(v) = partial.autoplay_videos {
            self.autoplay_videos = v;
        }
        if let Some(v) = partial.hide_return_action {
            self.hide_return_action = v;
        }
        if let Some(v) = partial.keybind_symbols {
            self.keybind_symbols = v;
        }
        if let Some(v) = partial.click_to_close {
            self.click_to_close = v;
        }
        if let Some(v) = partial.close_when_open {
            self.close_when_open = v;
        }
        if let Some(v) = partial.selection_wrap {
            self.selection_wrap = v;
        }
        if let Some(v) = partial.global_argument_delimiter {
            self.global_argument_delimiter = v;
        }
        if let Some(v) = partial.theme {
            self.theme = v;
        }
        if let Some(v) = partial.exact_search_prefix {
            self.exact_search_prefix = v;
        }
        if let Some(v) = partial.installed_providers {
            self.installed_providers = Some(v);
        }
        if let Some(v) = partial.additional_theme_location {
            self.additional_theme_location = Some(v);
        }
        if let Some(v) = partial.placeholders {
            self.placeholders.get_or_insert_default().extend(v);
        }
        if let Some(v) = partial.columns {
            self.columns.get_or_insert_default().extend(v);
        }
        if let Some(v) = partial.page_jump_items {
            self.page_jump_items = v;
        }
        if let Some(v) = partial.as_window {
            self.as_window = v;
        }
        if let Some(v) = partial.ext_background_effect_blur {
            self.ext_background_effect_blur = v;
        }
        if let Some(v) = partial.blur_corner_radius {
            self.blur_corner_radius = v;
        }
        if let Some(p) = partial.providers {
            self.providers.merge(p);
        }
        if let Some(k) = partial.keybinds {
            self.keybinds.merge(k);
        }
        if let Some(s) = partial.shell {
            self.shell.merge(s);
        }
        if let Some(n) = partial.niri {
            self.niri.merge(n);
        }
    }
}

fn fragment_paths(dir: &Path, report_error: &mut impl FnMut(String)) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            report_error(format!("{}: {error}", dir.display()));
            return paths;
        }
    };
    for entry in entries {
        match entry {
            Ok(entry) => {
                let path = entry.path();
                if !entry.file_name().as_encoded_bytes().starts_with(b".")
                    && path.extension().is_some_and(|ext| ext == "toml")
                    && path.is_file()
                {
                    paths.push(path);
                }
            }
            Err(error) => report_error(format!("{}: {error}", dir.display())),
        }
    }
    paths.sort_unstable_by(|a, b| a.file_name().cmp(&b.file_name()));
    paths
}

impl Providers {
    fn merge(&mut self, partial: PartialProviders) {
        if let Some(v) = partial.default {
            self.default = v;
        }
        if let Some(v) = partial.empty {
            self.empty = v;
        }
        if let Some(v) = partial.ignore_preview {
            self.ignore_preview = v;
        }
        if let Some(v) = partial.prefixes {
            for p in v {
                if let Some(p_a) = self
                    .prefixes
                    .iter_mut()
                    .find(|item| item.provider == p.provider)
                {
                    p_a.prefix = p.prefix;
                } else {
                    self.prefixes.push(p);
                }
            }
        }
        if let Some(v) = partial.sets {
            self.sets.extend(v);
        }
        if let Some(v) = partial.max_results {
            self.max_results = v;
        }
        if let Some(v) = partial.max_history {
            self.max_history = v;
        }

        if let Some(v) = partial.max_results_provider {
            v.iter().for_each(|(key, value)| {
                self.max_results_provider.insert(key.clone(), *value);
            });
        }

        if let Some(v) = partial.argument_delimiter {
            v.iter().for_each(|(key, value)| {
                self.argument_delimiter
                    .insert(key.clone(), value.to_string());
            });
        }

        if let Some(v) = partial.actions {
            v.iter().for_each(|(key, value)| {
                if !self.actions.contains_key(key) {
                    self.actions.insert(key.clone(), value.clone());
                } else {
                    let mut defaults: HashMap<String, Action> = self
                        .actions
                        .get(key)
                        .unwrap()
                        .iter()
                        .map(|action| (action.action.clone(), action.clone()))
                        .collect();

                    let user: HashMap<String, Action> = value
                        .iter()
                        .map(|action| (action.action.clone(), action.clone()))
                        .collect();

                    defaults.extend(user);

                    defaults.retain(|_, v| !v.unset.unwrap_or_default());

                    self.actions
                        .insert(key.clone(), defaults.into_values().collect());
                }
            });
        }
        if let Some(c) = partial.clipboard {
            self.clipboard.merge(c);
        }
    }
}

impl Keybinds {
    fn merge(&mut self, partial: PartialKeybinds) {
        if let Some(v) = partial.close {
            self.close = v;
        }
        if let Some(v) = partial.next {
            self.next = v;
        }
        if let Some(v) = partial.left {
            self.left = v;
        }
        if let Some(v) = partial.right {
            self.right = v;
        }
        if let Some(v) = partial.up {
            self.up = v;
        }
        if let Some(v) = partial.down {
            self.down = v;
        }
        if let Some(v) = partial.previous {
            self.previous = v;
        }
        if let Some(v) = partial.toggle_exact {
            self.toggle_exact = v;
        }
        if let Some(v) = partial.show_actions {
            self.show_actions = v;
        }
        if let Some(v) = partial.show_history {
            self.show_history = v;
        }
        if let Some(v) = partial.resume_last_query {
            self.resume_last_query = v;
        }
        if let Some(v) = partial.quick_activate {
            self.quick_activate = Some(v);
        }
        if let Some(v) = partial.page_down {
            self.page_down = v;
        }
        if let Some(v) = partial.page_up {
            self.page_up = v;
        }
    }
}

impl Shell {
    fn merge(&mut self, partial: PartialShell) {
        if let Some(v) = partial.anchor_top {
            self.anchor_top = v;
        }
        if let Some(v) = partial.anchor_bottom {
            self.anchor_bottom = v;
        }
        if let Some(v) = partial.anchor_left {
            self.anchor_left = v;
        }
        if let Some(v) = partial.anchor_right {
            self.anchor_right = v;
        }
        if let Some(v) = partial.exclusive_zone {
            self.exclusive_zone = v;
        }
        if let Some(v) = partial.layer {
            self.layer = v;
        }
    }
}

impl Clipboard {
    fn merge(&mut self, partial: PartialClipboard) {
        if let Some(v) = partial.time_format {
            self.time_format = v;
        }
    }
}

impl Niri {
    fn merge(&mut self, partial: PartialNiri) {
        if let Some(v) = partial.launch_on_empty_workspace {
            self.launch_on_empty_workspace = v;
        }
        if let Some(v) = partial.launch_on_startup {
            self.launch_on_startup = v;
        }
        if let Some(v) = partial.cmd_on_esc {
            self.cmd_on_esc = v;
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    Top,
    Overlay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shell {
    pub exclusive_zone: i32,
    pub layer: Layer,
    pub anchor_top: bool,
    pub anchor_bottom: bool,
    pub anchor_left: bool,
    pub anchor_right: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Placeholder {
    pub input: String,
    pub list: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keybinds {
    pub close: Vec<String>,
    pub next: Vec<String>,
    pub previous: Vec<String>,
    pub left: Vec<String>,
    pub right: Vec<String>,
    pub up: Vec<String>,
    pub down: Vec<String>,
    pub toggle_exact: Vec<String>,
    pub show_actions: Vec<String>,
    pub show_history: Vec<String>,
    pub resume_last_query: Vec<String>,
    pub quick_activate: Option<Vec<String>>,
    pub page_down: Vec<String>,
    pub page_up: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Providers {
    pub default: Vec<String>,
    pub empty: Vec<String>,
    pub ignore_preview: Vec<String>,
    pub max_results: i32,
    pub max_history: usize,
    pub max_results_provider: HashMap<String, i32>,
    pub argument_delimiter: HashMap<String, String>,
    pub prefixes: Vec<Prefix>,
    pub clipboard: Clipboard,
    pub actions: HashMap<String, Vec<Action>>,
    pub sets: HashMap<String, ProviderSet>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderSet {
    pub default: Vec<String>,
    pub empty: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prefix {
    pub prefix: String,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clipboard {
    pub time_format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Niri {
    pub launch_on_empty_workspace: bool,
    pub launch_on_startup: bool,
    pub cmd_on_esc: String,
}

pub fn load() -> Result<(), Box<dyn std::error::Error>> {
    LOADED_CONFIG
        .set(Walker::new()?)
        .map_err(|_| "Failed to set loaded config".into())
}

pub fn get_config() -> &'static Walker {
    LOADED_CONFIG.get().expect("config not initialized")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct ConfigDir(PathBuf);

    impl ConfigDir {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("walker-{}", gtk4::glib::uuid_string_random()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn write(&self, name: &str, contents: &str) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }

        fn load_with(
            &self,
            vars: HashMap<String, String>,
            report_error: impl FnMut(String),
        ) -> Walker {
            let main = self.0.join("config.toml");
            Walker::from_sources(
                main.exists().then_some(main.as_path()),
                Some(&self.0.join("conf.d")),
                Environment::with_prefix("WALKER")
                    .separator("_")
                    .source(Some(vars)),
                report_error,
            )
            .unwrap()
        }

        fn load(&self) -> Walker {
            self.load_with(HashMap::new(), |error| panic!("{error}"))
        }
    }

    impl Drop for ConfigDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn loads_defaults_with_missing_empty_or_non_directory_fragment_path() {
        let dir = ConfigDir::new();
        assert_eq!(dir.load().theme, "default");

        dir.write("conf.d", "ignored");
        assert_eq!(dir.load().theme, "default");

        fs::remove_file(dir.0.join("conf.d")).unwrap();
        fs::create_dir(dir.0.join("conf.d")).unwrap();
        assert_eq!(dir.load().theme, "default");
    }

    #[test]
    fn loads_main_then_sorted_fragments_then_environment() {
        let dir = ConfigDir::new();
        dir.write("config.toml", "theme = 'main'\npage_jump_items = 1");
        dir.write("conf.d/2-last.toml", "theme = 'last'");
        dir.write(
            "conf.d/10-first.toml",
            "theme = 'first'\npage_jump_items = 2",
        );

        let config = dir.load();
        assert_eq!(config.theme, "last");
        assert_eq!(config.page_jump_items, 2);

        let vars = HashMap::from([("WALKER_THEME".into(), "env".into())]);
        let config = dir.load_with(vars, |error| panic!("{error}"));
        assert_eq!(config.theme, "env");
        assert_eq!(config.page_jump_items, 2);
    }

    #[test]
    fn loads_visible_toml_files_and_symlinks_without_main_config() {
        let dir = ConfigDir::new();
        dir.write("conf.d/first.toml", "debug = true");
        dir.write("target", "theme = 'linked'");
        dir.write("conf.d/.#hidden.toml", "invalid TOML");
        dir.write("conf.d/notes.txt", "invalid TOML");
        dir.write("conf.d/subdir.toml/nested.toml", "invalid TOML");
        let fragments = dir.0.join("conf.d");
        symlink("../target", fragments.join("linked.toml")).unwrap();
        symlink("subdir.toml", fragments.join("dir-link.toml")).unwrap();
        symlink("missing", fragments.join("broken.toml")).unwrap();

        let config = dir.load();
        assert!(config.debug);
        assert_eq!(config.theme, "linked");
    }

    #[test]
    fn merges_named_entries_and_nested_settings_across_files() {
        let dir = ConfigDir::new();
        dir.write(
            "config.toml",
            r#"
            columns.files = 2
            placeholders.files = { input = "Files", list = "No files" }
            providers.sets.work = { default = ["files"], empty = [] }
            shell.exclusive_zone = 5
            "#,
        );
        dir.write(
            "conf.d/10-providers.toml",
            r#"
            columns.calc = 4
            placeholders.calc = { input = "Calculate", list = "No results" }
            providers.sets.math = { default = ["calc"], empty = [] }
            providers.prefixes = [{ provider = "files", prefix = "?" }]
            providers.max_results_provider.files = 8
            providers.argument_delimiter.files = ":"
            "#,
        );
        dir.write(
            "conf.d/20-local.toml",
            r#"
            columns.calc = 6
            shell.anchor_bottom = false
            providers.actions.files = [{ action = "opendir", unset = true }]
            providers.max_results_provider.calc = 1
            providers.argument_delimiter.calc = "="
            "#,
        );

        let config = dir.load();
        let columns = config.columns.unwrap();
        assert_eq!(columns["symbols"], 3);
        assert_eq!(columns["files"], 2);
        assert_eq!(columns["calc"], 6);
        let placeholders = config.placeholders.unwrap();
        assert!(placeholders.contains_key("default"));
        assert_eq!(placeholders["files"].input, "Files");
        assert_eq!(placeholders["calc"].input, "Calculate");
        assert_eq!(config.shell.exclusive_zone, 5);
        assert!(!config.shell.anchor_bottom);

        let providers = config.providers;
        assert_eq!(providers.sets["work"].default, ["files"]);
        assert_eq!(providers.sets["math"].default, ["calc"]);
        let mut prefixes = providers.prefixes.iter().filter(|p| p.provider == "files");
        assert_eq!(prefixes.next().unwrap().prefix, "?");
        assert!(prefixes.next().is_none());
        assert_eq!(providers.max_results_provider["files"], 8);
        assert_eq!(providers.max_results_provider["calc"], 1);
        assert_eq!(providers.argument_delimiter["files"], ":");
        assert_eq!(providers.argument_delimiter["calc"], "=");
        let actions = &providers.actions["files"];
        assert!(actions.iter().any(|a| a.action == "open"));
        assert!(!actions.iter().any(|a| a.action == "opendir"));
    }

    #[test]
    fn reports_each_invalid_fragment_and_applies_remaining_files() {
        let dir = ConfigDir::new();
        dir.write("conf.d/10-valid.toml", "theme = 'first'");
        dir.write("conf.d/20-syntax.toml", "theme = [");
        dir.write(
            "conf.d/30-type.toml",
            "theme = 'invalid'\npage_jump_items = []",
        );
        dir.write("conf.d/40-valid.toml", "debug = true");

        let mut errors = Vec::new();
        let config = dir.load_with(HashMap::new(), |error| errors.push(error));
        assert_eq!(errors.len(), 2);
        assert!(errors[0].contains("conf.d/20-syntax.toml"));
        assert!(errors[1].contains("conf.d/30-type.toml"));
        assert_eq!(config.theme, "first");
        assert!(config.debug);
    }

    #[test]
    fn loads_and_merges_history_config_and_fragments() {
        let dir = ConfigDir::new();
        let defaults = dir.load();
        assert_eq!(defaults.providers.max_history, 50);
        assert_eq!(defaults.keybinds.show_history, vec!["alt h"]);
        let history_actions = &defaults.providers.actions["history"];
        assert!(history_actions.iter().any(|a| a.action == "select"));
        assert!(history_actions.iter().any(|a| a.action == "delete"));
        assert!(history_actions.iter().any(|a| a.action == "clear"));

        dir.write(
            "config.toml",
            r#"
            [providers]
            max_history = 25

            [keybinds]
            show_history = ["ctrl alt h"]
            "#,
        );
        dir.write(
            "conf.d/10-history.toml",
            r#"
            [providers]
            max_history = 100

            [providers.actions]
            history = [{ action = "clear", unset = true }]
            "#,
        );

        let merged = dir.load();
        assert_eq!(merged.providers.max_history, 100);
        assert_eq!(merged.keybinds.show_history, vec!["ctrl alt h"]);
        let merged_actions = &merged.providers.actions["history"];
        assert!(merged_actions.iter().any(|a| a.action == "select"));
        assert!(merged_actions.iter().any(|a| a.action == "delete"));
        assert!(!merged_actions.iter().any(|a| a.action == "clear"));
    }
}
