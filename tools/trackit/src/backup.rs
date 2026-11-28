//! Import and export formats: the per-topic plain-text file (one local
//! timestamp per line) and the JSON backup of everything. Parsing and
//! formatting are pure; only the line → instant step and the downloads touch
//! the browser.

use crate::files::download_text;
use crate::model::{EventRow, TopicHeader};
use crate::time::{LocalParts, local_parts, local_parts_of_iso};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;

// ─── Plain-text format (one topic) ────────────────────────────────────────────

/// Turn an export line `YYYY-MM-DD HH:MM:SS[.fff…]` into the local ISO form
/// `YYYY-MM-DDTHH:MM:SS.fff` that `Date` parses (fraction padded or cut to
/// milliseconds). `None` for blank or malformed lines.
pub(crate) fn normalize_import_line(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (date_part, time_part) = line.split_once(' ')?;
    let (hms, frac) = time_part.split_once('.').unwrap_or((time_part, "000"));
    // Digits only: `Date` rejects anything else anyway, and the byte slice
    // below is then always on a character boundary.
    if !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let ms_str = format!("{:0<3}", frac);
    let ms_part = &ms_str[..ms_str.len().min(3)];
    Some(format!("{date_part}T{hms}.{ms_part}"))
}

/// One event from an export line, or `None` if the line is not a timestamp.
/// `id` and `topic_id` are left empty for the importer to fill in.
pub(crate) fn parse_import_line(line: &str) -> Option<EventRow> {
    let d = js_sys::Date::new(&JsValue::from_str(&normalize_import_line(line)?));
    if d.get_time().is_nan() {
        return None;
    }
    Some(EventRow {
        timestamp: d.to_iso_string().as_string()?,
        timestamp_ms: d.get_time(),
        ..Default::default()
    })
}

/// The plain-text export of `events`, oldest first; `local` gives the local
/// date/time fields of a stored timestamp.
pub(crate) fn format_topic_export(
    events: &[EventRow],
    local: impl Fn(&str) -> LocalParts,
) -> String {
    let mut sorted: Vec<&EventRow> = events.iter().collect();
    sorted.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
    sorted
        .iter()
        .map(|ev| local(&ev.timestamp).export_line() + "\n")
        .collect()
}

/// Download `events` as `<name>.txt`.
pub(crate) fn export_topic(name: &str, events: &[EventRow]) {
    let content = format_topic_export(events, local_parts_of_iso);
    download_text(&format!("{name}.txt"), &content);
}

/// Split `incoming` into events not stored yet (matched by `timestamp`, also
/// de-duplicating within `incoming`) and the number of skipped duplicates.
pub(crate) fn merge_new_events(
    existing: &[EventRow],
    incoming: Vec<EventRow>,
) -> (Vec<EventRow>, usize) {
    let mut seen: std::collections::HashSet<String> =
        existing.iter().map(|e| e.timestamp.clone()).collect();
    let total = incoming.len();
    let fresh: Vec<EventRow> = incoming
        .into_iter()
        .filter(|e| seen.insert(e.timestamp.clone()))
        .collect();
    let duplicates = total - fresh.len();
    (fresh, duplicates)
}

// ─── JSON backup (all topics) ─────────────────────────────────────────────────

/// The only backup format version this build understands.
const BULK_EXPORT_VERSION: u32 = 1;

/// One topic together with all of its events, used in the JSON backup format.
/// `id` is written for reference; imports match topics by name.
#[derive(Serialize, Deserialize)]
pub(crate) struct TopicExport {
    pub id: String,
    pub name: String,
    pub events: Vec<EventRow>,
}

/// Top-level JSON backup document.
#[derive(Serialize, Deserialize)]
pub(crate) struct BulkExport {
    pub version: u32,
    pub topics: Vec<TopicExport>,
}

