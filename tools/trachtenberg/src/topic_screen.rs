//! One topic: the Learn / Guided / Drill tabs.

use crate::drill::Drill;
use crate::guided::Guided;
use crate::learn::Learn;
use crate::rules::Topic;
use crate::state::AppState;
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Learn,
    Guided,
    Drill,
}

#[component]
pub fn TopicScreen(topic: Topic) -> impl IntoView {
    let state = AppState::get();
    let tab = RwSignal::new(Tab::Learn);
    let label = move |tab| {
        let t = state.t();
        match tab {
            Tab::Learn => t.learn,
            Tab::Guided => t.guided,
            Tab::Drill => t.drill,
        }
    };
    view! {
        <div class="segments" role="group">
            {[Tab::Learn, Tab::Guided, Tab::Drill].map(|this| view! {
                <button
                    type="button"
                    aria-pressed=move || (tab.get() == this).to_string()
                    on:click=move |_| tab.set(this)
                >
                    {move || label(this)}
                </button>
            })}
        </div>
        {move || match tab.get() {
            Tab::Learn => view! { <Learn topic=topic /> }.into_any(),
            Tab::Guided => view! { <Guided topic=topic /> }.into_any(),
            Tab::Drill => view! { <Drill topic=Some(topic) /> }.into_any(),
        }}
    }
}
