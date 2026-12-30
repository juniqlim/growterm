//! Which key does what. Running the action is up to the event loop.

use crate::platform::key_convert::keycode as kc;
use crate::platform::{KeyEventType, Modifiers};
use growterm_types::shortcut::{modifier_symbols, parse_modifiers, Chord};

/// What a Cmd shortcut asks for. On Linux the platform crate maps its own
/// combinations onto the same Cmd ones before they get here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    NewWindow,
    /// Move the active tab to a window of its own.
    DetachTab,
    /// Spread the tabs over tiled windows.
    SplitTabs,
    /// Bring the tabs of every window into this one.
    GatherTabs,
    NewTab,
    CloseTab,
    NextWindow,
    PrevWindow,
    NextTab,
    PrevTab,
    /// Counted from zero.
    SelectTab(usize),
    /// Counted from zero.
    SelectWindow(usize),
    PageUp,
    PageDown,
    ScrollToTop,
    ScrollToBottom,
    CopyInputLine,
    ToggleCopyMode,
    Copy,
    Paste,
    Search,
    ZoomIn,
    ZoomOut,
    TogglePomodoro,
    ResetPomodoro,
    ToggleResponseTimer,
    ToggleCoaching,
    ToggleTransparentMode,
    ReloadConfig,
}

impl Action {
    /// Whether holding the key down keeps running the action.
    fn repeats(self) -> bool {
        !matches!(
            self,
            Action::SplitTabs
                | Action::GatherTabs
                | Action::TogglePomodoro
                | Action::ResetPomodoro
                | Action::ToggleResponseTimer
                | Action::ToggleCoaching
                | Action::ToggleTransparentMode
                | Action::ReloadConfig
        )
    }
}

/// Name in the `[shortcuts]` table, action, and the default ("" for none).
const ACTIONS: &[(&str, Action, &str)] = &[
    ("new_window", Action::NewWindow, "cmd+n"),
    ("detach_tab", Action::DetachTab, "cmd+shift+n"),
    ("split_tabs", Action::SplitTabs, "cmd+shift+d"),
    ("gather_tabs", Action::GatherTabs, "cmd+shift+m"),
    ("new_tab", Action::NewTab, "cmd+t"),
    ("close_tab", Action::CloseTab, "cmd+w"),
    ("next_window", Action::NextWindow, "cmd+`"),
    ("prev_window", Action::PrevWindow, "cmd+shift+`"),
    ("next_tab", Action::NextTab, "cmd+shift+]"),
    ("prev_tab", Action::PrevTab, "cmd+shift+["),
    ("page_up", Action::PageUp, "cmd+pageup"),
    ("page_down", Action::PageDown, "cmd+pagedown"),
    ("scroll_to_top", Action::ScrollToTop, "cmd+home"),
    ("scroll_to_bottom", Action::ScrollToBottom, "cmd+end"),
    ("copy_input_line", Action::CopyInputLine, "cmd+a"),
    ("copy_mode", Action::ToggleCopyMode, "cmd+shift+c"),
    ("copy", Action::Copy, "cmd+c"),
    ("paste", Action::Paste, "cmd+v"),
    ("search", Action::Search, "cmd+f"),
    ("zoom_in", Action::ZoomIn, "cmd+="),
    ("zoom_out", Action::ZoomOut, "cmd+-"),
    ("pomodoro", Action::TogglePomodoro, "cmd+p"),
    ("reset_pomodoro", Action::ResetPomodoro, ""),
    ("response_timer", Action::ToggleResponseTimer, "cmd+r"),
    ("coaching", Action::ToggleCoaching, ""),
    ("transparent_mode", Action::ToggleTransparentMode, ""),
    ("reload_config", Action::ReloadConfig, "cmd+shift+r"),
];

/// Shortcuts that are modifiers held with a number key: name and default.
const SELECT_TAB: (&str, &str) = ("select_tab", "cmd");
const SELECT_WINDOW: (&str, &str) = ("select_window", "cmd+option");

