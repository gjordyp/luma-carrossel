use super::*;

fn fixture() -> State {
    let mut state = ready();
    state.inventory.apps = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]
        .map(|id| App::new(id, id))
        .to_vec();
    state.preferences.home_carousel = true;
    state.preferences.favorites = None;
    state.preferences.hidden = vec!["j".into()];
    state.preferences.app_launch_counts = BTreeMap::from([("g".into(), 9), ("c".into(), 4)]);
    state.open(0);
    state
}

fn ids(state: &State) -> Vec<&str> {
    let apps = state.carousel_apps();
    apps.into_iter().map(|app| app.id.as_str()).collect()
}

fn front(state: &State) -> String {
    let apps = state.carousel_apps();
    apps[state.carousel_index(&apps)].id.clone()
}

fn go(state: &mut State, direction: Direction) {
    let controls = controls(state);
    state.direction(direction, &controls);
}

fn settle(state: &mut State) {
    state.carousel_position = {
        let apps = state.carousel_apps();
        state.carousel_index(&apps) as f32
    };
    state.carousel_app = Some(front(state));
    state.drawer_visibility = if state.page == Page::Apps { 1. } else { 0. };
}

#[test]
fn saved_preferences_without_the_key_turn_the_carousel_on() {
    let saved: Preferences = serde_json::from_str("{}").unwrap();
    assert!(saved.home_carousel);
    let off: Preferences = serde_json::from_str(r#"{"home_carousel":false}"#).unwrap();
    assert!(!off.home_carousel);
}

#[test]
fn every_visible_app_is_listed_most_used_first() {
    let mut state = fixture();
    assert_eq!(ids(&state), ["g", "c", "a", "b", "d", "e", "f", "h", "i"]);
    assert_eq!(state.focus, Target::App("g".into()));
    state.preferences.favorites = Some(vec!["e".into()]);
    assert_eq!(ids(&state)[..3], ["e", "g", "c"]);
}

#[test]
fn left_and_right_wrap_around() {
    let mut state = fixture();
    go(&mut state, Direction::Left);
    assert_eq!(front(&state), "i");
    go(&mut state, Direction::Right);
    go(&mut state, Direction::Right);
    assert_eq!(front(&state), "c");
}

#[test]
fn the_front_app_survives_the_header_and_the_drawer() {
    let mut state = fixture();
    go(&mut state, Direction::Right);
    settle(&mut state);
    go(&mut state, Direction::Up);
    assert!(!matches!(state.focus, Target::App(_)));
    assert_eq!(front(&state), "c");
    // The empty weather widget's button sits between the header and the apps.
    go(&mut state, Direction::Down);
    if state.focus == Target::WeatherConfigure {
        go(&mut state, Direction::Down);
    }
    assert_eq!(state.focus, Target::App("c".into()));
    go(&mut state, Direction::Down);
    assert_eq!(state.page, Page::Apps);
    settle(&mut state);
    state.carousel_app = Some("c".into());
    go(&mut state, Direction::Up);
    assert_eq!(state.page, Page::Home);
    assert_eq!(state.focus, Target::App("c".into()));
}

#[test]
fn the_pointer_launches_only_the_front_card() {
    let mut state = fixture();
    settle(&mut state);
    let controls = controls(&state);
    let centre = state.hit_test(&controls, 960., 730.).unwrap();
    assert_eq!(centre, Target::App("g".into()));
    assert!(!state.carousel_select(&centre));
    let side = state.hit_test(&controls, 1400., 730.).unwrap();
    assert_eq!(side, Target::App("c".into()));
    state.pointer_focus(side.clone());
    assert_eq!(state.focus, centre);
    assert!(state.carousel_select(&side));
    assert_eq!(state.focus, side);
}

#[test]
fn the_wheel_moves_one_app_at_a_time() {
    let mut state = fixture();
    settle(&mut state);
    let controls = controls(&state);
    state.wheel_scroll(&controls, Some((960., 730.)), 0., -1.);
    assert_eq!(front(&state), "c");
    assert_eq!(state.page, Page::Home);
}

#[test]
fn moving_a_favorite_reorders_the_carousel() {
    let mut state = fixture();
    state.preferences.favorites = Some(vec!["a".into(), "b".into()]);
    state.focus = Target::App("a".into());
    state.moving = Some("a".into());
    go(&mut state, Direction::Right);
    assert_eq!(ids(&state)[..2], ["b", "a"]);
    assert_eq!(front(&state), "a");
}

#[test]
fn tv_panels_sit_beside_the_clock_and_open_lg_screens() {
    let mut state = fixture();
    assert_eq!(state.tv_panels(), 0);
    state.preferences.home_shortcuts = true;
    let last = crate::state::TV_PANELS.len() - 1;
    state.inventory.inputs.clear();
    assert_eq!(state.first_input_target(), Target::TvPanel(last));

    state.focus = Target::TvPanel(last);
    state.direction(Direction::Right, &[]);
    assert_eq!(state.focus, Target::SettingsMenu);
    for index in (0..=last).rev() {
        state.direction(Direction::Left, &[]);
        assert_eq!(state.focus, Target::TvPanel(index));
    }
    assert_eq!(
        state.activate(),
        [Effect::Launch("com.palm.app.settings#network".into())]
    );
    assert_eq!(
        crate::state::tv_panel_launch("com.palm.app.settings#network"),
        Some(("com.palm.app.settings", "network"))
    );
    assert_eq!(
        crate::state::tv_panel_launch("com.palm.app.settings#x"),
        None
    );
    assert_eq!(
        crate::state::tv_panel_launch("com.webos.app.homeconnect"),
        None
    );
}
