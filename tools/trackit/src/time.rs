//! The clock and the local calendar: timestamps, ids, period boundaries and
//! chart bucket starts. These read `js_sys::Date` (the browser's time zone),
//! so they are covered by WASM tests; the field formatting in `LocalParts` is
//! pure and tested natively.

use crate::model::{Bounds, DAY_MS, EventRow};
use wasm_bindgen::JsValue;
use web_sys::window;

// ─── Local date/time fields ───────────────────────────────────────────────────

/// A local date and time split into fields (`month` is 1–12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LocalParts {
    pub year: u32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millis: u32,
}

impl LocalParts {
    /// `YYYY-MM-DDTHH:MM:SS`, the value format of
    /// `<input type="datetime-local" step="1">`.
    pub(crate) fn datetime_local(&self) -> String {
        format!(
            "{}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    /// `DD.MM.YYYY - HH:MM:SS`, as shown in the event list.
    pub(crate) fn display(&self) -> String {
        format!(
            "{:02}.{:02}.{} - {:02}:{:02}:{:02}",
            self.day, self.month, self.year, self.hour, self.minute, self.second
        )
    }

    /// `YYYY-MM-DD HH:MM:SS.mmm000`, one line of the plain-text export.
    pub(crate) fn export_line(&self) -> String {
        format!(
            "{}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}000",
            self.year, self.month, self.day, self.hour, self.minute, self.second, self.millis
        )
    }

    /// `YYYY-MM-DD`.
    pub(crate) fn date(&self) -> String {
        format!("{}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// The local fields of `d`.
pub(crate) fn local_parts(d: &js_sys::Date) -> LocalParts {
    LocalParts {
        year: d.get_full_year(),
        month: d.get_month() + 1,
        day: d.get_date(),
        hour: d.get_hours(),
        minute: d.get_minutes(),
        second: d.get_seconds(),
        millis: d.get_milliseconds(),
    }
}

/// The local fields of an ISO 8601 timestamp (as stored in `EventRow.timestamp`).
pub(crate) fn local_parts_of_iso(iso: &str) -> LocalParts {
    local_parts(&js_sys::Date::new(&JsValue::from_str(iso)))
}

// ─── Timestamps and ids ───────────────────────────────────────────────────────

/// `d` as an ISO 8601 UTC string, the format of `EventRow.timestamp`.
pub(crate) fn iso_string(d: &js_sys::Date) -> String {
    d.to_iso_string().as_string().unwrap_or_default()
}

pub(crate) fn now_local_datetime_str() -> String {
    local_datetime_str(js_sys::Date::now())
}

/// `YYYY-MM-DDTHH:MM:SS` in local time, the value format of
/// `<input type="datetime-local" step="1">`.
pub(crate) fn local_datetime_str(ms: f64) -> String {
    local_parts(&js_sys::Date::new(&JsValue::from_f64(ms))).datetime_local()
}

/// Toast text when a `datetime-local` value does not parse.
pub(crate) const INVALID_DATE: &str = "Invalid date";

/// Parse a `datetime-local` input value (local time). `None` if it is not a date.
pub(crate) fn parse_local_datetime(value: &str) -> Option<js_sys::Date> {
    let d = js_sys::Date::new(&JsValue::from_str(value));
    (!d.get_time().is_nan()).then_some(d)
}

/// `DD.MM.YYYY - HH:MM:SS` in local time.
pub(crate) fn format_timestamp(iso: &str) -> String {
    local_parts_of_iso(iso).display()
}

/// A new random id: `crypto.randomUUID()`. That API only exists in secure
/// contexts (https, localhost); elsewhere fall back to timestamp + random.
pub(crate) fn new_id() -> String {
    let crypto = window().and_then(|w| w.crypto().ok());
    let has_random_uuid = crypto.as_ref().is_some_and(|c| {
        js_sys::Reflect::get(c, &JsValue::from_str("randomUUID")).is_ok_and(|f| f.is_function())
    });
    match crypto {
        Some(c) if has_random_uuid => c.random_uuid(),
        _ => {
            let ts = js_sys::Date::now() as u64;
            let rand = (js_sys::Math::random() * 1_000_000.0) as u64;
            format!("{ts}-{rand}")
        }
    }
}

impl EventRow {
    /// A new event for `topic_id`, logged now.
    pub(crate) fn now(topic_id: String) -> EventRow {
        EventRow::at(topic_id, &js_sys::Date::new_0())
    }

    /// A new event for `topic_id` at `d`.
    pub(crate) fn at(topic_id: String, d: &js_sys::Date) -> EventRow {
        EventRow {
            id: new_id(),
            topic_id,
            timestamp: iso_string(d),
            timestamp_ms: d.get_time(),
            ..Default::default()
        }
    }
}

// ─── Period boundaries ────────────────────────────────────────────────────────

/// Today (local midnight + 24 h), the rolling 7 days up to now and the
/// calendar month, at the current instant.
pub(crate) fn time_boundaries() -> Bounds {
    let now = js_sys::Date::new_0();
    let now_ms = now.get_time();
    let (cy, cm, cd) = (now.get_full_year(), now.get_month() + 1, now.get_date());
    let today_start = js_sys::Date::new(&JsValue::from_str(&format!(
        "{}-{:02}-{:02}T00:00:00",
        cy, cm, cd
    )))
    .get_time();
    let month_start =
        js_sys::Date::new(&JsValue::from_str(&format!("{}-{:02}-01T00:00:00", cy, cm))).get_time();
    Bounds {
        now: now_ms,
        today_start,
        today_end: today_start + DAY_MS,
        month_start,
        week_start: now_ms - 7.0 * DAY_MS,
    }
}

// ─── Chart buckets ────────────────────────────────────────────────────────────

/// Local midnights (epoch ms) of the last `n` days, oldest first, ending
/// with today. Built from calendar dates, so DST days are 23 / 25 h long.
pub(crate) fn day_starts(n: usize) -> Vec<f64> {
    local_midnights(n, 1, 0)
}

/// Local Monday midnights of the last `n` weeks, oldest first, ending with
/// the current week.
pub(crate) fn week_starts(n: usize) -> Vec<f64> {
    // getDay(): 0 = Sunday … 6 = Saturday → days since Monday.
    let since_monday = (js_sys::Date::new_0().get_day() as i32 + 6) % 7;
    local_midnights(n, 7, since_monday)
}

/// `n` local midnights spaced `step_days` apart, oldest first; the newest is
/// `back_days` before today. JS normalises day-of-month overflow (e.g. day 0 or
/// -5) into the right month, and local midnights follow DST.
fn local_midnights(n: usize, step_days: i32, back_days: i32) -> Vec<f64> {
    let now = js_sys::Date::new_0();
    let (y, m, d) = (
        now.get_full_year(),
        now.get_month() as i32,
        now.get_date() as i32,
    );
    (0..n as i32)
        .rev()
        .map(|i| {
            js_sys::Date::new_with_year_month_day(y, m, d - back_days - i * step_days).get_time()
        })
        .collect()
}

/// Short local date label for chart bars, e.g. "Mon 6 Oct".
pub(crate) fn short_day_label(ms: f64) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let d = js_sys::Date::new(&JsValue::from_f64(ms));
    format!(
        "{} {} {}",
        DAYS[d.get_day() as usize],
        d.get_date(),
        MONTHS[d.get_month() as usize]
    )
}

#[cfg(test)]
mod tests {
    use super::LocalParts;

    const PARTS: LocalParts = LocalParts {
        year: 2023,
        month: 1,
        day: 5,
        hour: 7,
        minute: 3,
        second: 9,
        millis: 42,
    };

    #[test]
    fn local_parts_formats_pad_every_field() {
        assert_eq!(PARTS.datetime_local(), "2023-01-05T07:03:09");
        assert_eq!(PARTS.display(), "05.01.2023 - 07:03:09");
        assert_eq!(PARTS.export_line(), "2023-01-05 07:03:09.042000");
        assert_eq!(PARTS.date(), "2023-01-05");
    }
}

// ─── WASM integration tests (js_sys::Date) ────────────────────────────────────
//
// Run with: wasm-pack test --headless --chrome
#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::{
        EventRow, day_starts, format_timestamp, iso_string, local_datetime_str, new_id,
        now_local_datetime_str, parse_local_datetime, short_day_label, time_boundaries,
        week_starts,
    };
    use crate::model::DAY_MS;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    // format_timestamp: output shape is DD.MM.YYYY - HH:MM:SS (21 chars)
    #[wasm_bindgen_test]
    fn format_timestamp_has_expected_shape() {
        let s = format_timestamp("2023-11-15T12:30:45.000Z");
        assert_eq!(s.len(), 21, "unexpected length: {s}");
        assert_eq!(&s[2..3], ".");
        assert_eq!(&s[5..6], ".");
        assert_eq!(&s[10..13], " - ");
    }

    #[wasm_bindgen_test]
    fn format_timestamp_shape_is_stable_for_any_valid_iso() {
        let s = format_timestamp("2000-01-01T00:00:00.000Z");
        assert_eq!(s.len(), 21);
        assert_eq!(&s[2..3], ".");
        assert_eq!(&s[10..13], " - ");
    }

    // iso_string: the ISO 8601 UTC form stored in EventRow.timestamp
    #[wasm_bindgen_test]
    fn iso_string_is_utc_iso_8601() {
        let ts = iso_string(&js_sys::Date::new_0());
        assert!(!ts.is_empty());
        assert!(ts.contains('T'), "expected ISO format, got: {ts}");
        assert!(ts.ends_with('Z'), "expected UTC 'Z' suffix, got: {ts}");
    }

    // EventRow::now: fresh id, the given topic, timestamp and ms agree
    #[wasm_bindgen_test]
    fn event_row_now_stamps_the_current_instant() {
        let before = js_sys::Date::now();
        let row = EventRow::now("t1".into());
        assert_eq!(row.topic_id, "t1");
        assert_eq!(row.id.len(), 36);
        assert!(row.timestamp_ms >= before && row.timestamp_ms <= js_sys::Date::now());
        let parsed = js_sys::Date::new(&row.timestamp.as_str().into()).get_time();
        assert_eq!(parsed, row.timestamp_ms);
    }

    // parse_local_datetime: a datetime-local value parses, garbage does not
    #[wasm_bindgen_test]
    fn parse_local_datetime_accepts_input_values_only() {
        let d = parse_local_datetime("2023-11-15T09:30").expect("valid value");
        assert_eq!((d.get_hours(), d.get_minutes()), (9, 30));
        assert!(parse_local_datetime("").is_none());
        assert!(parse_local_datetime("not a date").is_none());
    }

    // now_local_datetime_str: shape is YYYY-MM-DDTHH:MM:SS (19 chars)
    #[wasm_bindgen_test]
    fn now_local_datetime_str_has_expected_shape() {
        let s = now_local_datetime_str();
        assert_eq!(s.len(), 19, "unexpected length: {s}");
        assert_eq!(&s[4..5], "-");
        assert_eq!(&s[7..8], "-");
        assert_eq!(&s[10..11], "T");
        assert_eq!(&s[13..14], ":");
        assert_eq!(&s[16..17], ":");
    }

    // new_id: a version-4 UUID (xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx)
    #[wasm_bindgen_test]
    fn new_id_is_uuid_v4() {
        let id = new_id();
        assert_eq!(id.len(), 36, "unexpected length: {id}");
        let groups: Vec<&str> = id.split('-').collect();
        assert_eq!(
            groups.iter().map(|g| g.len()).collect::<Vec<_>>(),
            [8, 4, 4, 4, 12]
        );
        assert!(groups[2].starts_with('4'), "not version 4: {id}");
        assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
    }

    #[wasm_bindgen_test]
    fn new_id_is_unique_across_calls() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
    }

    // time_boundaries: structural invariants
    #[wasm_bindgen_test]
    fn time_boundaries_ordering_invariants() {
        let b = time_boundaries();
        assert!(b.now > 0.0);
        assert!(b.today_start <= b.now, "today_start should be <= now");
        assert!(b.now < b.today_end, "now should be < today_end");
        assert!(b.month_start <= b.now, "month_start should be <= now");
        assert!(b.week_start <= b.now, "week_start should be <= now");
    }

    #[wasm_bindgen_test]
    fn time_boundaries_today_span_is_exactly_one_day() {
        let b = time_boundaries();
        assert_eq!(b.today_end - b.today_start, DAY_MS);
    }

    #[wasm_bindgen_test]
    fn time_boundaries_week_start_is_seven_days_before_now() {
        let b = time_boundaries();
        assert_eq!(b.now - b.week_start, 7.0 * DAY_MS);
    }

    fn assert_steps(starts: &[f64], n: usize, min_gap_h: f64, max_gap_h: f64) {
        assert_eq!(starts.len(), n);
        assert!(*starts.last().unwrap() <= js_sys::Date::now());
        for w in starts.windows(2) {
            let gap_h = (w[1] - w[0]) / 3_600_000.0;
            assert!((min_gap_h..=max_gap_h).contains(&gap_h), "gap {gap_h} h");
        }
        for &s in starts {
            let d = js_sys::Date::new(&s.into());
            assert_eq!((d.get_hours(), d.get_minutes(), d.get_seconds()), (0, 0, 0));
        }
    }

    #[wasm_bindgen_test]
    fn day_starts_are_consecutive_local_midnights() {
        let starts = day_starts(30);
        assert_steps(&starts, 30, 23.0, 25.0);
        // The last one is today's midnight.
        assert_eq!(starts[29], time_boundaries().today_start);
    }

    #[wasm_bindgen_test]
    fn week_starts_are_consecutive_mondays() {
        let starts = week_starts(12);
        assert_steps(&starts, 12, 7.0 * 24.0 - 1.0, 7.0 * 24.0 + 1.0);
        for &s in &starts {
            assert_eq!(js_sys::Date::new(&s.into()).get_day(), 1, "not a Monday");
        }
        // The current week contains now.
        let now = js_sys::Date::now();
        assert!(starts[11] <= now && now < starts[11] + 7.0 * DAY_MS + 3_600_000.0);
    }

    #[wasm_bindgen_test]
    fn short_day_label_formats_local_date() {
        // Month is 0-based: 9 = October. 5 Oct 2026 is a Monday.
        let ms = js_sys::Date::new_with_year_month_day(2026, 9, 5).get_time();
        assert_eq!(short_day_label(ms), "Mon 5 Oct");
    }

    #[wasm_bindgen_test]
    fn local_datetime_str_round_trips_to_the_second() {
        let ms = 1_700_046_000_123.0; // .123 s is dropped by the input format
        let back = js_sys::Date::new(&local_datetime_str(ms).into()).get_time();
        assert_eq!(back, 1_700_046_000_000.0);
    }
}
