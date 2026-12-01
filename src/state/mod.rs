use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{OnceLock, RwLock};

use crate::data::get_provider_state;
use crate::keybinds::AfterAction;
use crate::protos::generated_proto::providerstate::ProviderStateResponse;
use crate::protos::generated_proto::query::QueryResponse;
use crate::ui::window::{
    clear_global_keybind_hints, handle_grid_setting, set_global_keybind_hints,
};

static STATE: OnceLock<RwLock<AppState>> = OnceLock::new();

#[derive(Debug, Clone, Default)]
pub struct AppState {
    global_provider_actions: Option<Vec<String>>,
    error: String,
    async_after: Option<AfterAction>,
    hide_qa: bool,
    has_elephant: bool,
    stay_open_explicit_provider: bool,
    is_connected: bool,
    is_connecting: bool,
    dmenu_keep_open: bool,
    dmenu_exit_after: bool,
    dmenu_current: i64,
    initial_height: Option<i32>,
    initial_width: Option<i32>,
    initial_max_height: Option<i32>,
    initial_max_width: Option<i32>,
    initial_min_height: Option<i32>,
    initial_min_width: Option<i32>,
    parameter_width: Option<i32>,
    parameter_height: Option<i32>,
    parameter_min_height: Option<i32>,
    parameter_min_width: Option<i32>,
    parameter_max_height: Option<i32>,
    parameter_max_width: Option<i32>,
    last_query_by_provider: HashMap<String, String>,
    query_history: VecDeque<String>,
    history_cursor: Option<usize>,
    history_draft: String,
    placeholder: String,
    initial_placeholder: String,
    available_themes: HashSet<String>,
    provider: String,
    prefix_provider: String,
    theme: String,
    is_service: bool,
    is_grid: bool,
    no_search: bool,
    no_hints: bool,
    input_only: bool,
    password_mode: bool,
    select_single: bool,
    index: bool,
    is_dmenu: bool,
    is_actions_menu: bool,
    action_menu_item: QueryResponse,
    action_menu_prefix: Option<String>,
    action_menu_query: String,
    is_emergency: bool,
    is_param_close: bool,
    is_auto_launched: bool,
    current_prefix: String,
    current_set: String,
    is_visible: bool,
    query: String,
}

pub fn init_app_state() {
    STATE
        .set(RwLock::new(AppState::default()))
        .expect("can't init appstate");
}

pub fn get_theme() -> String {
    STATE.get().unwrap().read().unwrap().theme.clone()
}

pub fn set_theme(val: String) {
    STATE.get().unwrap().write().unwrap().theme = val
}

pub fn set_global_provider_actions(val: Option<Vec<String>>) {
    STATE
        .get()
        .unwrap()
        .write()
        .unwrap()
        .global_provider_actions = val;
}

pub fn get_global_provider_actions() -> Option<Vec<String>> {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .global_provider_actions
        .clone()
}

pub fn get_async_after() -> Option<AfterAction> {
    STATE.get().unwrap().read().unwrap().async_after.clone()
}

pub fn set_async_after(val: Option<AfterAction>) {
    STATE.get().unwrap().write().unwrap().async_after = val
}

pub fn get_current_prefix() -> String {
    STATE.get().unwrap().read().unwrap().current_prefix.clone()
}

pub fn set_current_prefix(val: String) {
    STATE.get().unwrap().write().unwrap().current_prefix = val
}

pub fn get_current_set() -> String {
    STATE.get().unwrap().read().unwrap().current_set.clone()
}

pub fn set_current_set(val: String) {
    STATE.get().unwrap().write().unwrap().current_set = val
}

pub fn get_provider() -> String {
    STATE.get().unwrap().read().unwrap().provider.clone()
}

pub fn set_provider(val: String) {
    STATE.get().unwrap().write().unwrap().provider = val.clone();
    handle_grid_setting();
}

pub fn get_prefix_provider() -> String {
    STATE.get().unwrap().read().unwrap().prefix_provider.clone()
}

pub fn set_prefix_provider(val: String) {
    let changed = {
        let state = STATE.get().unwrap().read().unwrap();
        state.prefix_provider != val
    };

    STATE.get().unwrap().write().unwrap().prefix_provider = val.clone();

    if !val.is_empty() {
        get_provider_state(val);
    } else {
        clear_global_keybind_hints();
    }

    if changed {
        handle_grid_setting();
    }
}

pub fn get_initial_placeholder() -> String {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .initial_placeholder
        .clone()
}

pub fn set_initial_placeholder(val: String) {
    STATE.get().unwrap().write().unwrap().initial_placeholder = val
}

pub fn get_placeholder() -> String {
    STATE.get().unwrap().read().unwrap().placeholder.clone()
}

pub fn set_placeholder(val: String) {
    STATE.get().unwrap().write().unwrap().placeholder = val
}

pub fn get_error() -> String {
    STATE.get().unwrap().read().unwrap().error.clone()
}

pub fn set_error(val: String) {
    STATE.get().unwrap().write().unwrap().error = val
}

