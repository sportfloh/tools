//! Browser features the output cards use: the clipboard and the Web Share
//! API. Both may be missing (outside secure contexts, or not implemented).

use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

/// Whether `navigator.<name>` exists and satisfies `check`.
fn navigator_has(name: &str, check: impl Fn(&JsValue) -> bool) -> bool {
    web_sys::window().is_some_and(|w| {
        js_sys::Reflect::get(&w.navigator(), &JsValue::from_str(name)).is_ok_and(|v| check(&v))
    })
}

/// Write `text` to the clipboard; `false` if the browser refused or has no
/// Clipboard API (it is `undefined` outside secure contexts).
pub async fn write_clipboard(text: &str) -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    navigator_has("clipboard", |v| !v.is_undefined())
        && JsFuture::from(window.navigator().clipboard().write_text(text))
            .await
            .is_ok()
}

/// Whether the browser offers the Web Share API (`navigator.share`).
pub fn share_supported() -> bool {
    navigator_has("share", JsValue::is_function)
}

/// Open the share sheet with `text`. Cancelling it is not an error.
pub async fn share_text(text: &str) {
    if let Some(window) = web_sys::window() {
        let data = web_sys::ShareData::new();
        data.set_text(text);
        // Rejects when the user cancels the share sheet; nothing to do.
        let _ = JsFuture::from(window.navigator().share_with_data(&data)).await;
    }
}
