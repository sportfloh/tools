//! The event detail screen: time, note and location of one event.

use crate::context::{DetailEvents, Nav, TopicList, ctx, find_topic};
use crate::db::{self, get_db};
use crate::geo::map_url;
use crate::gestures::swipe_back;
use crate::header::NavHeader;
use crate::model::EventRow;
use crate::time::{INVALID_DATE, iso_string, local_datetime_str, parse_local_datetime};
use crate::toasts::Toasts;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Shown for a value the GPS fix did not include.
const MISSING: &str = "—";

/// `v` with `decimals` places and a unit after a space, e.g. "520.0 m".
fn fmt_unit(v: Option<f64>, unit: &str, decimals: usize) -> String {
    v.map(|n| format!("{n:.decimals$} {unit}"))
        .unwrap_or_else(|| MISSING.into())
}

/// A latitude or longitude, e.g. "48.137154°".
fn fmt_coord(v: Option<f64>) -> String {
    v.map(|n| format!("{n:.6}°"))
        .unwrap_or_else(|| MISSING.into())
}

#[component]
pub fn EventDetail() -> impl IntoView {
    let nav = ctx::<Nav>();
    let (on_touch_start, on_touch_end) = swipe_back(move || nav.back_from_event());
    // Changes only when a different event is opened (not on every update).
    let open_id = Memo::new(move |_| nav.event.with(|e| e.as_ref().map(|e| e.id.clone())));

    view! {
        <div class="event-detail-wrapper" on:touchstart=on_touch_start on:touchend=on_touch_end>
            <NavHeader title="Event" on_back=move || nav.back_from_event() />
            <div class="event-detail-main">
                // Rendered once per opened event, so the fields keep focus
                // while a save or GPS fix lands.
                <Show when=move || open_id.with(Option::is_some)>
                    <EventEditCard open_id=open_id />
                </Show>
                {move || nav.event.get().map(|ev| view! { <LocationCard ev=ev /> })}
            </div>
        </div>
    }
}

/// Editable time and note of the open event (`open_id`).
#[component]
fn EventEditCard(open_id: Memo<Option<String>>) -> impl IntoView {
    let nav = ctx::<Nav>();
    let detail = ctx::<DetailEvents>();
    let topic_list = ctx::<TopicList>();
    let toasts = ctx::<Toasts>();
    let note_draft = RwSignal::new(String::new());
    let time_draft = RwSignal::new(String::new());
    // Reset the drafts only when a different event is opened, so a GPS fix
    // arriving while typing does not wipe the draft.
    Effect::new(move |_| {
        open_id.track();
        if let Some(e) = nav.event.get_untracked() {
            note_draft.set(e.note.clone().unwrap_or_default());
            time_draft.set(local_datetime_str(e.timestamp_ms));
        }
    });

    let save_row = move |row: EventRow, done: &'static str, counts_changed: bool| {
        let Some(db) = get_db() else { return };
        spawn_local(async move {
            if !db::update_event(&db, &row).await {
                toasts.show("Not saved – the event no longer exists");
                return;
            }
            detail.replace(&row);
            nav.event.set(Some(row.clone()));
            if counts_changed
                && let Some(sig) = topic_list.with_untracked(|rows| find_topic(rows, &row.topic_id))
            {
                let fresh = db::refresh_topic_counts(&db, &sig.get_untracked()).await;
                sig.set(fresh);
            }
            toasts.show(done);
        });
    };
    let save_note = move |_| {
        let Some(current) = nav.event.get_untracked() else {
            return;
        };
        let draft = note_draft.get_untracked();
        let note = Some(draft.trim().to_string()).filter(|n| !n.is_empty());
        if note != current.note {
            save_row(EventRow { note, ..current }, "Note saved", false);
        }
    };
    // Compare instants, not strings: browsers drop ":00" seconds from the value.
    let time_changed = move || {
        let draft = parse_local_datetime(&time_draft.get());
        nav.event.with(|e| {
            e.as_ref().is_some_and(|e| {
                draft.is_none_or(|d| {
                    (d.get_time() - (e.timestamp_ms / 1000.0).floor() * 1000.0).abs() >= 1000.0
                })
            })
        })
    };
    let save_time = move |_| {
        let Some(current) = nav.event.get_untracked() else {
            return;
        };
        let Some(d) = parse_local_datetime(&time_draft.get_untracked()) else {
            toasts.show(INVALID_DATE);
            return;
        };
        let row = EventRow {
            timestamp: iso_string(&d),
            timestamp_ms: d.get_time(),
            ..current
        };
        save_row(row, "Time updated", true);
    };

    view! {
        <div class="event-detail-card event-edit-card">
            <div class="event-detail-section">
                <label class="event-detail-row event-edit-row">
                    <span class="event-detail-label">"Time"</span>
                    <input
                        class="event-time-input"
                        type="datetime-local"
                        step="1"
                        prop:value=time_draft
                        on:input=move |e| time_draft.set(event_target_value(&e))
                    />
                </label>
                <Show when=time_changed>
                    <div class="event-edit-actions">
                        <button class="event-save-btn" type="button" on:click=save_time>
                            "Save time"
                        </button>
                    </div>
                </Show>
            </div>
            <div class="event-detail-section">
                <label class="event-note-field">
                    <span class="event-detail-label">"Note"</span>
                    <textarea
                        class="event-note-input"
                        rows="3"
                        placeholder="Add a note…"
                        prop:value=note_draft
                        on:input=move |e| note_draft.set(event_target_value(&e))
                        on:blur=save_note
                    />
                </label>
            </div>
        </div>
    }
}

/// One "label … value" line of the location card.
#[component]
fn DetailRow(label: &'static str, value: String) -> impl IntoView {
    view! {
        <div class="event-detail-row">
            <span class="event-detail-label">{label}</span>
            <span class="event-detail-value">{value}</span>
        </div>
    }
}

/// The GPS fix of `ev` and a map link, or dashes before a fix arrived.
#[component]
fn LocationCard(ev: EventRow) -> impl IntoView {
    let map_href = ev.lat.zip(ev.lon).map(|(lat, lon)| map_url(lat, lon));
    view! {
        <div class="event-detail-card">
            <div class="event-detail-section">
                <DetailRow label="Latitude" value=fmt_coord(ev.lat) />
                <DetailRow label="Longitude" value=fmt_coord(ev.lon) />
                <DetailRow label="Altitude" value=fmt_unit(ev.altitude, "m", 1) />
                <DetailRow label="Accuracy" value=fmt_unit(ev.accuracy, "m ±", 1) />
                <DetailRow label="Alt. accuracy" value=fmt_unit(ev.altitude_accuracy, "m ±", 1) />
                {map_href.map(|href| view! {
                    <div class="event-detail-row">
                        <a class="event-map-link" href=href target="_blank" rel="noopener">
                            "Show on map ↗"
                        </a>
                    </div>
                })}
            </div>
            <div class="event-detail-section">
                <DetailRow label="Heading" value=fmt_unit(ev.heading, "°", 1) />
                <DetailRow label="Speed" value=fmt_unit(ev.speed, "m/s", 1) />
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_values_format_units_and_missing_fields() {
        assert_eq!(fmt_coord(Some(48.1371544)), "48.137154°");
        assert_eq!(fmt_coord(None), "—");
        assert_eq!(fmt_unit(Some(520.04), "m", 1), "520.0 m");
        assert_eq!(fmt_unit(Some(3.0), "m ±", 1), "3.0 m ±");
        assert_eq!(fmt_unit(Some(1.25), "m/s", 1), "1.2 m/s");
        assert_eq!(fmt_unit(None, "°", 1), "—");
    }
}
