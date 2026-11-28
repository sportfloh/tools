//! Touch gestures: swipe right from the left edge to go back, and swipe an
//! event row left to reveal its Delete button. The decisions are pure.

use leptos::prelude::*;
use web_sys::TouchEvent;

/// A back swipe must start this close to the left edge (CSS px)…
const BACK_EDGE: f64 = 40.0;
/// …and move right at least this far, more than it moves vertically.
const BACK_DISTANCE: f64 = 50.0;
/// Swiping a row left this far reveals its Delete button.
const ROW_REVEAL: f64 = 50.0;
/// Swiping a revealed row right this far hides it again.
const ROW_HIDE: f64 = 20.0;

/// Whether a touch from `start_x` that moved `(dx, dy)` is a back swipe.
pub(crate) fn is_back_swipe(start_x: f64, dx: f64, dy: f64) -> bool {
    start_x < BACK_EDGE && dx > BACK_DISTANCE && dx > dy.abs()
}

/// What a horizontal swipe of `dx` on an event row does.
#[derive(Debug, PartialEq)]
pub(crate) enum RowSwipe {
    Reveal,
    Hide,
    Nothing,
}

pub(crate) fn row_swipe(dx: f64) -> RowSwipe {
    if dx < -ROW_REVEAL {
        RowSwipe::Reveal
    } else if dx > ROW_HIDE {
        RowSwipe::Hide
    } else {
        RowSwipe::Nothing
    }
}

/// `(on:touchstart, on:touchend)` handlers that call `on_back` on a back swipe.
pub(crate) fn swipe_back(
    on_back: impl Fn() + Copy + 'static,
) -> (
    impl Fn(TouchEvent) + Copy + 'static,
    impl Fn(TouchEvent) + Copy + 'static,
) {
    let start = StoredValue::new((0.0f64, 0.0f64));
    let on_start = move |ev: TouchEvent| {
        if let Some(t) = ev.touches().get(0) {
            start.set_value((t.client_x() as f64, t.client_y() as f64));
        }
    };
    let on_end = move |ev: TouchEvent| {
        if let Some(t) = ev.changed_touches().get(0) {
            let (sx, sy) = start.get_value();
            if is_back_swipe(sx, t.client_x() as f64 - sx, t.client_y() as f64 - sy) {
                on_back();
            }
        }
    };
    (on_start, on_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_swipe_needs_edge_start_and_mostly_horizontal_move() {
        assert!(is_back_swipe(10.0, 80.0, 20.0));
        assert!(is_back_swipe(10.0, 80.0, -20.0));
        assert!(!is_back_swipe(60.0, 80.0, 0.0), "not from the edge");
        assert!(!is_back_swipe(10.0, 40.0, 0.0), "too short");
        assert!(!is_back_swipe(10.0, 80.0, 90.0), "mostly vertical");
    }

    #[test]
    fn row_swipe_thresholds() {
        assert_eq!(row_swipe(-60.0), RowSwipe::Reveal);
        assert_eq!(row_swipe(30.0), RowSwipe::Hide);
        assert_eq!(row_swipe(-30.0), RowSwipe::Nothing);
        assert_eq!(row_swipe(10.0), RowSwipe::Nothing);
    }
}
