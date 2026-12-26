//! Root component: header and the current screen.

use crate::drill::Drill;
use crate::home::Home;
use crate::i18n::Lang;
use crate::state::{AppState, Screen, topic_name};
use crate::topic_screen::TopicScreen;
use leptos::prelude::*;

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::provide();
    Effect::new(move |_| {
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("lang", state.lang().code());
        }
    });
    // A new screen starts at its top.
    Effect::new(move |_| {
        state.screen.track();
        window().scroll_to_with_x_and_y(0.0, 0.0);
    });
    let title = move || match state.screen.get() {
        Screen::Home => "Trachtenberg".to_string(),
        Screen::Topic(topic) => topic_name(topic, state.t()),
        Screen::Mixed => state.t().mixed.to_string(),
    };

    view! {
        <div class="app">
            <header class="app-header">
                <div class="header-bar">
                    <div class="header-side">
                        <Show when=move || state.screen.get() != Screen::Home>
                            <button class="btn-back" type="button" on:click=move |_| state.screen.set(Screen::Home)>
                                "‹ " {move || state.t().back}
                            </button>
                        </Show>
                    </div>
                    <h1>{title}</h1>
                    <div class="header-side header-end">
                        <LangSwitch />
                    </div>
                </div>
            </header>
            <main class="app-main">
                {move || match state.screen.get() {
                    Screen::Home => view! { <Home /> }.into_any(),
                    Screen::Topic(topic) => view! { <TopicScreen topic=topic /> }.into_any(),
                    Screen::Mixed => view! { <Drill topic=None /> }.into_any(),
                }}
            </main>
        </div>
    }
}

#[component]
fn LangSwitch() -> impl IntoView {
    let state = AppState::get();
    view! {
        <div class="lang-switch" role="group" aria-label=move || state.t().language>
            {Lang::ALL.map(|lang| view! {
                <button
                    type="button"
                    lang=lang.code()
                    aria-pressed=move || (state.lang() == lang).to_string()
                    on:click=move |_| state.set_lang(lang)
                >
                    {lang.code().to_uppercase()}
                </button>
            })}
        </div>
    }
}
