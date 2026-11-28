//! Handing files to the user: a text download via a temporary object URL.

use wasm_bindgen::{JsCast, JsValue};

/// Offer `content` as a download named `file_name`. `None` if the browser
/// refused any step (nothing is downloaded then).
pub(crate) fn download_text(file_name: &str, content: &str) -> Option<()> {
    let parts = js_sys::Array::of1(&JsValue::from_str(content));
    let blob = web_sys::Blob::new_with_str_sequence(&parts).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let clicked = click_download_link(&url, file_name);
    let _ = web_sys::Url::revoke_object_url(&url);
    clicked
}

/// Click a temporary `<a href=url download=file_name>`.
fn click_download_link(url: &str, file_name: &str) -> Option<()> {
    let doc = web_sys::window()?.document()?;
    let body = doc.body()?;
    let a: web_sys::HtmlAnchorElement = doc.create_element("a").ok()?.dyn_into().ok()?;
    a.set_href(url);
    a.set_download(file_name);
    body.append_child(&a).ok()?;
    a.click();
    body.remove_child(&a).ok()?;
    Some(())
}
