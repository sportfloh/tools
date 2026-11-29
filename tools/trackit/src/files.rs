//! Files in and out: reading the file picked in an `<input type="file">`,
//! and offering text as a download.

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// The file just picked in the `<input type="file">` that fired `ev`. The
/// input is cleared, so picking the same file again fires `change` again.
pub(crate) fn picked_file(ev: &web_sys::Event) -> Option<web_sys::File> {
    let input: web_sys::HtmlInputElement = ev.target()?.dyn_into().ok()?;
    let file = input.files()?.get(0);
    input.set_value("");
    file
}

/// The text content of `file` (UTF-8). `None` if it cannot be read.
pub(crate) async fn read_text(file: &web_sys::File) -> Option<String> {
    JsFuture::from(file.text()).await.ok()?.as_string()
}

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
