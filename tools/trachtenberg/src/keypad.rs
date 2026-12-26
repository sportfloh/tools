//! On-screen keypad; the physical keyboard works too while it is shown.

use crate::state::AppState;
use leptos::ev;
use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[derive(Clone, Copy, PartialEq)]
pub enum Key {
    Digit(u8),
    Delete,
    Enter,
}

impl Key {
    /// From `KeyboardEvent.key`.
    fn from_name(name: &str) -> Option<Key> {
        match name {
            "Backspace" => Some(Key::Delete),
            "Enter" => Some(Key::Enter),
            _ => match name.as_bytes() {
                [d @ b'0'..=b'9'] => Some(Key::Digit(d - b'0')),
                _ => None,
            },
        }
    }
}

#[component]
pub fn Keypad(
    on_key: Callback<Key>,
    #[prop(into)] can_delete: Signal<bool>,
    #[prop(into)] can_enter: Signal<bool>,
) -> impl IntoView {
    let state = AppState::get();
    let press = move |key| {
        let enabled = match key {
            Key::Digit(_) => true,
            Key::Delete => can_delete.get_untracked(),
            Key::Enter => can_enter.get_untracked(),
        };
        if enabled {
            on_key.run(key);
        }
    };

    let listener = window_event_listener(ev::keydown, move |event| {
        if event.ctrl_key() || event.meta_key() || event.alt_key() {
            return;
        }
        let Some(key) = Key::from_name(&event.key()) else {
            return;
        };
        // Enter on a focused control outside the keypad presses that control.
        let on_other_control = event
            .target()
            .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|el| {
                matches!(el.closest("button, input, summary"), Ok(Some(_)))
                    && !matches!(el.closest(".keypad"), Ok(Some(_)))
            });
        if key == Key::Enter && on_other_control {
            return;
        }
        event.prevent_default();
        // Holding Enter must not skip through problems.
        if !(event.repeat() && key == Key::Enter) {
            press(key);
        }
    });
    on_cleanup(move || listener.remove());

    // Take the focus from the button that opened this, so Enter means OK.
    let pad = NodeRef::<Div>::new();
    Effect::new(move |_| {
        if let Some(pad) = pad.get() {
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = pad.focus_with_options(&options);
        }
    });

    let digit = move |d: u8| {
        view! {
            <button type="button" on:click=move |_| press(Key::Digit(d))>{d}</button>
        }
    };
    view! {
        <div class="keypad" node_ref=pad tabindex="-1" role="group" aria-label=move || state.t().keypad>
            {(1..=9).map(digit).collect_view()}
            <button
                type="button"
                class="key-action"
                aria-label=move || state.t().delete
                disabled=move || !can_delete.get()
                on:click=move |_| press(Key::Delete)
            >
                "⌫"
            </button>
            {digit(0)}
            <button
                type="button"
                class="key-enter"
                disabled=move || !can_enter.get()
                on:click=move |_| press(Key::Enter)
            >
                "OK"
            </button>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::Key;

    #[test]
    fn keyboard_names_map_to_keys() {
        assert!(Key::from_name("7") == Some(Key::Digit(7)));
        assert!(Key::from_name("Backspace") == Some(Key::Delete));
        assert!(Key::from_name("Enter") == Some(Key::Enter));
        for other in ["a", "F1", "10", "", "٣"] {
            assert!(Key::from_name(other).is_none(), "{other}");
        }
    }
}
