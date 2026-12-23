//! The stored records (`TopicHeader`, `EventRow`) and the per-period counts
//! derived from them. Pure Rust: no browser APIs, so everything here is
//! covered by native tests.

use serde::{Deserialize, Serialize};

/// One day in milliseconds. "Today" is `[today_start, today_start + DAY_MS)`.
pub(crate) const DAY_MS: f64 = 86_400_000.0;

/// Lightweight header kept in reactive signals — no events Vec.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct TopicHeader {
    pub id: String,
    pub name: String,
    pub count_total: u32,
    pub count_today: u32,
    pub count_week: u32,
    pub count_month: u32,
}

impl TopicHeader {
    /// A fresh topic with all counts at zero.
    pub(crate) fn new(id: String, name: String) -> Self {
        TopicHeader {
            id,
            name,
            count_total: 0,
            count_today: 0,
            count_week: 0,
            count_month: 0,
        }
    }

    pub(crate) fn counts(&self) -> Counts {
        Counts {
            today: self.count_today,
            week: self.count_week,
            month: self.count_month,
            total: self.count_total,
        }
    }

    pub(crate) fn set_counts(&mut self, c: Counts) {
        self.count_today = c.today;
        self.count_week = c.week;
        self.count_month = c.month;
        self.count_total = c.total;
    }
}

/// Row stored in IDB "events" store. Constructors that read the clock
/// (`EventRow::now` / `EventRow::at`) live in `time.rs`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct EventRow {
    pub id: String,
    pub topic_id: String,
    pub timestamp: String,
    pub timestamp_ms: f64,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    #[serde(default)]
    pub altitude: Option<f64>,
    #[serde(default)]
    pub heading: Option<f64>,
    #[serde(default)]
    pub speed: Option<f64>,
    #[serde(default)]
    pub accuracy: Option<f64>,
    #[serde(default)]
    pub altitude_accuracy: Option<f64>,
    /// Free-text note, editable in the event detail screen.
    #[serde(default)]
    pub note: Option<String>,
}

/// Period boundaries (epoch ms) used to bucket events into today / week / month.
/// `week_start` is a rolling 7-day window; `month_start` is the calendar month.
/// Built from the clock by `time::time_boundaries`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    pub now: f64,
    pub today_start: f64,
    pub today_end: f64,
    pub month_start: f64,
    pub week_start: f64,
}

/// Per-period event counts, as stored denormalized in `TopicHeader`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Counts {
    pub today: u32,
    pub week: u32,
    pub month: u32,
    pub total: u32,
}

impl Counts {
    /// Contribution of a single event at `ms` under `b`. The IndexedDB index
    /// counts in `db::count_topic_events` use the same (half-)open bounds.
    fn of_event(ms: f64, b: Bounds) -> Self {
        Counts {
            today: (ms >= b.today_start && ms < b.today_end) as u32,
            week: (ms >= b.week_start && ms <= b.now) as u32,
            month: (ms >= b.month_start) as u32,
            total: 1,
        }
    }
}

impl std::ops::Add for Counts {
    type Output = Counts;
    fn add(self, o: Counts) -> Counts {
        Counts {
            today: self.today + o.today,
            week: self.week + o.week,
            month: self.month + o.month,
            total: self.total + o.total,
        }
    }
}

pub(crate) fn event_row_counts(events: &[EventRow], b: Bounds) -> Counts {
    events.iter().fold(Counts::default(), |acc, ev| {
        acc + Counts::of_event(ev.timestamp_ms, b)
    })
}

