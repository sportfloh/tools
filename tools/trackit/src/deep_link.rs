//! `?add=<topic-name>` links (e.g. from Apple Shortcuts): log an event in the
//! named topic on startup, then drop the parameter so a reload does not log
//! again.

use crate::db;
use crate::model::{EventRow, TopicHeader, with_added_event};
use crate::time::time_boundaries;
use rexie::Rexie;
use wasm_bindgen::JsValue;

/// Extract the raw (URL-encoded) value of the `add` query parameter.
/// Returns `None` if the parameter is absent.
fn parse_add_param_raw(search: &str) -> Option<&str> {
    let s = search.strip_prefix('?').unwrap_or(search);
    s.split('&').find_map(|pair| pair.strip_prefix("add="))
}

/// The decoded, non-empty `?add=` topic name of the current URL.
pub(crate) fn read_add_param() -> Option<String> {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .as_deref()
        .and_then(parse_add_param_raw)
        .and_then(|raw| {
            js_sys::decode_uri_component(raw)
                .ok()
                .and_then(|v| v.as_string())
                .filter(|s| !s.is_empty())
        })
}

/// Log an event (no GPS) in the topic called `name`, if it exists, and
/// update its entry in `headers` to the new counts.
pub(crate) async fn apply_add(db: &Rexie, headers: &mut [TopicHeader], name: &str) {
    let Some(header) = headers.iter_mut().find(|h| h.name == name) else {
        return;
    };
    let row = EventRow::now(header.id.clone());
    let updated = with_added_event(header, row.timestamp_ms, time_boundaries());
    if db::add_event_and_update_header(db, &row, &updated).await {
        *header = updated;
    }
}

/// Replace the URL by its path, without the query string.
pub(crate) fn strip_query() {
    if let Some(w) = web_sys::window()
        && let Ok(hist) = w.history()
    {
        let path = w.location().pathname().unwrap_or_else(|_| "/".into());
        let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&path));
    }
}

#[cfg(test)]
mod tests {
    use super::parse_add_param_raw;

    #[test]
    fn parse_add_param_raw_present() {
        assert_eq!(parse_add_param_raw("?add=Running"), Some("Running"));
        assert_eq!(parse_add_param_raw("?foo=bar&add=Cycling"), Some("Cycling"));
        assert_eq!(
            parse_add_param_raw("?add=Morning%20Run"),
            Some("Morning%20Run")
        );
    }

    #[test]
    fn parse_add_param_raw_absent() {
        assert_eq!(parse_add_param_raw(""), None);
        assert_eq!(parse_add_param_raw("?foo=bar"), None);
        assert_eq!(parse_add_param_raw("?adding=foo"), None); // prefix must be exact key
    }
}
