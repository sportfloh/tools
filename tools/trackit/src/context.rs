//! Shared UI state: the values `App` provides as Leptos context, and helpers
//! for the topic list. Every context value is a `Copy` newtype, so lookups
//! never confuse two signals of the same type.

use crate::model::{EventRow, TopicHeader};
use crate::toasts::Toasts;
use crate::topics::by_most_entries;
use leptos::prelude::*;

/// Look up a context value provided by `provide_app_state`.
pub(crate) fn ctx<T: Clone + 'static>() -> T {
    use_context::<T>().unwrap_or_else(|| panic!("missing context {}", std::any::type_name::<T>()))
}

// ─── Topic list ───────────────────────────────────────────────────────────────

/// Per-topic reactive signal list. The outer signal changes only on
/// add/remove; a topic's inner signal changes only when that topic changes.
pub(crate) type TopicList = RwSignal<Vec<RwSignal<TopicHeader>>>;

/// The signal of topic `id` in `rows`.
pub(crate) fn find_topic(
    rows: &[RwSignal<TopicHeader>],
    id: &str,
) -> Option<RwSignal<TopicHeader>> {
    rows.iter()
        .find(|s| s.with_untracked(|h| h.id == id))
        .copied()
}

/// The topics in display order (see `topics::by_most_entries`). Tracks the
/// list and every header, so a changed count or name re-sorts it.
pub(crate) fn sorted_topics(topic_list: TopicList) -> Vec<RwSignal<TopicHeader>> {
    let mut rows = topic_list.get();
    rows.sort_by(|a, b| a.with(|a| b.with(|b| by_most_entries(a, b))));
    rows
}

/// Create a topic's signal owned by `owner` (the `App`), not by whichever
/// reactive scope happens to be current. Inside an event handler that is the
/// handler's view scope, e.g. the `<Show when=adding>` form, which is disposed
/// as soon as it hides; the next access to the signal then panics.
pub(crate) fn new_topic_signal(owner: &Owner, h: TopicHeader) -> RwSignal<TopicHeader> {
    owner.with(|| RwSignal::new(h))
}

/// Copy handle to the `App`'s owner, for creating topic signals from handlers.
#[derive(Clone, Copy)]
pub(crate) struct AppOwner(StoredValue<Owner, LocalStorage>);

impl AppOwner {
    pub(crate) fn new(owner: Owner) -> Self {
        AppOwner(StoredValue::new_local(owner))
    }

    /// A signal for `h` that lives as long as the app (see `new_topic_signal`).
    pub(crate) fn topic_signal(self, h: TopicHeader) -> RwSignal<TopicHeader> {
        self.0.with_value(|o| new_topic_signal(o, h))
    }
}

// ─── Screens ──────────────────────────────────────────────────────────────────

/// The overview's edit mode (rename, delete).
#[derive(Clone, Copy)]
pub(crate) struct Editing(pub(crate) RwSignal<bool>);

/// Which screens are pushed and what they show. The open/back methods set
/// each pair together.
#[derive(Clone, Copy)]
pub(crate) struct Nav {
    pub(crate) show_detail: RwSignal<bool>,
    /// Id of the topic in the detail screen.
    pub(crate) topic_id: RwSignal<String>,
    pub(crate) show_event: RwSignal<bool>,
    /// The event in the event detail screen.
    pub(crate) event: RwSignal<Option<EventRow>>,
}

impl Nav {
    fn new() -> Self {
        Nav {
            show_detail: RwSignal::new(false),
            topic_id: RwSignal::new(String::new()),
            show_event: RwSignal::new(false),
            event: RwSignal::new(None),
        }
    }

    pub(crate) fn open_topic(self, id: String) {
        self.topic_id.set(id);
        self.show_detail.set(true);
    }

    pub(crate) fn open_event(self, row: Option<EventRow>) {
        self.event.set(row);
        self.show_event.set(true);
    }

    pub(crate) fn back_from_topic(self) {
        self.show_detail.set(false);
    }

    pub(crate) fn back_from_event(self) {
        self.show_event.set(false);
    }
}

/// The id of the one row whose destructive action is revealed: a topic's
/// "Delete" confirm button, or a swiped event.
#[derive(Clone, Copy)]
pub(crate) struct Armed(RwSignal<Option<String>>);

impl Armed {
    pub(crate) fn new() -> Self {
        Armed(RwSignal::new(None))
    }

    /// Whether `id` is armed (tracked).
    pub(crate) fn is(self, id: &str) -> bool {
        self.0.with(|a| a.as_deref() == Some(id))
    }

    /// Whether any row is armed (untracked).
    pub(crate) fn any(self) -> bool {
        self.0.with_untracked(Option::is_some)
    }

    pub(crate) fn arm(self, id: String) {
        self.0.set(Some(id));
    }

    /// Arm `id`, or disarm it if it already is.
    pub(crate) fn toggle(self, id: &str) {
        self.0.update(|a| {
            *a = if a.as_deref() == Some(id) {
                None
            } else {
                Some(id.to_string())
            }
        });
    }

    /// Disarm `id` if it is the armed row.
    pub(crate) fn disarm(self, id: &str) {
        if self.0.with_untracked(|a| a.as_deref() == Some(id)) {
            self.0.set(None);
        }
    }

    pub(crate) fn clear(self) {
        self.0.set(None);
    }
}

/// The topic whose "−" was tapped and now shows a "Delete" confirm button.
#[derive(Clone, Copy)]
pub(crate) struct PendingDelete(pub(crate) Armed);