/// The shortcuts in force: the defaults with the user's own laid over them.
#[derive(Debug, Clone, PartialEq)]
pub struct Keymap {
    chords: Vec<(Chord, Action)>,
    select_tab: Option<Modifiers>,
    select_window: Option<Modifiers>,
    /// Hints of a platform whose keys the settings do not reach.
    fixed_hints: Option<(&'static str, Option<&'static str>)>,
    problems: Vec<String>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::new(&toml::Table::new())
    }
}

impl Keymap {
    /// The shortcuts of this platform. Linux keeps its own set, which the
    /// settings do not change.
    pub fn load(settings: &toml::Table) -> Self {
        match crate::platform::FIXED_SHORTCUT_HINTS {
            None => Self::new(settings),
            hints => Self { fixed_hints: hints, ..Self::default() },
        }
    }

    /// Read the `[shortcuts]` table. An entry that cannot be used is reported
    /// in [`Keymap::problem`] and leaves its action on the default.
    pub fn new(settings: &toml::Table) -> Self {
        let mut problems = Vec::new();
        for name in settings.keys() {
            let known = ACTIONS.iter().map(|(n, ..)| *n).chain([SELECT_TAB.0, SELECT_WINDOW.0]);
            if !known.into_iter().any(|n| n == name) {
                problems.push(format!("{name}: no such shortcut"));
            }
        }

        let chords = resolve(
            ACTIONS.iter().map(|&(name, action, default)| (name, action, default)),
            settings,
            parse_chord,
            &mut problems,
        );
        let numbers = resolve(
            [(SELECT_TAB.0, 0, SELECT_TAB.1), (SELECT_WINDOW.0, 1, SELECT_WINDOW.1)].into_iter(),
            settings,
            parse_number_modifiers,
            &mut problems,
        );
        let held_for = |id| numbers.iter().find(|(_, i)| *i == id).map(|(modifiers, _)| *modifiers);
        Self { chords, select_tab: held_for(0), select_window: held_for(1), fixed_hints: None, problems }
    }

    /// What the key does, if anything. Modifiers no shortcut asks for are
    /// ignored, so Cmd+Shift+= still zooms in; the closest match wins.
    pub fn action_for(&self, keycode: u16, held: Modifiers, event_type: KeyEventType) -> Option<Action> {
        let action = self.lookup(keycode, held)?;
        match event_type {
            KeyEventType::Press => Some(action),
            KeyEventType::Repeat => Some(action).filter(|a| a.repeats()),
            KeyEventType::Release => None,
        }
    }

    fn lookup(&self, keycode: u16, held: Modifiers) -> Option<Action> {
        let candidates: Vec<(Modifiers, Action)> = match digit_index(keycode) {
            Some(index) => [
                self.select_tab.map(|m| (m, Action::SelectTab(index))),
                self.select_window.map(|m| (m, Action::SelectWindow(index))),
            ]
            .into_iter()
            .flatten()
            .collect(),
            None => self
                .chords
                .iter()
                .filter(|(chord, _)| chord.keycode == keycode)
                .map(|(chord, action)| (chord.modifiers, *action))
                .collect(),
        };
        candidates
            .into_iter()
            .filter(|(modifiers, _)| held.contains(*modifiers))
            .max_by_key(|(modifiers, _)| modifiers.bits().count_ones())
            .map(|(_, action)| action)
    }

    /// The chord that runs an action, for menus to show.
    pub fn chord_of(&self, action: Action) -> Option<Chord> {
        self.chords.iter().find(|(_, a)| *a == action).map(|(chord, _)| *chord)
    }

    /// What to show before a tab's number.
    pub fn tab_hint(&self) -> String {
        match self.fixed_hints {
            Some((tab, _)) => tab.to_string(),
            None => self.select_tab.map(modifier_symbols).unwrap_or_default(),
        }
    }