/// `h` with its counts bumped for one newly logged event at `ms`.
pub(crate) fn with_added_event(h: &TopicHeader, ms: f64, b: Bounds) -> TopicHeader {
    let mut updated = h.clone();
    updated.set_counts(h.counts() + Counts::of_event(ms, b));
    updated
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2023-11-15 12:00:00 UTC  →  1_700_046_000_000 ms since epoch
    const NOW: f64 = 1_700_046_000_000.0;
    // 2023-11-15 00:00:00 UTC
    const TODAY_START: f64 = 1_700_006_400_000.0;
    const TODAY_END: f64 = TODAY_START + DAY_MS;
    // rolling 7 days
    const WEEK_START: f64 = NOW - 7.0 * DAY_MS;
    // 2023-11-01 00:00:00 UTC
    const MONTH_START: f64 = 1_698_796_800_000.0;

    fn bounds() -> Bounds {
        Bounds {
            now: NOW,
            today_start: TODAY_START,
            today_end: TODAY_END,
            month_start: MONTH_START,
            week_start: WEEK_START,
        }
    }

    fn counts(today: u32, week: u32, month: u32, total: u32) -> Counts {
        Counts {
            today,
            week,
            month,
            total,
        }
    }

    fn ev(ts_ms: f64) -> EventRow {
        EventRow {
            id: "x".into(),
            topic_id: "t".into(),
            timestamp: "".into(),
            timestamp_ms: ts_ms,
            ..Default::default()
        }
    }

    #[test]
    fn empty_events_all_zero() {
        assert_eq!(event_row_counts(&[], bounds()), Counts::default());
    }

    #[test]
    fn event_in_today_counts_all_periods() {
        // An event timestamped at noon today is inside today, week, and month.
        let events = vec![ev(NOW)];
        assert_eq!(event_row_counts(&events, bounds()), counts(1, 1, 1, 1));
    }

    #[test]
    fn event_yesterday_not_today_but_in_week_and_month() {
        let yesterday = NOW - DAY_MS; // 24 h ago, inside 7-day window
        let events = vec![ev(yesterday)];
        assert_eq!(event_row_counts(&events, bounds()), counts(0, 1, 1, 1));
    }

    #[test]
    fn event_eight_days_ago_only_in_month() {
        let old = NOW - 8.0 * DAY_MS; // outside 7-day window, inside month
        let events = vec![ev(old)];
        assert_eq!(event_row_counts(&events, bounds()), counts(0, 0, 1, 1));
    }

    #[test]
    fn event_before_month_start_only_in_total() {
        let ancient = MONTH_START - 1.0;
        let events = vec![ev(ancient)];
        assert_eq!(event_row_counts(&events, bounds()), counts(0, 0, 0, 1));
    }

    #[test]
    fn mixed_events_correct_counts() {
        let events = vec![
            ev(NOW),                // today + week + month
            ev(NOW - DAY_MS),       // week + month
            ev(NOW - 8.0 * DAY_MS), // month only
            ev(MONTH_START - 1.0),  // none
        ];
        assert_eq!(event_row_counts(&events, bounds()), counts(1, 2, 3, 4));
    }

    #[test]
    fn stale_boundaries_miscount_crossed_day() {
        // Event timestamped 1 hour before midnight yesterday.
        let event_ts = TODAY_START - 3_600_000.0; // yesterday 23:00
        let events = vec![ev(event_ts)];

        // With current (today's) boundaries → NOT today, but still in the week window.
        let c = event_row_counts(&events, bounds());
        assert_eq!(c.today, 0, "event from yesterday must not count as today");
        assert_eq!(c.week, 1, "but it is still within the 7-day window");
        assert_eq!(c.month, 1);
        assert_eq!(c.total, 1);

        // With yesterday's boundaries (simulating stored stale counts) → WAS today.
        let stale = Bounds {
            now: TODAY_START - 1.0,            // 23:59:59 yesterday
            today_start: TODAY_START - DAY_MS, // yesterday midnight
            today_end: TODAY_START,            // today midnight
            month_start: MONTH_START,
            week_start: TODAY_START - DAY_MS - 7.0 * DAY_MS,
        };
        let today_stale = event_row_counts(&events, stale).today;
        assert_eq!(
            today_stale, 1,
            "same event WAS counted as today under yesterday's stale boundaries"
        );
    }

    fn header_with(c: Counts) -> TopicHeader {
        let mut h = TopicHeader::new("t".into(), "Running".into());
        h.set_counts(c);
        h
    }

    #[test]
    fn topic_header_counts_round_trip() {
        let mut h = TopicHeader::new("t".into(), "Running".into());
        assert_eq!(h.counts(), Counts::default());
        h.set_counts(counts(1, 2, 3, 4));
        assert_eq!(h.counts(), counts(1, 2, 3, 4));
        assert_eq!(
            (h.count_today, h.count_week, h.count_month, h.count_total),
            (1, 2, 3, 4)
        );
    }

    #[test]
    fn with_added_event_now_bumps_every_period() {
        let h = with_added_event(&header_with(counts(1, 2, 3, 4)), NOW, bounds());
        assert_eq!(h.counts(), counts(2, 3, 4, 5));
    }

    #[test]
    fn with_added_event_yesterday_skips_today() {
        let h = with_added_event(&header_with(Counts::default()), NOW - DAY_MS, bounds());
        assert_eq!(h.counts(), counts(0, 1, 1, 1));
    }

    #[test]
    fn with_added_event_future_counts_month_but_not_week() {
        // A manually logged event two days ahead is outside the rolling
        // 7-day window (which ends at now) but still inside this month.
        let h = with_added_event(
            &header_with(Counts::default()),
            NOW + 2.0 * DAY_MS,
            bounds(),
        );
        assert_eq!(h.counts(), counts(0, 0, 1, 1));
    }

    #[test]
    fn with_added_event_keeps_identity() {
        let h = with_added_event(&header_with(Counts::default()), NOW, bounds());
        assert_eq!((h.id.as_str(), h.name.as_str()), ("t", "Running"));
    }

    #[test]
    fn topic_header_serde_round_trip() {
        let h = TopicHeader {
            count_total: 42,
            count_today: 1,
            count_week: 5,
            count_month: 10,
            ..TopicHeader::new("abc".into(), "Running".into())
        };
        let json = serde_json::to_string(&h).unwrap();
        let h2: TopicHeader = serde_json::from_str(&json).unwrap();
        assert_eq!(h, h2);
    }

    /// Records written while topics were ordered by hand carry a `position`.
    #[test]
    fn topic_header_with_legacy_position_deserializes() {
        let h = TopicHeader::new("abc".into(), "Running".into());
        let mut json = serde_json::to_value(&h).unwrap();
        json["position"] = 3.into();
        assert_eq!(serde_json::from_value::<TopicHeader>(json).unwrap(), h);
    }

    #[test]
    fn event_row_without_note_deserializes() {
        // Records and backups written before the note field existed.
        let json = r#"{"id":"e1","topic_id":"t1","timestamp":"2023-11-15T12:00:00.000Z","timestamp_ms":1700049600000}"#;
        let e: EventRow = serde_json::from_str(json).expect("legacy row must load");
        assert_eq!(e.note, None);
    }

    #[test]
    fn event_row_note_round_trips() {
        let e = EventRow {
            id: "e1".into(),
            note: Some("Bergauf, 12 km".into()),
            ..Default::default()
        };
        let back: EventRow = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!(back.note.as_deref(), Some("Bergauf, 12 km"));
    }

    #[test]
    fn event_row_serde_round_trip() {
        let e = EventRow {
            id: "e1".into(),
            topic_id: "t1".into(),
            timestamp: "2023-11-15T12:00:00.000Z".into(),
            timestamp_ms: NOW,
            ..Default::default()
        };
        let json = serde_json::to_string(&e).unwrap();
        let e2: EventRow = serde_json::from_str(&json).unwrap();
        assert_eq!(e, e2);
    }
}
