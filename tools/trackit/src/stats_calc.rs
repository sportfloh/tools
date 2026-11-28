//! The numbers behind the statistics card (`stats.rs`): chart buckets and the
//! average interval. Pure Rust; the local-midnight bucket starts come from
//! `time::day_starts` / `time::week_starts`.

use crate::model::DAY_MS;

/// Count `timestamps` into buckets: bucket `i` covers `[starts[i], starts[i+1])`,
/// the last one `[starts[last], end)`. Timestamps outside are ignored.
/// `starts` must be ascending.
pub(crate) fn bucket_counts(timestamps: &[f64], starts: &[f64], end: f64) -> Vec<u32> {
    let mut counts = vec![0; starts.len()];
    for &t in timestamps {
        if starts.first().is_none_or(|&first| t < first) || t >= end {
            continue;
        }
        // Index of the last start <= t.
        let idx = starts.partition_point(|&s| s <= t) - 1;
        counts[idx] += 1;
    }
    counts
}

/// Mean time between consecutive events, `None` with fewer than two events.
pub(crate) fn average_interval_ms(timestamps: &[f64]) -> Option<f64> {
    if timestamps.len() < 2 {
        return None;
    }
    let min = timestamps.iter().copied().fold(f64::INFINITY, f64::min);
    let max = timestamps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Some((max - min) / (timestamps.len() - 1) as f64)
}

/// Human-readable interval: "every 12 min", "every 5 h", "every 2.3 days",
/// "every 3 weeks".
pub(crate) fn format_interval(ms: f64) -> String {
    const MIN: f64 = 60_000.0;
    const HOUR: f64 = 60.0 * MIN;
    let unit = |n: f64, one: &str, many: &str| {
        if n <= 1.0 {
            format!("every {one}")
        } else {
            format!("every {n} {many}")
        }
    };
    if ms < 59.5 * MIN {
        unit((ms / MIN).round(), "minute", "min")
    } else if ms < 23.5 * HOUR {
        unit((ms / HOUR).round(), "hour", "h")
    } else if ms < 13.95 * DAY_MS {
        // One decimal, without a trailing ".0".
        unit((ms / DAY_MS * 10.0).round() / 10.0, "day", "days")
    } else {
        unit((ms / (7.0 * DAY_MS)).round(), "week", "weeks")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: f64 = 3_600_000.0;
    const D: f64 = DAY_MS;

    #[test]
    fn bucket_counts_assigns_by_half_open_ranges() {
        let starts = [0.0, D, 2.0 * D];
        let ts = [
            0.0,         // first instant of bucket 0
            D - 1.0,     // last instant of bucket 0
            D,           // first instant of bucket 1
            2.0 * D + H, // bucket 2
            2.0 * D + H, // bucket 2 again
        ];
        assert_eq!(bucket_counts(&ts, &starts, 3.0 * D), [2, 1, 2]);
    }

    #[test]
    fn bucket_counts_ignores_out_of_range() {
        let starts = [D, 2.0 * D];
        let ts = [D - 1.0, 3.0 * D, 3.0 * D + 5.0];
        assert_eq!(bucket_counts(&ts, &starts, 3.0 * D), [0, 0]);
    }

    #[test]
    fn average_interval_needs_two_events() {
        assert_eq!(average_interval_ms(&[]), None);
        assert_eq!(average_interval_ms(&[5.0]), None);
    }

    #[test]
    fn average_interval_is_span_over_gaps() {
        // Order does not matter; 3 gaps over a 6-day span → 2 days.
        assert_eq!(
            average_interval_ms(&[6.0 * D, 0.0, 1.0 * D, 2.0 * D]),
            Some(2.0 * D)
        );
    }

    #[test]
    fn format_interval_picks_a_readable_unit() {
        assert_eq!(format_interval(12.0 * 60_000.0), "every 12 min");
        assert_eq!(format_interval(5.0 * H), "every 5 h");
        assert_eq!(format_interval(2.3 * D), "every 2.3 days");
        assert_eq!(format_interval(1.0 * D), "every day");
        assert_eq!(format_interval(21.0 * D), "every 3 weeks");
        assert_eq!(format_interval(20.0 * 1000.0), "every minute");
    }
}