    /// What to show before a window's number, or `None` without a shortcut.
    pub fn window_hint(&self) -> Option<String> {
        match self.fixed_hints {
            Some((_, window)) => window.map(str::to_string),
            None => self.select_window.map(modifier_symbols),
        }
    }

    /// The first entry of the settings that could not be used, and why.
    pub fn problem(&self) -> Option<&str> {
        self.problems.first().map(String::as_str)
    }
}

/// Settle which trigger each item gets. What the user wrote beats a default,
/// and between two of the user's own the one listed first in `items` wins.
fn resolve<T: Copy, K: Copy + PartialEq>(
    items: impl Iterator<Item = (&'static str, T, &'static str)> + Clone,
    settings: &toml::Table,
    parse: impl Fn(&str) -> Result<K, String>,
    problems: &mut Vec<String>,
) -> Vec<(K, T)> {
    let mut taken: Vec<(K, T, &str)> = Vec::new();
    let mut on_default = Vec::new();
    for (name, item, default) in items {
        let Some(value) = settings.get(name) else {
            on_default.push((name, item, default));
            continue;
        };
        let parsed = match value.as_str() {
            // An empty string turns the shortcut off.
            Some(text) if text.trim().is_empty() => continue,
            Some(text) => parse(text),
            None => Err("not a string".to_string()),
        };
        let usable = parsed.and_then(|key| match taken.iter().find(|(k, ..)| *k == key) {
            Some((_, _, other)) => Err(format!("same as {other}")),
            None => Ok(key),
        });
        match usable {
            Ok(key) => taken.push((key, item, name)),
            Err(why) => {
                problems.push(format!("{name}: {why}"));
                on_default.push((name, item, default));
            }
        }
    }
    for (name, item, default) in on_default {
        if default.is_empty() {
            continue;
        }
        let key = parse(default).expect("default shortcuts are valid");
        match taken.iter().find(|(k, ..)| *k == key) {
            Some((_, _, other)) => problems.push(format!("{name}: {default} now belongs to {other}")),
            None => taken.push((key, item, name)),
        }
    }
    taken.into_iter().map(|(key, item, _)| (key, item)).collect()
}

fn parse_chord(text: &str) -> Result<Chord, String> {
    let chord = Chord::parse(text)?;
    require_cmd(chord.modifiers)?;
    if digit_index(chord.keycode).is_some() {
        return Err("1-9 belong to select_tab and select_window".into());
    }
    if chord == (Chord { keycode: kc::ANSI_Q, modifiers: Modifiers::SUPER }) {
        return Err("cmd+q quits the app".into());
    }
    Ok(chord)
}

fn parse_number_modifiers(text: &str) -> Result<Modifiers, String> {
    let modifiers = parse_modifiers(text)?;
    require_cmd(modifiers)?;
    Ok(modifiers)
}

/// Keys without Cmd are the shell's.
fn require_cmd(modifiers: Modifiers) -> Result<(), String> {
    if modifiers.contains(Modifiers::SUPER) {
        Ok(())
    } else {
        Err("needs cmd".into())
    }
}

