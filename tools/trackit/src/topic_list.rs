//! The overview's list: loading / storage error / empty states and one
//! `TopicCard` per topic.

use crate::context::{TopicList, ctx, sorted_topics};
use crate::topic_card::TopicCard;
use leptos::prelude::*;

#[component]
pub(crate) fn TopicListView(
    ready: RwSignal<bool>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let topic_list = ctx::<TopicList>();
    // Notifies only when the order or the set of topics changes, not on every
    // logged event.
    let rows = Memo::new(move |_| sorted_topics(topic_list));
    view! {
        <main class="app-main">
            <div class="topic-list">
                <Show when=move || !ready.get() && error.with(Option::is_none)>
                    <div class="loading-indicator">"Loading…"</div>
                </Show>
                <Show when=move || error.with(Option::is_some)>
                    <div class="empty-state db-error">
                        <p>"Storage unavailable."</p>
                        <p>"trackit needs IndexedDB, which this browser has blocked (private mode?)."</p>
                        <p class="db-error-detail">{move || error.get().unwrap_or_default()}</p>
                    </div>
                </Show>
                <Show when=move || ready.get() && topic_list.with(Vec::is_empty)>
                    <div class="empty-state">
                        <p>"No topics yet."</p>
                        <p>"Tap \"+\" to add one."</p>
                    </div>
                </Show>
                <For
                    each=move || rows.get()
                    key=|sig| sig.with_untracked(|h| h.id.clone())
                    children=|sig| view! { <TopicCard topic_signal=sig /> }
                />
            </div>
        </main>
    }
}
