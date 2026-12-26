//! Root component.

use crate::storage::persisted;
use leptos::prelude::*;

const KEY_LANG: &str = "trachtenberg.lang";

#[component]
pub fn App() -> impl IntoView {
    let _lang = persisted(KEY_LANG);
    view! {
        <div class="app">
            <header class="app-header">
                <div class="header-bar"><h1>"Trachtenberg"</h1></div>
            </header>
        </div>
    }
}
