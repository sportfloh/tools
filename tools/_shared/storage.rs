//! Tiny `localStorage` wrapper, compiled into each tool that needs it with
//! `#[path = "../../_shared/storage.rs"] mod storage;`. Every access is fallible in the browser
//! (private mode, blocked site data), so failures just mean "nothing stored".

use leptos::prelude::*;

/// The stored value for `key`, if storage is available and holds one.
pub fn load(key: &str) -> Option<String> {
    local_storage()?.get_item(key).ok().flatten()
}

/// Store `value` under `key`; silently does nothing if storage is unavailable.
pub fn save(key: &str, value: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(key, value);
    }
}

/// A signal starting from the stored value of `key` (empty if none) that
/// saves every change back under `key`.
pub fn persisted(key: &'static str) -> RwSignal<String> {
    let value = RwSignal::new(load(key).unwrap_or_default());
    Effect::new(move |_| save(key, &value.get()));
    value
}

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::{load, save};
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    #[wasm_bindgen_test]
    fn storage_round_trip() {
        save("storage.test", "Rust im Alltag\nzweite Zeile");
        assert_eq!(
            load("storage.test").as_deref(),
            Some("Rust im Alltag\nzweite Zeile")
        );
    }

    #[wasm_bindgen_test]
    fn storage_missing_key_is_none() {
        assert_eq!(load("storage.does-not-exist"), None);
    }
}