pub fn get_last_query(provider: &str) -> String {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .last_query_by_provider
        .get(provider)
        .map_or_else(String::default, String::to_owned)
}

pub fn set_last_query(provider: String, val: String) {
    STATE
        .get()
        .unwrap()
        .write()
        .unwrap()
        .last_query_by_provider
        .insert(provider, val);
}

/// Records a finished query, newest last. An older identical entry moves to
/// the end, and the oldest entries drop once `max` is exceeded.
pub fn push_query_history(query: &str, max: usize) {
    let query = query.trim();
    let mut state = STATE.get().unwrap().write().unwrap();

    state.history_cursor = None;
    state.history_draft.clear();

    if max == 0 || query.is_empty() {
        return;
    }

    state.query_history.retain(|q| q != query);
    state.query_history.push_back(query.to_string());

    while state.query_history.len() > max {
        state.query_history.pop_front();
    }
}

/// Steps through the history. `older` moves towards older queries; moving
/// newer than the newest entry restores the text that was being typed.
/// Returns the text to show, or `None` if there's nothing to move to.
pub fn step_query_history(current: &str, older: bool) -> Option<String> {
    let mut state = STATE.get().unwrap().write().unwrap();
    let len = state.query_history.len();

    if len == 0 {
        return None;
    }

    let next = match (state.history_cursor, older) {
        (None, true) => {
            state.history_draft = current.to_string();
            Some(len - 1)
        }
        (None, false) => return None,
        (Some(0), true) => return None,
        (Some(i), true) => Some(i - 1),
        (Some(i), false) if i + 1 < len => Some(i + 1),
        (Some(_), false) => None,
    };

    state.history_cursor = next;

    Some(match next {
        Some(i) => state.query_history[i].clone(),
        None => std::mem::take(&mut state.history_draft),
    })
}

pub fn set_is_service(val: bool) {
    STATE.get().unwrap().write().unwrap().is_service = val
}

pub fn set_is_grid(val: bool) {
    STATE.get().unwrap().write().unwrap().is_grid = val
}

pub fn is_grid() -> bool {
    STATE.get().unwrap().read().unwrap().is_grid
}

pub fn is_visible() -> bool {
    STATE.get().unwrap().read().unwrap().is_visible
}

pub fn set_is_visible(val: bool) {
    STATE.get().unwrap().write().unwrap().is_visible = val;
}

pub fn has_elephant() -> bool {
    STATE.get().unwrap().read().unwrap().has_elephant
}

pub fn set_has_elephant(val: bool) {
    STATE.get().unwrap().write().unwrap().has_elephant = val
}

pub fn is_connected() -> bool {
    STATE.get().unwrap().read().unwrap().is_connected
}
pub fn set_is_connected(val: bool) {
    STATE.get().unwrap().write().unwrap().is_connected = val
}

pub fn is_stay_open_explicit_provider() -> bool {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .stay_open_explicit_provider
}

pub fn set_is_stay_open_explicit_provider(val: bool) {
    STATE
        .get()
        .unwrap()
        .write()
        .unwrap()
        .stay_open_explicit_provider = val
}

pub fn is_connecting() -> bool {
    STATE.get().unwrap().read().unwrap().is_connecting
}

pub fn set_is_connecting(val: bool) {
    STATE.get().unwrap().write().unwrap().is_connecting = val
}

pub fn is_input_only() -> bool {
    STATE.get().unwrap().read().unwrap().input_only
}

pub fn set_input_only(val: bool) {
    STATE.get().unwrap().write().unwrap().input_only = val
}

pub fn is_password_mode() -> bool {
    STATE.get().unwrap().read().unwrap().password_mode
}

pub fn set_password_mode(val: bool) {
    STATE.get().unwrap().write().unwrap().password_mode = val
}

pub fn is_select_single() -> bool {
    STATE.get().unwrap().read().unwrap().select_single
}

pub fn set_select_single(val: bool) {
    STATE.get().unwrap().write().unwrap().select_single = val
}

pub fn is_index() -> bool {
    STATE.get().unwrap().read().unwrap().index
}

pub fn set_index(val: bool) {
    STATE.get().unwrap().write().unwrap().index = val
}

pub fn is_param_close() -> bool {
    STATE.get().unwrap().read().unwrap().is_param_close
}

pub fn set_param_close(val: bool) {
    STATE.get().unwrap().write().unwrap().is_param_close = val
}

pub fn is_dmenu_keep_open() -> bool {
    STATE.get().unwrap().read().unwrap().dmenu_keep_open
}

pub fn set_dmenu_keep_open(val: bool) {
    STATE.get().unwrap().write().unwrap().dmenu_keep_open = val
}

pub fn is_dmenu_exit_after() -> bool {
    STATE.get().unwrap().read().unwrap().dmenu_exit_after
}

pub fn set_dmenu_exit_after(val: bool) {
    STATE.get().unwrap().write().unwrap().dmenu_exit_after = val
}

pub fn is_dmenu() -> bool {
    STATE.get().unwrap().read().unwrap().is_dmenu
}

