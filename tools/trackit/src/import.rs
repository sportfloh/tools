//! Importing events into topics (plain-text file or JSON backup) and the
//! summary shown afterwards.

use crate::backup::{BulkExport, merge_new_events};
use crate::context::{AppOwner, TopicList};
use crate::db;
use crate::model::{Bounds, Counts, EventRow, TopicHeader, event_row_counts};
use crate::text::count_noun;
use crate::time::{new_id, time_boundaries};
use crate::topics;
use leptos::prelude::*;
use rexie::Rexie;

/// Snapshot of every header in the list.
fn headers_of(topic_list: TopicList) -> Vec<TopicHeader> {
    topic_list.with_untracked(|rows| rows.iter().map(|s| s.get_untracked()).collect())
}

/// Names of all topics except the one with id `except` (pass "" for none).
pub(crate) fn other_topic_names(topic_list: TopicList, except: &str) -> Vec<String> {
    topics::other_names(&headers_of(topic_list), except)
}

/// Position for a newly created topic: after all existing ones.
pub(crate) fn next_position(topic_list: TopicList) -> u32 {
    topics::next_position(&headers_of(topic_list))
}

// ─── Import into one topic ────────────────────────────────────────────────────

/// What importing one topic's events did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ImportOutcome {
    pub added: usize,
    pub duplicates: usize,
}

impl std::ops::Add for ImportOutcome {
    type Output = ImportOutcome;
    fn add(self, o: ImportOutcome) -> ImportOutcome {
        ImportOutcome {
            added: self.added + o.added,
            duplicates: self.duplicates + o.duplicates,
        }
    }
}

/// What an import into topic `topic_id` writes: the events not stored yet,
/// re-keyed to the topic with fresh ids, and the topic's counts afterwards.
#[derive(Debug, PartialEq)]
pub(crate) struct ImportPlan {
    pub rows: Vec<EventRow>,
    pub duplicates: usize,
    pub counts: Counts,
}

/// Plan merging `incoming` into a topic that already holds `existing`.
/// Duplicates (same timestamp) are dropped; `fresh_id` names the new rows.
pub(crate) fn plan_import(
    topic_id: &str,
    existing: Vec<EventRow>,
    incoming: Vec<EventRow>,
    b: Bounds,
    mut fresh_id: impl FnMut() -> String,
) -> ImportPlan {
    let (mut rows, duplicates) = merge_new_events(&existing, incoming);
    for row in &mut rows {
        row.id = fresh_id();
        row.topic_id = topic_id.to_string();
    }
    let mut all = existing;
    all.extend(rows.iter().cloned());
    ImportPlan {
        counts: event_row_counts(&all, b),
        rows,
        duplicates,
    }
}

/// Merge `incoming` into the topic called `name`, creating the topic if it
/// does not exist. Events already stored (same timestamp) are skipped; the
/// new ones are written in a single transaction, after which the topic's
/// counts are updated. `None` if a write failed (events or header).
pub(crate) async fn import_into_topic(
    db: &Rexie,
    topic_list: TopicList,
    owner: AppOwner,
    name: String,
    incoming: Vec<EventRow>,
) -> Option<ImportOutcome> {
    let existing_sig = topics::index_of_name(&headers_of(topic_list), &name)
        .and_then(|i| topic_list.with_untracked(|rows| rows.get(i).copied()));
    let (topic_id, existing) = match existing_sig {
        Some(sig) => {
            let id = sig.with_untracked(|h| h.id.clone());
            let events = db::load_events_for_topic(db, &id).await;
            (id, events)
        }
        None => (new_id(), Vec::new()),
    };

    let plan = plan_import(&topic_id, existing, incoming, time_boundaries(), new_id);
    if !db::add_events_bulk(db, &plan.rows).await {
        return None;
    }

    match existing_sig {
        Some(sig) => {
            sig.update(|h| h.set_counts(plan.counts));
            if !db::save_topic_header(db, &sig.get_untracked()).await {
                return None;
            }
        }
        None => {
            let mut header = TopicHeader {
                position: next_position(topic_list),
                ..TopicHeader::new(topic_id, name)
            };
            header.set_counts(plan.counts);
            // Without its stored header the new topic would vanish on reload.
            if !db::save_topic_header(db, &header).await {
                return None;
            }
            let sig = owner.topic_signal(header);
            topic_list.update(|rows| rows.push(sig));
        }
    }
    Some(ImportOutcome {
        added: plan.rows.len(),
        duplicates: plan.duplicates,
    })
}

/// Import every topic of a JSON backup and return the toast text.
pub(crate) async fn import_backup(
    db: &Rexie,
    topic_list: TopicList,
    owner: AppOwner,
    bulk: BulkExport,
) -> String {
    let topics = bulk.topics.len();
    let mut total = ImportOutcome::default();
    let mut failed = false;
    for topic in bulk.topics {
        match import_into_topic(db, topic_list, owner, topic.name, topic.events).await {
            Some(outcome) => total = total + outcome,
            None => failed = true,
        }
    }
    backup_import_message(topics, total, failed)
}

