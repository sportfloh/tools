//! Topic list with progress, mixed practice and the method's basics.

use crate::rules::Topic;
use crate::state::{AppState, Screen, topic_name};
use leptos::prelude::*;

#[component]
pub fn Home() -> impl IntoView {
    let state = AppState::get();
    view! {
        <details class="card basics" open=move || state.progress.with_untracked(|p| Topic::all().all(|topic| p.get(topic).is_none()))>
            <summary>{move || state.t().basics_title}</summary>
            <ul>
                {move || state.t().basics.iter().map(|line| view! { <li>{*line}</li> }).collect_view()}
            </ul>
        </details>

        <ul class="card topic-list">
            {Topic::all().map(|topic| view! { <TopicRow topic=topic /> }).collect_view()}
        </ul>

        <div class="mixed">
            <button
                class="btn-primary"
                type="button"
                disabled=move || !state.can_mix()
                on:click=move |_| state.screen.set(Screen::Mixed)
            >
                {move || state.t().mixed}
            </button>
            <p class="hint">
                {move || if state.can_mix() { state.t().mixed_hint } else { state.t().mixed_locked }}
            </p>
        </div>
    }
}

#[component]
fn TopicRow(topic: Topic) -> impl IntoView {
    let state = AppState::get();
    let stats = move || {
        let t = state.t();
        state.progress.with(|p| match p.get(topic) {
            None => t.not_practised.to_string(),
            Some(s) => {
                let accuracy = s.accuracy().map(|percent| format!("{percent} %"));
                let time = s.average_ms().map(|ms| state.lang().seconds(ms));
                let streak = format!("{} {}", t.best_streak, s.best_streak);
                [accuracy, time, Some(streak)]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
            }
        })
    };
    let mastered = move || {
        state
            .progress
            .with(|p| p.get(topic).is_some_and(|s| s.mastered()))
    };
    view! {
        <li>
            <button class="topic-row" type="button" on:click=move |_| state.screen.set(Screen::Topic(topic))>
                <span class="topic-text">
                    <span class="topic-name">
                        {move || topic_name(topic, state.t())}
                        <Show when=mastered>
                            <span class="badge">"✓ " {move || state.t().mastered}</span>
                        </Show>
                    </span>
                    <span class="topic-short">{move || (state.t().lesson)(topic).short}</span>
                    <span class="topic-stats">{stats}</span>
                </span>
                <span class="chevron" aria-hidden="true">"›"</span>
            </button>
        </li>
    }
}
