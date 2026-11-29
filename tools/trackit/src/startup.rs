//! Startup and keeping counts fresh: open the database, show the stored
//! topics, apply a `?add=` link, and recount whenever the page returns to the
//! foreground.

use crate::context::{AppOwner, TopicList};
use crate::db;
use crate::deep_link;
use crate::time::time_boundaries;
use leptos::prelude::*;
use leptos::task::spawn_local;
use rexie::Rexie;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// Open the database and fill `topic_list`. `pending_add` is the `?add=`
/// topic read before startup. Sets `ready` once the list is shown, or
/// `error` if IndexedDB cannot be opened (e.g. private browsing).
pub(crate) async fn boot(
    topic_list: TopicList,
    owner: AppOwner,
    pending_add: Option<String>,
    ready: RwSignal<bool>,
    error: RwSignal<Option<String>>,
) {
    let db = match db::open_db().await {
        Ok(db) => db,
        Err(e) => {
            leptos::logging::error!("IndexedDB open failed: {e:?}");
            error.set(Some(e.to_string()));
            return;
        }
    };
    // Show the stored headers right away; counts are refreshed below, after
    // the list is on screen.
    let mut headers = db::load_topic_headers(&db).await;
    if let Some(name) = pending_add {
        deep_link::apply_add(&db, &mut headers, &name).await;
        deep_link::strip_query();
    }

    let db = db::set_db(db);
    topic_list.set(headers.into_iter().map(|h| owner.topic_signal(h)).collect());
    ready.set(true);

    // Stored counts may be stale (a day or more may have passed).
    refresh_all_topic_counts(&db, topic_list).await;
}

/// Recount every topic (index counts, one transaction), update the signals
/// whose counts changed and persist only those headers.
/// Called right after startup and whenever the page returns to the foreground.
pub(crate) async fn refresh_all_topic_counts(db: &Rexie, topic_list: TopicList) {
    let sigs = topic_list.get_untracked();
    let ids: Vec<String> = sigs
        .iter()
        .map(|s| s.with_untracked(|h| h.id.clone()))
        .collect();
    // One readonly transaction of index counts; no events are loaded.
    let Some(counts) = db::count_topic_events(db, &ids, time_boundaries()).await else {
        return;
    };
    let mut changed = Vec::new();
    for (sig, c) in sigs.iter().zip(counts) {
        if sig.with_untracked(|h| h.counts()) != c {
            sig.update(|h| h.set_counts(c));
            changed.push(sig.get_untracked());
        }
    }
    if !changed.is_empty() {
        db::save_topic_headers(db, &changed).await;
    }
}

/// Recount whenever the page becomes visible again. Cheap (index counts
/// only), and keeps the rolling 7-day count current too.
pub(crate) fn install_foreground_refresh(topic_list: TopicList) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let doc2 = doc.clone(); // moved into the closure
    let listener = Closure::<dyn Fn()>::new(move || {
        if doc2.hidden() {
            return; // fired while going to background — nothing to do
        }
        spawn_local(async move {
            let Some(db) = db::get_db() else { return };
            refresh_all_topic_counts(&db, topic_list).await;
        });
    });
    let _ =
        doc.add_event_listener_with_callback("visibilitychange", listener.as_ref().unchecked_ref());
    // The App component lives for the entire page lifetime, so the listener
    // should too. Leaking avoids the Send + Sync requirement that on_cleanup
    // imposes on its closure.
    listener.forget();
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use crate::db::{add_event, open_db, save_topic_header};
    use crate::model::{EventRow, TopicHeader};
    use crate::time::new_id;
    use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
    wasm_bindgen_test_configure!(run_in_browser);

    /// Calling `refresh_all_topic_counts` must replace stale denormalized
    /// counts with the values recomputed from the stored events.
    #[wasm_bindgen_test]
    async fn refresh_all_counts_corrects_stale_signal() {
        let db = open_db().await.unwrap();

        let topic_id = new_id();
        let header = TopicHeader {
            count_today: 99,
            count_week: 99,
            count_month: 99,
            count_total: 99,
            ..TopicHeader::new(topic_id.clone(), "stale-test".into())
        };
        save_topic_header(&db, &header).await;

        add_event(&db, &EventRow::now(topic_id.clone())).await;

        let sig: RwSignal<TopicHeader> = RwSignal::new(header);
        let topic_list: TopicList = RwSignal::new(vec![sig]);

        refresh_all_topic_counts(&db, topic_list).await;

        let h = sig.get_untracked();
        assert_eq!(h.count_total, 1, "total should be 1 after refresh");
        assert_ne!(h.count_today, 99, "today should not be stale 99");
    }
}