pub fn set_is_dmenu(val: bool) {
    STATE.get().unwrap().write().unwrap().is_dmenu = val
}

pub fn is_actions_menu() -> bool {
    STATE.get().unwrap().read().unwrap().is_actions_menu
}

pub fn set_is_actions_menu(val: bool) {
    STATE.get().unwrap().write().unwrap().is_actions_menu = val
}

pub fn get_action_menu_query() -> String {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .action_menu_query
        .clone()
}

pub fn set_action_menu_query(val: String) {
    STATE.get().unwrap().write().unwrap().action_menu_query = val
}

pub fn get_action_menu_prefix() -> Option<String> {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .action_menu_prefix
        .clone()
}

pub fn set_action_menu_prefix(val: Option<String>) {
    STATE.get().unwrap().write().unwrap().action_menu_prefix = val
}

pub fn get_action_menu_item() -> QueryResponse {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .action_menu_item
        .clone()
}

pub fn set_action_menu_item(val: QueryResponse) {
    STATE.get().unwrap().write().unwrap().action_menu_item = val
}

pub fn is_emergency() -> bool {
    STATE.get().unwrap().read().unwrap().is_emergency
}

pub fn set_is_emergency(val: bool) {
    STATE.get().unwrap().write().unwrap().is_emergency = val
}

pub fn is_hide_qa() -> bool {
    STATE.get().unwrap().read().unwrap().hide_qa
}

pub fn set_hide_qa(val: bool) {
    STATE.get().unwrap().write().unwrap().hide_qa = val
}

pub fn is_auto_launched() -> bool {
    STATE.get().unwrap().read().unwrap().is_auto_launched
}

pub fn set_is_auto_launched(val: bool) {
    STATE.get().unwrap().write().unwrap().is_auto_launched = val
}

pub fn get_query() -> String {
    STATE.get().unwrap().read().unwrap().query.clone()
}

pub fn set_query(val: &str) {
    STATE.get().unwrap().write().unwrap().query = val.to_string()
}

pub fn is_no_search() -> bool {
    STATE.get().unwrap().read().unwrap().no_search
}

pub fn set_no_search(val: bool) {
    STATE.get().unwrap().write().unwrap().no_search = val
}

pub fn is_no_hints() -> bool {
    STATE.get().unwrap().read().unwrap().no_hints
}

pub fn set_no_hints(val: bool) {
    STATE.get().unwrap().write().unwrap().no_hints = val
}

pub fn is_service() -> bool {
    STATE.get().unwrap().read().unwrap().is_service
}

pub fn set_initial_height(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().initial_height = val
}

pub fn set_initial_width(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().initial_width = val
}

pub fn set_initial_max_height(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().initial_max_height = val
}

pub fn set_initial_max_width(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().initial_max_width = val
}

pub fn set_initial_min_height(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().initial_min_height = val
}

pub fn set_initial_min_width(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().initial_min_width = val
}

pub fn get_initial_height() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().initial_height
}

pub fn get_initial_width() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().initial_width
}

pub fn get_initial_min_height() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().initial_min_height
}

pub fn get_initial_min_width() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().initial_min_width
}

pub fn get_initial_max_height() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().initial_max_height
}

pub fn get_initial_max_width() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().initial_max_width
}

pub fn set_parameter_height(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().parameter_height = val
}

pub fn set_parameter_width(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().parameter_width = val
}

pub fn set_parameter_min_height(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().parameter_min_height = val
}

pub fn set_parameter_min_width(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().parameter_min_width = val
}

pub fn set_parameter_max_height(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().parameter_max_height = val
}

pub fn set_parameter_max_width(val: Option<i32>) {
    STATE.get().unwrap().write().unwrap().parameter_max_width = val
}

pub fn get_parameter_height() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().parameter_height
}

pub fn get_parameter_width() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().parameter_width
}

pub fn get_parameter_min_height() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().parameter_min_height
}

pub fn get_parameter_min_width() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().parameter_min_width
}

pub fn get_parameter_max_height() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().parameter_max_height
}

pub fn get_parameter_max_width() -> Option<i32> {
    STATE.get().unwrap().read().unwrap().parameter_max_width
}

pub fn get_dmenu_current() -> i64 {
    STATE.get().unwrap().read().unwrap().dmenu_current
}

pub fn set_dmenu_current(val: i64) {
    STATE.get().unwrap().write().unwrap().dmenu_current = val
}

pub fn add_theme(val: String) {
    STATE
        .get()
        .unwrap()
        .write()
        .unwrap()
        .available_themes
        .insert(val);
}

pub fn has_theme(val: &str) -> bool {
    STATE
        .get()
        .unwrap()
        .read()
        .unwrap()
        .available_themes
        .contains(val)
}

pub fn set_global_provider_state(state: ProviderStateResponse) {
    if !state.actions.is_empty() {
        set_global_provider_actions(Some(state.actions.clone()));
        set_global_keybind_hints(state.actions, state.provider);
    } else {
        clear_global_keybind_hints();
    }
}
