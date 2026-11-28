//! Logging an event: the atomic write, the GPS fix afterwards, Undo.

use crate::db;
use crate::geo::get_gps;
use crate::model::{EventRow, TopicHeader, with_added_event};
use crate::time::time_boundaries;
use crate::toasts::Toasts;
use leptos::prelude::*;
use leptos::task::spawn_local;
use rexie::Rexie;

/// Log `row` for the topic in `header`: persist the event together with the
/// bumped counts, then attach a GPS fix in the background once one arrives.
/// `on_saved` runs after the event has been persisted, `on_enriched` after the
/// GPS fix has been written. The fix is dropped if the event was deleted while
/// waiting for it.
pub(crate) async fn record_event(
    db: &Rexie,
    row: EventRow,
    header: RwSignal<TopicHeader>,
    on_saved: impl FnOnce(&EventRow),
    on_enriched: impl FnOnce(&EventRow),
) {
    let updated =
        header.with_untracked(|h| with_added_event(h, row.timestamp_ms, time_boundaries()));
    if !db::add_event_and_update_header(db, &row, &updated).await {
        return;
    }
    header.set(updated);
    on_saved(&row);
    if let Some(gps) = get_gps().await
        && let Some(enriched) = db::enrich_gps(db, &row.id, &gps).await
    {
        on_enriched(&enriched);
    }
}

/// Undo a just-logged event: delete it and recompute the topic's counts from
/// what is left. Returns whether the event was deleted. A GPS fix that
/// arrives afterwards is dropped by `db::enrich_gps`, which only touches
/// stored events.
pub(crate) async fn undo_logged_event(
    db: &Rexie,
    event_id: &str,
    header: RwSignal<TopicHeader>,
) -> bool {
    if !db::delete_event(db, event_id).await {
        return false;
    }
    let fresh = db::refresh_topic_counts(db, &header.get_untracked()).await;
    header.set(fresh);
    true
}

/// Toast "Logged in <topic>" with an Undo that deletes `row` again.
/// `on_undo` runs with the event id as soon as Undo is tapped (e.g. to drop
/// the row from a visible list), before the delete is written.
pub(crate) fn show_logged_toast(
    toasts: Toasts,
    header: RwSignal<TopicHeader>,
    row: &EventRow,
    on_undo: impl Fn(&str) + Send + Sync + 'static,
) {
    let event_id = row.id.clone();
    let name = header.with_untracked(|h| h.name.clone());
    toasts.show_with_undo(format!("Logged in {name}"), move || {
        on_undo(&event_id);
        let event_id = event_id.clone();
        spawn_local(async move {
            if let Some(db) = db::get_db() {
                undo_logged_event(&db, &event_id, header).await;
            }
        });
    });
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use crate::db::{load_events_for_topic, open_db, save_topic_header};
    use crate::time::new_id;
    use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
    wasm_bindgen_test_configure!(run_in_browser);

    /// Undo removes the event and brings the topic's counts back down.
    #[wasm_bindgen_test]
    async fn undo_logged_event_restores_counts() {
        let db = open_db().await.unwrap();
        let header = TopicHeader::new(new_id(), "undo-test".into());
        save_topic_header(&db, &header).await;
        let sig = RwSignal::new(header);

        let row = EventRow::now(sig.with_untracked(|h| h.id.clone()));
        record_event(&db, row.clone(), sig, |_| {}, |_| {}).await;
        assert_eq!(sig.get_untracked().count_total, 1);

        assert!(undo_logged_event(&db, &row.id, sig).await);
        assert_eq!(sig.get_untracked().counts(), Default::default());
        let topic_id = sig.with_untracked(|h| h.id.clone());
        assert!(load_events_for_topic(&db, &topic_id).await.is_empty());
    }
}
