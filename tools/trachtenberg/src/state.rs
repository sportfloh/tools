//! App-wide state, provided once by `App`.

use crate::i18n::{Lang, Texts};
use crate::problems::{LEVELS, Problem, Rng, pick_topic};
use crate::progress::Progress;
use crate::rules::Topic;
use crate::storage::persisted;
use leptos::prelude::*;

const KEY_LANG: &str = "trachtenberg.lang";
const KEY_PROGRESS: &str = "trachtenberg.progress";
const KEY_LEVEL: &str = "trachtenberg.digits";

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Home,
    Topic(Topic),
    Mixed,
}

/// `Copy` handle to the signals; every signal is owned by `App`.
#[derive(Clone, Copy)]
pub struct AppState {
    pub screen: RwSignal<Screen>,
    lang: RwSignal<String>,
    level: RwSignal<String>,
    progress_json: RwSignal<String>,
    pub progress: Memo<Progress>,
}

impl AppState {
    /// Create the state from what is stored; call once, in `App`.
    pub fn provide() -> Self {
        let progress_json = persisted(KEY_PROGRESS);
        let state = AppState {
            screen: RwSignal::new(Screen::Home),
            lang: persisted(KEY_LANG),
            level: persisted(KEY_LEVEL),
            progress_json,
            progress: Memo::new(move |_| progress_json.with(|json| Progress::from_json(json))),
        };
        provide_context(state);
        state
    }

    pub fn get() -> Self {
        expect_context()
    }

    /// The chosen language, or the browser's until one is chosen.
    pub fn lang(self) -> Lang {
        self.lang.with(|stored| {
            if stored.is_empty() {
                Lang::from_tag(&window().navigator().language().unwrap_or_default())
            } else {
                Lang::from_tag(stored)
            }
        })
    }

    pub fn set_lang(self, lang: Lang) {
        self.lang.set(lang.code().to_string());
    }

    pub fn t(self) -> &'static Texts {
        self.lang().texts()
    }

    /// Difficulty, `0..LEVELS`; shared by all topics.
    pub fn level(self) -> usize {
        self.level
            .with(|stored| stored.parse().ok())
            .filter(|&level| level < LEVELS)
            .unwrap_or(1)
    }

    pub fn set_level(self, level: usize) {
        self.level.set(level.to_string());
    }

    pub fn record(self, topic: Topic, correct: bool, ms: u32) {
        let mut progress = self.progress.get_untracked();
        progress.record(topic, correct, ms);
        self.progress_json.set(progress.to_json());
    }

    /// Whether mixed practice has at least two topics to mix.
    pub fn can_mix(self) -> bool {
        self.progress.with(|p| {
            Topic::all()
                .filter(|&topic| p.get(topic).is_some())
                .nth(1)
                .is_some()
        })
    }

    /// A random problem for `topic`, or of a practised topic if `None`.
    pub fn random_problem(self, topic: Option<Topic>) -> Problem {
        let mut rng = Rng::new((js_sys::Math::random() * (1u64 << 53) as f64) as u64);
        let topic = topic
            .or_else(|| self.progress.with_untracked(|p| pick_topic(&mut rng, p)))
            .unwrap_or(Topic::AnyByAny);
        Problem::random(&mut rng, topic, untrack(|| self.level()))
    }
}

/// "× 11", or the name of the general method.
pub fn topic_name(topic: Topic, t: &Texts) -> String {
    match topic {
        Topic::Times(rule) => format!("× {}", rule.multiplier),
        Topic::AnyByAny => t.any_by_any.to_string(),
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use crate::rules::RULES;
    use crate::storage::save;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    /// Effects need a running executor (mounting starts one) and an owner.
    fn runtime() -> Owner {
        leptos::mount::mount_to_body(|| ());
        let owner = Owner::new();
        owner.set();
        owner
    }

    /// The state as a fresh page load would build it.
    fn reload() -> AppState {
        AppState::provide()
    }

    #[wasm_bindgen_test]
    async fn progress_and_choices_survive_a_reload() {
        let _owner = runtime();
        for key in [KEY_LANG, KEY_LEVEL, KEY_PROGRESS] {
            save(key, "");
        }
        let state = reload();
        let topic = Topic::Times(&RULES[0]);
        state.record(topic, true, 2_000);
        state.record(Topic::AnyByAny, false, 2_000);
        state.set_lang(Lang::De);
        state.set_level(3);
        // Effects save on the next tick.
        leptos::task::tick().await;

        let state = reload();
        assert_eq!(state.lang(), Lang::De);
        assert_eq!(state.level(), 3);
        assert_eq!(
            state.progress.with(|p| p.get(topic).map(|s| s.correct)),
            Some(1)
        );
        assert!(state.can_mix());
    }

    #[wasm_bindgen_test]
    fn unusable_stored_level_falls_back() {
        let _owner = runtime();
        let state = AppState::provide();
        state.level.set("17".to_string());
        assert_eq!(state.level(), 1);
    }
}