/// The JSON backup of `topics` (in display order, each with its events).
pub(crate) fn bulk_export_json(topics: &[(TopicHeader, Vec<EventRow>)]) -> Option<String> {
    let export = BulkExport {
        version: BULK_EXPORT_VERSION,
        topics: topics
            .iter()
            .map(|(h, evs)| TopicExport {
                id: h.id.clone(),
                name: h.name.clone(),
                events: evs.clone(),
            })
            .collect(),
    };
    serde_json::to_string(&export).ok()
}

/// Download the JSON backup of `topics` as `trackit-YYYY-MM-DD.json`.
pub(crate) fn export_all(topics: &[(TopicHeader, Vec<EventRow>)]) {
    let Some(json) = bulk_export_json(topics) else {
        return;
    };
    let date = local_parts(&js_sys::Date::new_0()).date();
    download_text(&format!("trackit-{date}.json"), &json);
}

/// Deserialize a bulk-export JSON string; returns `None` on any parse error
/// or an unknown format version.
pub(crate) fn parse_bulk_import(json: &str) -> Option<BulkExport> {
    serde_json::from_str::<BulkExport>(json)
        .ok()
        .filter(|b| b.version == BULK_EXPORT_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev_at(ts: &str) -> EventRow {
        EventRow {
            id: ts.into(),
            timestamp: ts.into(),
            ..Default::default()
        }
    }

    #[test]
    fn normalize_import_line_pads_and_cuts_milliseconds() {
        assert_eq!(
            normalize_import_line("2023-11-15 12:00:00.123000").as_deref(),
            Some("2023-11-15T12:00:00.123")
        );
        assert_eq!(
            normalize_import_line("  2023-11-15 12:00:00.5 ").as_deref(),
            Some("2023-11-15T12:00:00.500")
        );
        assert_eq!(
            normalize_import_line("2023-11-15 12:00:00").as_deref(),
            Some("2023-11-15T12:00:00.000")
        );
    }

    #[test]
    fn normalize_import_line_rejects_blank_and_dateless_lines() {
        assert_eq!(normalize_import_line(""), None);
        assert_eq!(normalize_import_line("   "), None);
        assert_eq!(normalize_import_line("not-a-date"), None);
    }

    #[test]
    fn normalize_import_line_rejects_non_digit_fraction_without_panicking() {
        // "€" is 3 bytes: cutting the padded fraction "1€0" at byte 3 used to
        // land inside it and panic, crashing the app on a malformed file.
        assert_eq!(normalize_import_line("2023-11-15 12:00:00.1€"), None);
        assert_eq!(normalize_import_line("2023-11-15 12:00:00.ä"), None);
        assert_eq!(normalize_import_line("2023-11-15 12:00:00.12x"), None);
    }

    #[test]
    fn format_topic_export_sorts_oldest_first() {
        // A fake local clock: the stored timestamp's seconds become the hour.
        let local = |ts: &str| LocalParts {
            year: 2023,
            month: 11,
            day: 15,
            hour: ts[17..19].parse().unwrap(),
            minute: 0,
            second: 0,
            millis: 7,
        };
        let events = [
            ev_at("2023-11-15T00:00:09.000Z"),
            ev_at("2023-11-15T00:00:08.000Z"),
        ];
        assert_eq!(
            format_topic_export(&events, local),
            "2023-11-15 08:00:00.007000\n2023-11-15 09:00:00.007000\n"
        );
        assert_eq!(format_topic_export(&[], local), "");
    }

    #[test]
    fn bulk_export_serde_round_trip() {
        let ev = EventRow {
            id: "e1".into(),
            topic_id: "t1".into(),
            timestamp: "2023-11-15T12:00:00.000Z".into(),
            timestamp_ms: 1_700_046_000_000.0,
            ..Default::default()
        };
        let export = BulkExport {
            version: 1,
            topics: vec![TopicExport {
                id: "t1".into(),
                name: "Running".into(),
                events: vec![ev],
            }],
        };
        let json = serde_json::to_string(&export).unwrap();
        let back: BulkExport = serde_json::from_str(&json).unwrap();
        assert_eq!(back.version, 1);
        assert_eq!(back.topics.len(), 1);
        assert_eq!(back.topics[0].name, "Running");
        assert_eq!(back.topics[0].events.len(), 1);
        assert_eq!(back.topics[0].events[0].id, "e1");
    }

    #[test]
    fn bulk_export_json_parses_back() {
        let header = TopicHeader::new("t1".into(), "Running".into());
        let json = bulk_export_json(&[(header, vec![ev_at("a")])]).unwrap();
        let back = parse_bulk_import(&json).expect("own export must import");
        assert_eq!(
            (back.topics[0].id.as_str(), back.topics[0].events.len()),
            ("t1", 1)
        );
    }

    #[test]
    fn parse_bulk_import_valid() {
        let json = r#"{"version":1,"topics":[{"id":"t1","name":"Running","events":[]}]}"#;
        let result = parse_bulk_import(json);
        assert!(result.is_some());
        let bulk = result.unwrap();
        assert_eq!(bulk.topics[0].name, "Running");
    }

    #[test]
    fn parse_bulk_import_rejects_unknown_version() {
        let json = r#"{"version":2,"topics":[{"id":"t1","name":"Running","events":[]}]}"#;
        assert!(parse_bulk_import(json).is_none());
    }

    #[test]
    fn parse_bulk_import_invalid_returns_none() {
        assert!(parse_bulk_import("not json").is_none());
        assert!(parse_bulk_import("{}").is_none()); // missing required fields
    }

    #[test]
    fn merge_new_events_skips_duplicates() {
        let existing = vec![ev_at("2023-11-15T12:00:00.000Z")];
        let incoming = vec![
            ev_at("2023-11-15T12:00:00.000Z"), // already stored
            ev_at("2023-11-16T08:00:00.000Z"),
            ev_at("2023-11-16T08:00:00.000Z"), // repeated within the file
        ];
        let (fresh, dups) = merge_new_events(&existing, incoming);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].timestamp, "2023-11-16T08:00:00.000Z");
        assert_eq!(dups, 2);
    }

    #[test]
    fn merge_new_events_all_new() {
        let incoming = vec![ev_at("a"), ev_at("b")];
        let (fresh, dups) = merge_new_events(&[], incoming);
        assert_eq!((fresh.len(), dups), (2, 0));
    }
}

