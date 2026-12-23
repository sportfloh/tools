//! IndexedDB access via rexie: the schema, the thread-local handle, and one
//! function per read or write. Each function runs in its own transaction and
//! reports failure as `None` / `false` / an empty list, never by panicking.

use crate::geo::GpsFix;
use crate::model::{Bounds, Counts, EventRow, TopicHeader};
use crate::topics::sort_topics;
use futures::future::join_all;
use rexie::{Index, KeyRange, ObjectStore, Rexie, Store, Transaction, TransactionMode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsValue;

// ─── Schema ───────────────────────────────────────────────────────────────────

const DB_NAME: &str = "trackit-db";
/// Store of `TopicHeader`s, keyed by `id`.
const TOPICS: &str = "topics";
/// Store of `EventRow`s, keyed by `id`.
const EVENTS: &str = "events";
/// Events index on `topic_id`: all events of one topic.
const BY_TOPIC: &str = "by_topic";
/// Events index on `[topic_id, timestamp_ms]`: count a topic's events in a
/// time range without loading them.
const BY_TOPIC_TIME: &str = "by_topic_time";

/// Schema version. v2 added the `by_topic_time` index; opening an existing v1
/// database upgrades it in place (IndexedDB indexes the stored events).
pub(crate) const DB_VERSION: u32 = 2;

pub(crate) async fn open_db() -> Result<Rexie, rexie::Error> {
    open_db_named(DB_NAME, DB_VERSION).await
}

async fn open_db_named(name: &str, version: u32) -> Result<Rexie, rexie::Error> {
    Rexie::builder(name)
        .version(version)
        .add_object_store(ObjectStore::new(TOPICS).key_path("id"))
        .add_object_store(
            ObjectStore::new(EVENTS)
                .key_path("id")
                .add_index(Index::new(BY_TOPIC, "topic_id"))
                .add_index(Index::new_array(
                    BY_TOPIC_TIME,
                    ["topic_id", "timestamp_ms"],
                )),
        )
        .build()
        .await
}

// ─── Thread-local handle ──────────────────────────────────────────────────────

// Avoids Send + Sync requirement on Rexie.
thread_local! {
    static DB: RefCell<Option<Rc<Rexie>>> = const { RefCell::new(None) };
}

/// Store the opened database for `get_db`, returning the shared handle.
pub(crate) fn set_db(db: Rexie) -> Rc<Rexie> {
    let db = Rc::new(db);
    DB.with(|cell| *cell.borrow_mut() = Some(db.clone()));
    db
}

/// The database, once startup has opened it.
pub(crate) fn get_db() -> Option<Rc<Rexie>> {
    DB.with(|db| db.borrow().clone())
}

// ─── Small building blocks ────────────────────────────────────────────────────

/// A transaction on the single store `name`, and that store.
fn store_tx(db: &Rexie, name: &str, mode: TransactionMode) -> Option<(Transaction, Store)> {
    let tx = db.transaction(&[name], mode).ok()?;
    let store = tx.store(name).ok()?;
    Some((tx, store))
}

/// Serialize `value` and put it into `store`.
async fn put<T: Serialize>(store: &Store, value: &T) -> Option<()> {
    let val = serde_wasm_bindgen::to_value(value).ok()?;
    store.put(&val, None).await.ok()?;
    Some(())
}

/// Deserialize stored records, skipping any that no longer fit the type.
fn decode_all<T: DeserializeOwned>(values: Vec<JsValue>) -> Vec<T> {
    values
        .into_iter()
        .filter_map(|v| serde_wasm_bindgen::from_value(v).ok())
        .collect()
}

/// Key range selecting one topic in the `by_topic` index.
fn topic_key(topic_id: &str) -> Option<KeyRange> {
    KeyRange::only(&JsValue::from_str(topic_id)).ok()
}

/// Wait for `tx` to commit.
async fn commit(tx: Transaction) -> Option<()> {
    tx.done().await.ok().map(drop)
}

fn sort_newest_first(rows: &mut [EventRow]) {
    rows.sort_by(|a, b| {
        b.timestamp_ms
            .partial_cmp(&a.timestamp_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

// ─── Reads ────────────────────────────────────────────────────────────────────

/// All topics, in display order (see `sort_topics`).
pub(crate) async fn load_topic_headers(db: &Rexie) -> Vec<TopicHeader> {
    let Some((tx, store)) = store_tx(db, TOPICS, TransactionMode::ReadOnly) else {
        return Vec::new();
    };
    let records = store.get_all(None, None).await.unwrap_or_default();
    tx.done().await.ok();
    let mut headers: Vec<TopicHeader> = decode_all(records);
    sort_topics(&mut headers);
    headers
}

/// The events of one topic, newest first.
pub(crate) async fn load_events_for_topic(db: &Rexie, topic_id: &str) -> Vec<EventRow> {
    async {
        let (tx, store) = store_tx(db, EVENTS, TransactionMode::ReadOnly)?;
        let index = store.index(BY_TOPIC).ok()?;
        let records = index
            .get_all(topic_key(topic_id), None)
            .await
            .unwrap_or_default();
        tx.done().await.ok();
        let mut rows: Vec<EventRow> = decode_all(records);
        sort_newest_first(&mut rows);
        Some(rows)
    }
    .await
    .unwrap_or_default()
}

/// Every topic (in display order) with its events (newest first), read in
/// one transaction. `None` if the read failed.
pub(crate) async fn load_all_topics_with_events(
    db: &Rexie,
) -> Option<Vec<(TopicHeader, Vec<EventRow>)>> {
    let tx = db
        .transaction(&[TOPICS, EVENTS], TransactionMode::ReadOnly)
        .ok()?;
    let mut headers: Vec<TopicHeader> =
        decode_all(tx.store(TOPICS).ok()?.get_all(None, None).await.ok()?);
    let events: Vec<EventRow> = decode_all(tx.store(EVENTS).ok()?.get_all(None, None).await.ok()?);
    commit(tx).await?;
    sort_topics(&mut headers);
    let mut by_topic: HashMap<String, Vec<EventRow>> = HashMap::new();
    for ev in events {
        by_topic.entry(ev.topic_id.clone()).or_default().push(ev);
    }
    Some(
        headers
            .into_iter()
            .map(|h| {
                let mut evs = by_topic.remove(&h.id).unwrap_or_default();
                sort_newest_first(&mut evs);
                (h, evs)
            })
            .collect(),
    )
}

/// Today / week / month / total counts for each topic in `topic_ids`, using
/// index counts in one readonly transaction (no events are loaded). Same
/// boundary rules as `Counts::of_event`. `None` if the read failed.
pub(crate) async fn count_topic_events(
    db: &Rexie,
    topic_ids: &[String],
    b: Bounds,
) -> Option<Vec<Counts>> {
    let (tx, store) = store_tx(db, EVENTS, TransactionMode::ReadOnly)?;
    let by_time = store.index(BY_TOPIC_TIME).ok()?;
    let by_topic = store.index(BY_TOPIC).ok()?;
    let key = |id: &str, ms: f64| -> JsValue {
        js_sys::Array::of2(&JsValue::from_str(id), &JsValue::from_f64(ms)).into()
    };
    // [lower, upper] on the timestamp, each end open or closed.
    let range = |id: &str, lower: f64, upper: f64, upper_open: bool| {
        KeyRange::bound(
            &key(id, lower),
            &key(id, upper),
            Some(false),
            Some(upper_open),
        )
        .ok()
    };
    let mut out = Vec::with_capacity(topic_ids.len());
    for id in topic_ids {
        let today = range(id, b.today_start, b.today_end, true)?;
        let week = range(id, b.week_start, b.now, false)?;
        let month = range(id, b.month_start, f64::INFINITY, false)?;
        out.push(Counts {
            today: by_time.count(Some(today)).await.ok()?,
            week: by_time.count(Some(week)).await.ok()?,
            month: by_time.count(Some(month)).await.ok()?,
            total: by_topic.count(Some(topic_key(id)?)).await.ok()?,
        });
    }
    commit(tx).await?;
    Some(out)
}

// ─── Topic writes ─────────────────────────────────────────────────────────────

/// Insert or overwrite one header. Returns whether it was stored.
pub(crate) async fn save_topic_header(db: &Rexie, h: &TopicHeader) -> bool {
    async {
        let (tx, store) = store_tx(db, TOPICS, TransactionMode::ReadWrite)?;
        put(&store, h).await?;
        commit(tx).await
    }
    .await
    .is_some()
}

/// Save several headers (e.g. after a recount) in one transaction.
pub(crate) async fn save_topic_headers(db: &Rexie, headers: &[TopicHeader]) -> bool {
    async {
        let (tx, store) = store_tx(db, TOPICS, TransactionMode::ReadWrite)?;
        for h in headers {
            put(&store, h).await?;
        }
        commit(tx).await
    }
    .await
    .is_some()
}

/// Recount one topic (via the index, without loading its events) and
/// persist the header if its counts changed. Returns the input unchanged if
/// the count failed.
pub(crate) async fn refresh_topic_counts(db: &Rexie, header: &TopicHeader) -> TopicHeader {
    let b = crate::time::time_boundaries();
    let Some(counts) = count_topic_events(db, std::slice::from_ref(&header.id), b).await else {
        return header.clone();
    };
    let mut updated = header.clone();
    updated.set_counts(counts[0]);
    if updated != *header {
        save_topic_header(db, &updated).await;
    }
    updated
}

/// Delete a topic and all of its events in one transaction. Only the
/// events' primary keys are fetched, and every delete is issued at once.
/// Returns whether the transaction committed.
pub(crate) async fn delete_topic(db: &Rexie, topic_id: &str) -> bool {
    async {
        let tx = db
            .transaction(&[EVENTS, TOPICS], TransactionMode::ReadWrite)
            .ok()?;
        let events = tx.store(EVENTS).ok()?;
        let keys = events
            .index(BY_TOPIC)
            .ok()?
            .get_all_keys(topic_key(topic_id), None)
            .await
            .ok()?;
        let deleted = join_all(keys.into_iter().map(|k| events.delete(k))).await;
        if deleted.iter().any(Result::is_err) {
            return None;
        }
        tx.store(TOPICS)
            .ok()?
            .delete(JsValue::from_str(topic_id))
            .await
            .ok()?;
        commit(tx).await
    }
    .await
    .is_some()
}

// ─── Event writes ─────────────────────────────────────────────────────────────

/// The database the WASM tests use, so they never touch the app's own data.
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) async fn test_db() -> Rexie {
    open_db_named("trackit-test-db", DB_VERSION)
        .await
        .expect("test database opens")
}

/// Single-event put; production code uses the atomic / bulk variants.
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) async fn add_event(db: &Rexie, row: &EventRow) -> bool {
    async {
        let (tx, store) = store_tx(db, EVENTS, TransactionMode::ReadWrite)?;
        put(&store, row).await?;
        commit(tx).await
    }
    .await
    .is_some()
}

/// Write the new event `row` and its topic's updated `header` in one
/// transaction. Returns whether both were stored.
pub(crate) async fn add_event_and_update_header(
    db: &Rexie,
    row: &EventRow,
    header: &TopicHeader,
) -> bool {
    async {
        let tx = db
            .transaction(&[EVENTS, TOPICS], TransactionMode::ReadWrite)
            .ok()?;
        put(&tx.store(EVENTS).ok()?, row).await?;
        put(&tx.store(TOPICS).ok()?, header).await?;
        commit(tx).await
    }
    .await
    .is_some()
}

/// Write all `rows` in one readwrite transaction: either every row is stored
/// or (on failure) none is. Returns whether the transaction committed.
pub(crate) async fn add_events_bulk(db: &Rexie, rows: &[EventRow]) -> bool {
    async {
        let (tx, store) = store_tx(db, EVENTS, TransactionMode::ReadWrite)?;
        let vals = rows
            .iter()
            .map(serde_wasm_bindgen::to_value)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        // Issue every put at once; IndexedDB queues them in this transaction.
        // Awaiting each one before the next made big imports take seconds.
        let results = join_all(vals.iter().map(|v| store.put(v, None))).await;
        if results.iter().any(Result::is_err) {
            return None;
        }
        commit(tx).await
    }
    .await
    .is_some()
}

/// Overwrite `row` (note, timestamp, …) only if an event with its id is still
/// stored, so an edit can never resurrect a deleted event. Returns whether
/// the row was written.
pub(crate) async fn update_event(db: &Rexie, row: &EventRow) -> bool {
    async {
        let (tx, store) = store_tx(db, EVENTS, TransactionMode::ReadWrite)?;
        // get + put in one readwrite transaction, so a delete cannot slip in between.
        store.get(JsValue::from_str(&row.id)).await.ok()??;
        put(&store, row).await?;
        commit(tx).await
    }
    .await
    .is_some()
}

/// Attach `gps` to the *stored* event `event_id` (so a note written while the
/// fix was pending is kept) and return the updated row. `None` if the event
/// no longer exists or the write failed.
pub(crate) async fn enrich_gps(db: &Rexie, event_id: &str, gps: &GpsFix) -> Option<EventRow> {
    let (tx, store) = store_tx(db, EVENTS, TransactionMode::ReadWrite)?;
    // get + put in one readwrite transaction, so a delete or an edit cannot
    // slip in between.
    let stored = store.get(JsValue::from_str(event_id)).await.ok()??;
    let mut row: EventRow = serde_wasm_bindgen::from_value(stored).ok()?;
    row.lat = Some(gps.lat);
    row.lon = Some(gps.lon);
    row.altitude = gps.altitude;
    row.heading = gps.heading;
    row.speed = gps.speed;
    row.accuracy = Some(gps.accuracy);
    row.altitude_accuracy = gps.altitude_accuracy;
    put(&store, &row).await?;
    commit(tx).await?;
    Some(row)
}

/// Delete one event. Returns whether the transaction committed.
pub(crate) async fn delete_event(db: &Rexie, event_id: &str) -> bool {
    async {
        let (tx, store) = store_tx(db, EVENTS, TransactionMode::ReadWrite)?;
        store.delete(JsValue::from_str(event_id)).await.ok()?;
        commit(tx).await
    }
    .await
    .is_some()
}
// ─── WASM integration tests (IDB) ────────────────────────────────────────────
//
// Run with: wasm-pack test --headless --chrome
#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::{
        DB_VERSION, EventRow, GpsFix, TopicHeader, add_event, add_event_and_update_header,
        add_events_bulk, count_topic_events, delete_event, delete_topic, enrich_gps,
        load_all_topics_with_events, load_events_for_topic, load_topic_headers, open_db_named,
        refresh_topic_counts, save_topic_header, save_topic_headers, test_db, update_event,
    };
    use crate::model::{DAY_MS, event_row_counts};
    use crate::time::time_boundaries;
    use rexie::{Index, ObjectStore};
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn test_header(id: &str, name: &str) -> TopicHeader {
        TopicHeader::new(id.into(), name.into())
    }

    fn test_event(id: &str, topic_id: &str, ts_ms: f64) -> EventRow {
        EventRow {
            id: id.into(),
            topic_id: topic_id.into(),
            timestamp: "2023-11-15T12:00:00.000Z".into(),
            timestamp_ms: ts_ms,
            ..Default::default()
        }
    }

    // IDB: save a topic then load it back
    #[wasm_bindgen_test]
    async fn idb_save_and_load_topic() {
        let db = test_db().await;
        let hdr = test_header("topic-idb-1", "Running");
        save_topic_header(&db, &hdr).await;
        let loaded = load_topic_headers(&db).await;
        assert!(
            loaded
                .iter()
                .any(|h| h.id == "topic-idb-1" && h.name == "Running")
        );
    }

    // IDB: add an event then retrieve it by topic
    #[wasm_bindgen_test]
    async fn idb_add_and_load_events() {
        let db = test_db().await;
        let ev = test_event("ev-idb-1", "topic-idb-2", 1_700_046_000_000.0);
        save_topic_header(&db, &test_header("topic-idb-2", "Cycling")).await;
        add_event(&db, &ev).await;
        let events = load_events_for_topic(&db, "topic-idb-2").await;
        assert!(events.iter().any(|e| e.id == "ev-idb-1"));
    }

    // IDB: delete an event
    #[wasm_bindgen_test]
    async fn idb_delete_event() {
        let db = test_db().await;
        let ev = test_event("ev-idb-del", "topic-idb-3", 1_700_046_000_000.0);
        save_topic_header(&db, &test_header("topic-idb-3", "Swimming")).await;
        add_event(&db, &ev).await;
        delete_event(&db, "ev-idb-del").await;
        let events = load_events_for_topic(&db, "topic-idb-3").await;
        assert!(!events.iter().any(|e| e.id == "ev-idb-del"));
    }

    // IDB: deleting a topic also removes all its events
    #[wasm_bindgen_test]
    async fn idb_delete_topic_cascades() {
        let db = test_db().await;
        save_topic_header(&db, &test_header("topic-del-1", "Yoga")).await;
        add_event(&db, &test_event("ev-del-1", "topic-del-1", 1_000.0)).await;
        add_event(&db, &test_event("ev-del-2", "topic-del-1", 2_000.0)).await;

        delete_topic(&db, "topic-del-1").await;

        let topics = load_topic_headers(&db).await;
        assert!(!topics.iter().any(|h| h.id == "topic-del-1"));

        let events = load_events_for_topic(&db, "topic-del-1").await;
        assert!(events.is_empty());
    }

    // IDB: saving a topic header twice with the same ID overwrites it
    #[wasm_bindgen_test]
    async fn idb_save_topic_header_overwrites() {
        let db = test_db().await;
        let mut hdr = test_header("topic-upsert-1", "Meditation");
        save_topic_header(&db, &hdr).await;

        hdr.count_total = 42;
        hdr.count_today = 3;
        save_topic_header(&db, &hdr).await;

        let topics = load_topic_headers(&db).await;
        let reloaded = topics
            .iter()
            .find(|h| h.id == "topic-upsert-1")
            .expect("topic should still exist");
        assert_eq!(reloaded.count_total, 42);
        assert_eq!(reloaded.count_today, 3);
    }

    // IDB: load_events_for_topic returns events newest-first
    #[wasm_bindgen_test]
    async fn idb_load_events_sorted_descending() {
        let db = test_db().await;
        save_topic_header(&db, &test_header("topic-sort-1", "Running")).await;
        add_event(&db, &test_event("ev-sort-1", "topic-sort-1", 1_000.0)).await;
        add_event(&db, &test_event("ev-sort-2", "topic-sort-1", 3_000.0)).await;
        add_event(&db, &test_event("ev-sort-3", "topic-sort-1", 2_000.0)).await;

        let events = load_events_for_topic(&db, "topic-sort-1").await;
        assert_eq!(events.len(), 3);
        assert!(
            events[0].timestamp_ms >= events[1].timestamp_ms
                && events[1].timestamp_ms >= events[2].timestamp_ms,
            "events should be in descending order by timestamp_ms"
        );
    }

    // IDB: add_event_and_update_header writes event + header atomically
    #[wasm_bindgen_test]
    async fn idb_add_event_and_update_header_atomic() {
        let db = test_db().await;

        let hdr = test_header("topic-atomic-1", "Atomic test");
        save_topic_header(&db, &hdr).await;

        let ev = test_event("ev-atomic-1", "topic-atomic-1", js_sys::Date::now());
        let updated_hdr = TopicHeader {
            count_total: 1,
            ..hdr.clone()
        };

        let ok = add_event_and_update_header(&db, &ev, &updated_hdr).await;
        assert!(ok, "atomic write should succeed");

        let topics = load_topic_headers(&db).await;
        let saved = topics
            .iter()
            .find(|h| h.id == "topic-atomic-1")
            .expect("topic must still exist");
        assert_eq!(
            saved.count_total, 1,
            "count_total must be 1 after atomic write"
        );

        let events = load_events_for_topic(&db, "topic-atomic-1").await;
        assert!(
            events.iter().any(|e| e.id == "ev-atomic-1"),
            "event must be present in IDB"
        );
    }

    // IDB: refresh_topic_counts overwrites stale counts with recomputed values
    #[wasm_bindgen_test]
    async fn idb_refresh_topic_counts() {
        let db = test_db().await;

        // Save a topic with obviously wrong (stale) counts.
        let stale = TopicHeader {
            count_total: 999,
            count_today: 999,
            count_week: 999,
            count_month: 999,
            ..test_header("topic-refresh-1", "Refresh test")
        };
        save_topic_header(&db, &stale).await;

        // Add exactly one event timestamped right now.
        let ev = EventRow::now("topic-refresh-1".into());
        add_event(&db, &ev).await;

        // Refresh recomputes counts from actual events.
        let refreshed = refresh_topic_counts(&db, &stale).await;

        assert_eq!(refreshed.count_total, 1, "total must be 1 after refresh");
        assert_eq!(refreshed.count_today, 1, "today must be 1 after refresh");
        assert_eq!(refreshed.count_week, 1, "week must be 1 after refresh");
        assert_eq!(refreshed.count_month, 1, "month must be 1 after refresh");

        // The persisted value must also be corrected.
        let headers = load_topic_headers(&db).await;
        let saved = headers
            .iter()
            .find(|h| h.id == "topic-refresh-1")
            .expect("topic must still exist");
        assert_eq!(
            saved.count_today, 1,
            "persisted count_today must be corrected"
        );
        assert_eq!(
            saved.count_total, 1,
            "persisted count_total must be corrected"
        );
    }

    // IDB: updating an event that was deleted meanwhile must not bring it back
    #[wasm_bindgen_test]
    async fn idb_update_event_does_not_resurrect_deleted_event() {
        let db = test_db().await;
        let ev = test_event("ev-update-del", "topic-update-1", 1_000.0);
        add_event(&db, &ev).await;
        delete_event(&db, "ev-update-del").await;

        let edited = EventRow {
            note: Some("edited".into()),
            ..ev
        };
        assert!(!update_event(&db, &edited).await, "nothing to update");

        let events = load_events_for_topic(&db, "topic-update-1").await;
        assert!(
            !events.iter().any(|e| e.id == "ev-update-del"),
            "deleted event must stay deleted"
        );
    }

    // IDB: updating an existing event overwrites it in place
    #[wasm_bindgen_test]
    async fn idb_update_event_overwrites_existing_event() {
        let db = test_db().await;
        let ev = test_event("ev-update-upd", "topic-update-2", 1_000.0);
        add_event(&db, &ev).await;

        let enriched = EventRow {
            lat: Some(48.1),
            lon: Some(11.5),
            ..ev
        };
        assert!(update_event(&db, &enriched).await);

        let events = load_events_for_topic(&db, "topic-update-2").await;
        assert_eq!(events.len(), 1);
        assert_eq!((events[0].lat, events[0].lon), (Some(48.1), Some(11.5)));
    }

    // IDB: an open that IndexedDB rejects is reported as Err instead of panicking
    #[wasm_bindgen_test]
    async fn idb_open_failure_returns_err() {
        // Opening an existing database at a lower version is always a VersionError.
        open_db_named("trackit-test-version", 2)
            .await
            .expect("first open succeeds")
            .close();
        assert!(open_db_named("trackit-test-version", 1).await.is_err());
    }

    // IDB: bulk insert stores every row in one go
    #[wasm_bindgen_test]
    async fn idb_add_events_bulk_writes_all() {
        let db = test_db().await;
        let rows: Vec<EventRow> = (0..50)
            .map(|i| test_event(&format!("ev-bulk-{i}"), "topic-bulk-1", i as f64))
            .collect();
        assert!(
            add_events_bulk(&db, &rows).await,
            "transaction should commit"
        );
        let events = load_events_for_topic(&db, "topic-bulk-1").await;
        assert_eq!(events.len(), 50);
    }

    // IDB: bulk insert of nothing is a successful no-op
    #[wasm_bindgen_test]
    async fn idb_add_events_bulk_empty_is_ok() {
        let db = test_db().await;
        assert!(add_events_bulk(&db, &[]).await);
    }

    // IDB: headers saved in one batch come back with the most entries first
    #[wasm_bindgen_test]
    async fn idb_save_topic_headers_come_back_by_total() {
        let db = open_db_named("trackit-test-order", 1).await.unwrap();
        let mut headers = vec![
            TopicHeader {
                count_total: 0,
                ..test_header("o-1", "A")
            },
            TopicHeader {
                count_total: 2,
                ..test_header("o-2", "B")
            },
            TopicHeader {
                count_total: 1,
                ..test_header("o-3", "C")
            },
        ];
        assert!(save_topic_headers(&db, &headers).await);
        let loaded: Vec<String> = load_topic_headers(&db)
            .await
            .into_iter()
            .map(|h| h.id)
            .collect();
        assert_eq!(loaded, ["o-2", "o-3", "o-1"]);

        // Saving again overwrites the stored totals.
        headers[0].count_total = 4;
        headers[1].count_total = 3;
        assert!(save_topic_headers(&db, &headers[..2]).await);
        let loaded: Vec<String> = load_topic_headers(&db)
            .await
            .into_iter()
            .map(|h| h.id)
            .collect();
        assert_eq!(loaded, ["o-1", "o-2", "o-3"]);
    }

    fn fix() -> GpsFix {
        GpsFix {
            lat: 48.137,
            lon: 11.575,
            altitude: Some(520.0),
            heading: None,
            speed: None,
            accuracy: 5.0,
            altitude_accuracy: None,
        }
    }

    // IDB: a note written while the GPS fix was pending survives the fix
    #[wasm_bindgen_test]
    async fn idb_enrich_gps_keeps_note() {
        let db = test_db().await;
        let ev = test_event("ev-gps-note", "topic-gps-1", 1_000.0);
        add_event(&db, &ev).await;
        let with_note = EventRow {
            note: Some("felt great".into()),
            ..ev.clone()
        };
        assert!(update_event(&db, &with_note).await);

        let enriched = enrich_gps(&db, &ev.id, &fix()).await.expect("event exists");
        assert_eq!(enriched.note.as_deref(), Some("felt great"));
        assert_eq!(
            (enriched.lat, enriched.altitude),
            (Some(48.137), Some(520.0))
        );

        let stored = load_events_for_topic(&db, "topic-gps-1").await;
        assert_eq!(stored, vec![enriched]);
    }

    // IDB: a GPS fix for a deleted event writes nothing
    #[wasm_bindgen_test]
    async fn idb_enrich_gps_skips_deleted_event() {
        let db = test_db().await;
        let ev = test_event("ev-gps-del", "topic-gps-2", 1_000.0);
        add_event(&db, &ev).await;
        delete_event(&db, &ev.id).await;
        assert_eq!(enrich_gps(&db, &ev.id, &fix()).await, None);
        assert!(load_events_for_topic(&db, "topic-gps-2").await.is_empty());
    }

    // IDB: moving an event's timestamp back a few days updates the counts
    #[wasm_bindgen_test]
    async fn idb_update_event_changes_timestamp_and_counts() {
        let db = test_db().await;
        let header = test_header("topic-move-1", "Move");
        save_topic_header(&db, &header).await;
        let now = js_sys::Date::now();
        let ev = test_event("ev-move-1", "topic-move-1", now);
        add_event(&db, &ev).await;
        assert_eq!(refresh_topic_counts(&db, &header).await.count_today, 1);

        let three_days_ago = now - 3.0 * DAY_MS;
        let moved = EventRow {
            timestamp: js_sys::Date::new(&three_days_ago.into())
                .to_iso_string()
                .as_string()
                .unwrap(),
            timestamp_ms: three_days_ago,
            ..ev
        };
        assert!(update_event(&db, &moved).await);
        let counts = refresh_topic_counts(&db, &header).await;
        assert_eq!(
            (counts.count_today, counts.count_week, counts.count_total),
            (0, 1, 1)
        );
    }

    // IDB: index counts agree with counting the loaded events
    #[wasm_bindgen_test]
    async fn idb_count_topic_events_matches_event_row_counts() {
        let db = test_db().await;
        let b = time_boundaries();
        let d = DAY_MS;
        let rows = vec![
            test_event("cnt-1", "topic-cnt-a", b.now), // today, week, month
            test_event("cnt-2", "topic-cnt-a", b.today_start), // first instant of today
            test_event("cnt-3", "topic-cnt-a", b.now - 3.0 * d), // week
            test_event("cnt-4", "topic-cnt-a", b.now - 10.0 * d), // maybe month
            test_event("cnt-5", "topic-cnt-a", b.month_start - 1.0), // before this month
            test_event("cnt-6", "topic-cnt-a", b.now + 2.0 * d), // future: month, total
            test_event("cnt-7", "topic-cnt-b", b.now), // other topic
        ];
        assert!(add_events_bulk(&db, &rows).await);

        let ids = vec![
            "topic-cnt-a".to_string(),
            "topic-cnt-b".to_string(),
            "topic-cnt-none".to_string(),
        ];
        let counts = count_topic_events(&db, &ids, b).await.expect("count read");
        let expect = |topic: &str| {
            let evs: Vec<EventRow> = rows
                .iter()
                .filter(|e| e.topic_id == topic)
                .cloned()
                .collect();
            event_row_counts(&evs, b)
        };
        assert_eq!(
            counts,
            vec![
                expect("topic-cnt-a"),
                expect("topic-cnt-b"),
                Default::default()
            ]
        );
    }

    // IDB: a v1 database (no by_topic_time index) upgrades with its data intact
    #[wasm_bindgen_test]
    async fn idb_upgrade_v1_to_v2_keeps_data_and_indexes_it() {
        let name = "trackit-test-upgrade";
        let v1 = rexie::Rexie::builder(name)
            .version(1)
            .add_object_store(ObjectStore::new("topics").key_path("id"))
            .add_object_store(
                ObjectStore::new("events")
                    .key_path("id")
                    .add_index(Index::new("by_topic", "topic_id")),
            )
            .build()
            .await
            .unwrap();
        let now = js_sys::Date::now();
        assert!(
            add_events_bulk(
                &v1,
                &[
                    test_event("up-1", "topic-up", now),
                    test_event("up-2", "topic-up", now - 1.0)
                ]
            )
            .await
        );
        v1.close();

        let v2 = open_db_named(name, DB_VERSION).await.expect("upgrade");
        assert_eq!(load_events_for_topic(&v2, "topic-up").await.len(), 2);
        let counts = count_topic_events(&v2, &["topic-up".to_string()], time_boundaries())
            .await
            .expect("count read");
        assert_eq!((counts[0].today, counts[0].total), (2, 2));
    }

    // IDB: deleting a big topic removes all its events and nothing else
    #[wasm_bindgen_test]
    async fn idb_delete_topic_with_many_events() {
        let db = test_db().await;
        save_topic_header(&db, &test_header("topic-big-del", "Big")).await;
        let rows: Vec<EventRow> = (0..2000)
            .map(|i| test_event(&format!("big-del-{i}"), "topic-big-del", i as f64))
            .collect();
        assert!(add_events_bulk(&db, &rows).await);
        add_event(&db, &test_event("big-keep-1", "topic-big-keep", 1.0)).await;

        delete_topic(&db, "topic-big-del").await;

        assert!(load_events_for_topic(&db, "topic-big-del").await.is_empty());
        assert!(
            !load_topic_headers(&db)
                .await
                .iter()
                .any(|h| h.id == "topic-big-del")
        );
        assert_eq!(load_events_for_topic(&db, "topic-big-keep").await.len(), 1);
    }

    // IDB: one read returns every topic in display order with its events
    #[wasm_bindgen_test]
    async fn idb_load_all_topics_with_events_groups_by_topic() {
        let db = open_db_named("trackit-test-load-all", DB_VERSION)
            .await
            .unwrap();
        let headers = [
            TopicHeader {
                count_total: 1,
                ..test_header("all-b", "B")
            },
            TopicHeader {
                count_total: 2,
                ..test_header("all-a", "A")
            },
        ];
        assert!(save_topic_headers(&db, &headers).await);
        assert!(
            add_events_bulk(
                &db,
                &[
                    test_event("all-1", "all-b", 1.0),
                    test_event("all-2", "all-b", 3.0),
                    test_event("all-3", "all-a", 2.0),
                ]
            )
            .await
        );
        let all = load_all_topics_with_events(&db).await.expect("read");
        let shape: Vec<(&str, Vec<&str>)> = all
            .iter()
            .map(|(h, evs)| (h.id.as_str(), evs.iter().map(|e| e.id.as_str()).collect()))
            .collect();
        assert_eq!(
            shape,
            [("all-a", vec!["all-3"]), ("all-b", vec!["all-2", "all-1"])]
        );
    }
}