/// 0 for the 1 key, up to 8 for the 9 key.
fn digit_index(keycode: u16) -> Option<usize> {
    const DIGITS: [u16; 9] = [
        kc::ANSI_1, kc::ANSI_2, kc::ANSI_3, kc::ANSI_4, kc::ANSI_5,
        kc::ANSI_6, kc::ANSI_7, kc::ANSI_8, kc::ANSI_9,
    ];
    DIGITS.iter().position(|&digit| digit == keycode)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: Modifiers = Modifiers::SUPER;
    const SHIFT: Modifiers = Modifiers::SHIFT;
    const ALT: Modifiers = Modifiers::ALT;

    fn keymap(settings: &str) -> Keymap {
        Keymap::new(&settings.parse().unwrap())
    }

    fn press_in(keymap: &Keymap, keycode: u16, modifiers: Modifiers) -> Option<Action> {
        keymap.action_for(keycode, CMD | modifiers, KeyEventType::Press)
    }

    fn press(keycode: u16, modifiers: Modifiers) -> Option<Action> {
        press_in(&Keymap::default(), keycode, modifiers)
    }

    #[test]
    fn plain_cmd_keys() {
        let none = Modifiers::empty();
        for (keycode, action) in [
            (kc::ANSI_N, Action::NewWindow),
            (kc::ANSI_T, Action::NewTab),
            (kc::ANSI_W, Action::CloseTab),
            (kc::ANSI_GRAVE, Action::NextWindow),
            (kc::PAGE_UP, Action::PageUp),
            (kc::PAGE_DOWN, Action::PageDown),
            (kc::HOME, Action::ScrollToTop),
            (kc::END, Action::ScrollToBottom),
            (kc::ANSI_A, Action::CopyInputLine),
            (kc::ANSI_C, Action::Copy),
            (kc::ANSI_V, Action::Paste),
            (kc::ANSI_F, Action::Search),
            (kc::ANSI_EQUAL, Action::ZoomIn),
            (kc::ANSI_MINUS, Action::ZoomOut),
            (kc::ANSI_P, Action::TogglePomodoro),
            (kc::ANSI_R, Action::ToggleResponseTimer),
        ] {
            assert_eq!(press(keycode, none), Some(action));
        }
    }

    #[test]
    fn shift_gives_a_key_its_other_action() {
        for (keycode, action) in [
            (kc::ANSI_N, Action::DetachTab),
            (kc::ANSI_D, Action::SplitTabs),
            (kc::ANSI_M, Action::GatherTabs),
            (kc::ANSI_GRAVE, Action::PrevWindow),
            (kc::ANSI_LEFT_BRACKET, Action::PrevTab),
            (kc::ANSI_RIGHT_BRACKET, Action::NextTab),
            (kc::ANSI_C, Action::ToggleCopyMode),
            (kc::ANSI_R, Action::ReloadConfig),
        ] {
            assert_eq!(press(keycode, SHIFT), Some(action));
        }
    }

    #[test]
    fn keys_that_need_shift_do_nothing_without_it() {
        for keycode in [kc::ANSI_D, kc::ANSI_M, kc::ANSI_LEFT_BRACKET, kc::ANSI_RIGHT_BRACKET] {
            assert_eq!(press(keycode, Modifiers::empty()), None);
        }
    }

    #[test]
    fn a_modifier_no_shortcut_asks_for_is_ignored() {
        assert_eq!(press(kc::ANSI_EQUAL, SHIFT), Some(Action::ZoomIn));
    }

    #[test]
    fn numbers_pick_a_tab_and_with_option_a_window() {
        assert_eq!(press(kc::ANSI_1, Modifiers::empty()), Some(Action::SelectTab(0)));
        assert_eq!(press(kc::ANSI_9, Modifiers::empty()), Some(Action::SelectTab(8)));
        assert_eq!(press(kc::ANSI_3, ALT), Some(Action::SelectWindow(2)));
    }

    #[test]
    fn holding_the_key_does_not_run_one_time_actions_again() {
        let held = |keycode| Keymap::default().action_for(keycode, CMD | SHIFT, KeyEventType::Repeat);
        assert_eq!(held(kc::ANSI_D), None);
        assert_eq!(held(kc::ANSI_M), None);
        assert_eq!(held(kc::ANSI_R), None);
        assert_eq!(held(kc::ANSI_RIGHT_BRACKET), Some(Action::NextTab));
    }

    #[test]
    fn letting_go_of_a_key_does_nothing() {
        assert_eq!(Keymap::default().action_for(kc::ANSI_T, CMD, KeyEventType::Release), None);
    }

    #[test]
    fn the_defaults_do_not_collide() {
        assert_eq!(Keymap::default().problem(), None);
    }

    #[test]
    fn a_shortcut_moves_to_the_key_in_the_settings() {
        let map = keymap(r#"split_tabs = "cmd+e""#);
        assert_eq!(press_in(&map, kc::ANSI_E, Modifiers::empty()), Some(Action::SplitTabs));
        assert_eq!(press_in(&map, kc::ANSI_D, SHIFT), None);
        assert_eq!(map.chord_of(Action::SplitTabs), Some(Chord { keycode: kc::ANSI_E, modifiers: CMD }));
        assert_eq!(map.problem(), None);
    }

    #[test]
    fn two_shortcuts_can_trade_keys() {
        let map = keymap("new_tab = \"cmd+n\"\nnew_window = \"cmd+t\"");
        assert_eq!(press_in(&map, kc::ANSI_N, Modifiers::empty()), Some(Action::NewTab));
        assert_eq!(press_in(&map, kc::ANSI_T, Modifiers::empty()), Some(Action::NewWindow));
        assert_eq!(map.problem(), None);
    }

    #[test]
    fn an_empty_string_turns_a_shortcut_off() {
        let map = keymap("close_tab = \"\"\nselect_tab = \"\"\nselect_window = \"\"");
        assert_eq!(press_in(&map, kc::ANSI_W, Modifiers::empty()), None);
        assert_eq!(press_in(&map, kc::ANSI_1, ALT), None);
        assert_eq!(map.tab_hint(), "");
        assert_eq!(map.window_hint(), None);
        assert_eq!(map.problem(), None);
    }

    #[test]
    fn hints_follow_the_settings() {
        assert_eq!(Keymap::default().tab_hint(), "⌘");
        assert_eq!(Keymap::default().window_hint().as_deref(), Some("⌥⌘"));
        let map = keymap("select_tab = \"cmd+option\"\nselect_window = \"cmd\"");
        assert_eq!(map.tab_hint(), "⌥⌘");
        assert_eq!(map.window_hint().as_deref(), Some("⌘"));
        assert_eq!(press_in(&map, kc::ANSI_2, ALT), Some(Action::SelectTab(1)));
        assert_eq!(press_in(&map, kc::ANSI_2, Modifiers::empty()), Some(Action::SelectWindow(1)));
    }

    #[test]
    fn an_entry_that_cannot_be_used_keeps_the_default() {
        for (setting, problem) in [
            (r#"new_tab = "cmd+foo""#, "new_tab: unknown key \"foo\""),
            (r#"new_tab = "ctrl+t""#, "new_tab: needs cmd"),
            (r#"new_tab = "cmd+1""#, "new_tab: 1-9 belong to select_tab and select_window"),
            (r#"new_tab = "cmd+q""#, "new_tab: cmd+q quits the app"),
            ("new_tab = 3", "new_tab: not a string"),
        ] {
            let map = keymap(setting);
            assert_eq!(map.problem(), Some(problem));
            assert_eq!(press_in(&map, kc::ANSI_T, Modifiers::empty()), Some(Action::NewTab));
        }
        assert_eq!(keymap(r#"new_tap = "cmd+t""#).problem(), Some("new_tap: no such shortcut"));
    }

    #[test]
    fn the_first_of_two_equal_entries_wins() {
        let map = keymap("copy = \"cmd+e\"\nnew_tab = \"cmd+e\"");
        assert_eq!(press_in(&map, kc::ANSI_E, Modifiers::empty()), Some(Action::NewTab));
        assert_eq!(press_in(&map, kc::ANSI_C, Modifiers::empty()), Some(Action::Copy));
        assert_eq!(map.problem(), Some("copy: same as new_tab"));
    }

    #[test]
    fn taking_a_default_key_says_who_lost_it() {
        let map = keymap(r#"new_tab = "cmd+w""#);
        assert_eq!(press_in(&map, kc::ANSI_W, Modifiers::empty()), Some(Action::NewTab));
        assert_eq!(map.chord_of(Action::CloseTab), None);
        assert_eq!(map.problem(), Some("close_tab: cmd+w now belongs to new_tab"));
        // 일부러 끈 것이면 알리지 않는다.
        assert_eq!(keymap("new_tab = \"cmd+w\"\nclose_tab = \"\"").problem(), None);
    }
}