/// Events of the topic open in the detail screen, shared with the event
/// detail screen so edits there show up in the list. `all` holds every event
/// (newest first, feeds the statistics); `page` is the visible prefix.
#[derive(Clone, Copy)]
pub(crate) struct DetailEvents {
    pub(crate) page: RwSignal<Vec<EventRow>>,
    pub(crate) all: RwSignal<Vec<EventRow>>,
}

impl DetailEvents {
    /// Replace the stored copy of `row` (matched by id), keep `all` sorted
    /// newest first and refresh the visible page.
    pub(crate) fn replace(self, row: &EventRow) {
        self.all.update(|v| {
            if let Some(e) = v.iter_mut().find(|e| e.id == row.id) {
                *e = row.clone();
            }
        });
        self.resort(0);
    }

    /// Add a newly logged event at its place in time (a manual entry can be
    /// in the past) and grow the visible page by one.
    pub(crate) fn insert(self, row: &EventRow) {
        self.all.update(|v| v.push(row.clone()));
        self.resort(1);
    }

    pub(crate) fn remove(self, event_id: &str) {
        self.all.update(|v| v.retain(|e| e.id != event_id));
        self.page.update(|v| v.retain(|e| e.id != event_id));
    }

    /// Show a GPS-enriched row in the list and, if it is open, in the event
    /// detail screen.
    pub(crate) fn show_enriched(self, nav: Nav, row: &EventRow) {
        self.replace(row);
        if nav
            .event
            .with_untracked(|e| e.as_ref().is_some_and(|e| e.id == row.id))
        {
            nav.event.set(Some(row.clone()));
        }
    }

    fn resort(self, grow_page: usize) {
        self.all
            .update(|v| v.sort_by(|a, b| b.timestamp_ms.total_cmp(&a.timestamp_ms)));
        let len = self.page.with_untracked(Vec::len) + grow_page;
        self.page
            .set(self.all.with_untracked(|v| v[..len.min(v.len())].to_vec()));
    }
}

// ─── Providing it all ─────────────────────────────────────────────────────────

/// The context values `App` itself needs after providing them.
#[derive(Clone, Copy)]
pub(crate) struct AppState {
    pub(crate) topic_list: TopicList,
    pub(crate) owner: AppOwner,
    pub(crate) nav: Nav,
}

/// Create and provide every context value, plus the effects that keep them
/// consistent. Call once, from `App`.
pub(crate) fn provide_app_state() -> AppState {
    let topic_list: TopicList = RwSignal::new(Vec::new());
    let owner = AppOwner::new(Owner::current().expect("App runs inside an owner"));
    let editing = RwSignal::new(false);
    let pending_delete = Armed::new();
    let nav = Nav::new();

    provide_context(topic_list);
    provide_context(owner);
    provide_context(Toasts::new());
    provide_context(Editing(editing));
    provide_context(nav);
    provide_context(PendingDelete(pending_delete));
    provide_context(DetailEvents {
        page: RwSignal::new(Vec::new()),
        all: RwSignal::new(Vec::new()),
    });

    // Leaving edit mode cancels an armed delete.
    Effect::new(move |_| {
        if !editing.get() {
            pending_delete.clear();
        }
    });
    // The Edit/Done button disappears with the last topic, so leave edit mode
    // too; otherwise a topic added next would ignore taps.
    Effect::new(move |_| {
        if topic_list.with(Vec::is_empty) {
            editing.set(false);
        }
    });

    AppState {
        topic_list,
        owner,
        nav,
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
    wasm_bindgen_test_configure!(run_in_browser);

    /// A topic added from the `<Show when=adding>` form must survive that
    /// form's scope being disposed when the form hides.
    #[wasm_bindgen_test]
    fn topic_signal_outlives_disposed_handler_scope() {
        let app = Owner::new();
        let sig = app.with(|| {
            let form_scope = Owner::new();
            let sig = form_scope
                .with(|| new_topic_signal(&app, TopicHeader::new("t".into(), "Running".into())));
            form_scope.cleanup();
            sig
        });
        assert!(
            sig.try_get_untracked().is_some(),
            "topic signal was disposed with the handler scope"
        );
    }

    /// A topic moves up as soon as its total overtakes another's.
    #[wasm_bindgen_test]
    fn sorted_topics_follows_the_totals() {
        Owner::new().with(|| {
            let topic = |name: &str| RwSignal::new(TopicHeader::new(name.into(), name.into()));
            let (a, b) = (topic("A"), topic("B"));
            let list: TopicList = RwSignal::new(vec![a, b]);
            let order = Memo::new(move |_| sorted_topics(list));
            assert_eq!(order.get_untracked(), [a, b]);
            b.update(|h| h.count_total = 1);
            assert_eq!(order.get_untracked(), [b, a]);
            a.update(|h| h.count_total = 2);
            assert_eq!(order.get_untracked(), [a, b]);
        });
    }

    /// Arming one row disarms the other; toggling and disarming only touch
    /// the armed row.
    #[wasm_bindgen_test]
    fn armed_holds_one_row_at_a_time() {
        Owner::new().with(|| {
            let armed = Armed::new();
            armed.arm("a".into());
            armed.toggle("b");
            assert!(armed.is("b") && !armed.is("a"));
            armed.disarm("a");
            assert!(armed.any());
            armed.toggle("b");
            assert!(!armed.any());
        });
    }
}