// ─── Summary text ─────────────────────────────────────────────────────────────

/// Toast text after an import, e.g.
/// "Imported 120 events into Running (15 duplicates skipped)".
pub(crate) fn import_message(scope: &str, o: ImportOutcome) -> String {
    let mut msg = format!("Imported {} {scope}", count_noun(o.added, "event"));
    if o.duplicates > 0 {
        msg.push_str(&format!(
            " ({} skipped)",
            count_noun(o.duplicates, "duplicate")
        ));
    }
    msg
}

/// Toast text after importing a backup of `topics` topics.
fn backup_import_message(topics: usize, total: ImportOutcome, failed: bool) -> String {
    let scope = format!("from {}", count_noun(topics, "topic"));
    let mut msg = import_message(&scope, total);
    if failed {
        msg.push_str(" – some topics failed");
    }
    msg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DAY_MS;

    const NOW: f64 = 1_700_046_000_000.0;

    fn bounds() -> Bounds {
        Bounds {
            now: NOW,
            today_start: NOW - DAY_MS / 2.0,
            today_end: NOW + DAY_MS / 2.0,
            month_start: NOW - 14.0 * DAY_MS,
            week_start: NOW - 7.0 * DAY_MS,
        }
    }

    fn ev(ts: &str, ms: f64) -> EventRow {
        EventRow {
            id: format!("old-{ts}"),
            timestamp: ts.into(),
            timestamp_ms: ms,
            ..Default::default()
        }
    }

    #[test]
    fn plan_import_rekeys_new_rows_and_counts_all() {
        let existing = vec![ev("a", NOW)];
        let incoming = vec![ev("a", NOW), ev("b", NOW - 2.0 * DAY_MS)];
        let mut n = 0;
        let plan = plan_import("t1", existing, incoming, bounds(), || {
            n += 1;
            format!("new-{n}")
        });
        assert_eq!(plan.duplicates, 1);
        assert_eq!(plan.rows.len(), 1);
        assert_eq!(
            (plan.rows[0].id.as_str(), plan.rows[0].topic_id.as_str()),
            ("new-1", "t1")
        );
        assert_eq!(
            plan.counts,
            Counts {
                today: 1,
                week: 2,
                month: 2,
                total: 2
            }
        );
    }

    #[test]
    fn backup_message_notes_failures() {
        let o = ImportOutcome {
            added: 3,
            duplicates: 0,
        };
        assert_eq!(
            backup_import_message(2, o, false),
            "Imported 3 events from 2 topics"
        );
        assert_eq!(
            backup_import_message(1, o, true),
            "Imported 3 events from 1 topic – some topics failed"
        );
    }

    #[test]
    fn import_message_with_duplicates() {
        let o = ImportOutcome {
            added: 120,
            duplicates: 15,
        };
        assert_eq!(
            import_message("into Running", o),
            "Imported 120 events into Running (15 duplicates skipped)"
        );
    }

    #[test]
    fn import_message_singular() {
        let o = ImportOutcome {
            added: 1,
            duplicates: 1,
        };
        assert_eq!(
            import_message("into Yoga", o),
            "Imported 1 event into Yoga (1 duplicate skipped)"
        );
    }

    #[test]
    fn import_message_without_duplicates() {
        let o = ImportOutcome {
            added: 2,
            duplicates: 0,
        };
        assert_eq!(
            import_message("from 2 topics", o),
            "Imported 2 events from 2 topics"
        );
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use crate::db::open_db;
    use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
    wasm_bindgen_test_configure!(run_in_browser);

    /// Importing "running.txt" adds to the existing topic "Running" instead
    /// of creating a second topic that differs only in case.
    #[wasm_bindgen_test]
    async fn import_matches_topic_name_ignoring_case() {
        let db = open_db().await.unwrap();
        let app = Owner::new();
        let (topic_list, running, app_owner) = app.with(|| {
            let header = TopicHeader::new(new_id(), "Running".into());
            let running = RwSignal::new(header);
            let list: TopicList = RwSignal::new(vec![running]);
            (list, running, AppOwner::new(app.clone()))
        });
        db::save_topic_header(&db, &running.get_untracked()).await;

        let row = EventRow::now(String::new());
        let outcome = import_into_topic(&db, topic_list, app_owner, "running".into(), vec![row])
            .await
            .expect("import writes");

        assert_eq!(outcome.added, 1);
        assert_eq!(topic_list.with_untracked(Vec::len), 1, "no second topic");
        assert_eq!(running.get_untracked().count_total, 1);
    }
}