// ─── WASM integration tests (Date parsing, downloads) ─────────────────────────
//
// Run with: wasm-pack test --headless --chrome
#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::{export_topic, parse_import_line};
    use crate::model::EventRow;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    // parse_import_line: valid line parses successfully
    #[wasm_bindgen_test]
    fn parse_valid_import_line() {
        let row = parse_import_line("2023-11-15 12:00:00.123000")
            .expect("should parse a valid timestamp line");
        assert!(row.timestamp_ms > 0.0);
        assert!(!row.timestamp.is_empty());
        assert_eq!(row.topic_id, ""); // caller fills this in
    }

    // parse_import_line: empty / blank lines return None
    #[wasm_bindgen_test]
    fn parse_empty_import_line_returns_none() {
        assert!(parse_import_line("").is_none());
        assert!(parse_import_line("   ").is_none());
    }

    // parse_import_line: malformed line returns None
    #[wasm_bindgen_test]
    fn parse_malformed_import_line_returns_none() {
        assert!(parse_import_line("not-a-date").is_none());
        assert!(parse_import_line("9999-99-99 99:99:99.000").is_none());
    }

    // export_topic: smoke test — must not panic with empty or non-empty input
    #[wasm_bindgen_test]
    fn export_topic_does_not_panic() {
        export_topic("smoke-test", &[]);
        let ev = EventRow {
            id: "e1".into(),
            topic_id: "t1".into(),
            timestamp: "2023-11-15T12:00:00.000Z".into(),
            timestamp_ms: 1_700_046_000_000.0,
            ..Default::default()
        };
        export_topic("smoke-test-2", &[ev]);
    }
}
