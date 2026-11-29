//! The topic detail screen: stats, the event list, export, manual add.

use crate::backup::export_topic;
use crate::context::{Armed, DetailEvents, Nav, TopicList, ctx, find_topic};
use crate::db::{self, get_db};
use crate::gestures::{RowSwipe, row_swipe, swipe_back};
use crate::header::NavHeader;
use crate::logging::{record_event, show_logged_toast};
use crate::model::{EventRow, TopicHeader, event_row_counts};
use crate::stats::StatsCard;
use crate::time::{
    INVALID_DATE, format_timestamp, now_local_datetime_str, parse_local_datetime, time_boundaries,
};
use crate::toasts::Toasts;
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Events shown at first and added per "Load more".
const PAGE_SIZE: usize = 50;

/// The topic open in the detail screen, if it still exists.
type CurrentTopic = Memo<Option<RwSignal<TopicHeader>>>;

#[component]
pub fn TopicDetail() -> impl IntoView {
    let topic_list = ctx::<TopicList>();
    let nav = ctx::<Nav>();
    let DetailEvents {
        page: events,
        all: all_evs,
    } = ctx::<DetailEvents>();

    let show_add_modal = RwSignal::new(false);
    let swiped = Armed::new();
    let loading = RwSignal::new(false);
    let page_end = RwSignal::new(PAGE_SIZE);

    let current_header: CurrentTopic = Memo::new(move |_| {
        let id = nav.topic_id.get();
        topic_list.with(|rows| find_topic(rows, &id))
    });
    let topic_name = Memo::new(move |_| {
        current_header
            .get()
            .map(|sig| sig.with(|h| h.name.clone()))
            .unwrap_or_default()
    });

    // Load events from IDB whenever the viewed topic changes.
    Effect::new(move |_| {
        let topic_id = nav.topic_id.get();
        if topic_id.is_empty() {
            return;
        }
        let Some(db) = get_db() else { return };
        events.set(Vec::new());
        all_evs.set(Vec::new());
        page_end.set(PAGE_SIZE);
        loading.set(true);
        spawn_local(async move {
            let loaded = db::load_events_for_topic(&db, &topic_id).await;
            let page = loaded[..PAGE_SIZE.min(loaded.len())].to_vec();
            all_evs.set(loaded);
            events.set(page);
            loading.set(false);
        });
    });

    let load_more = move |_: leptos::ev::MouseEvent| {
        let next = page_end.get() + PAGE_SIZE;
        let slice = all_evs.with_untracked(|v| v[..next.min(v.len())].to_vec());
        events.set(slice);
        page_end.set(next);
    };
    let has_more = move || all_evs.with(|v| page_end.get() < v.len());

    let do_export = move |_: leptos::ev::MouseEvent| {
        let name = topic_name.get_untracked();
        all_evs.with_untracked(|v| export_topic(&name, v));
    };

    let (on_touch_start, on_touch_end) = swipe_back(move || nav.back_from_topic());

    view! {
        <div class="detail-wrapper" on:touchstart=on_touch_start on:touchend=on_touch_end>
            <NavHeader title=move || topic_name.get() on_back=move || nav.back_from_topic()>
                <button class="header-btn header-btn-right" type="button" on:click=do_export title="Export to .txt" aria-label="Export topic as text file">"↓"</button>
                <button class="header-btn header-btn-right" type="button" on:click=move |_| show_add_modal.set(true) title="Log event manually" aria-label="Log event manually">"+"</button>
            </NavHeader>
            <main class="app-main app-main--detail">
                <Show when=move || all_evs.with(|v| !v.is_empty())>
                    <StatsCard events=all_evs />
                </Show>
                <div class="event-card">
                    <Show when=move || loading.get()>
                        <div class="loading-indicator">"Loading…"</div>
                    </Show>
                    <ul class="event-list" on:click=move |_| swiped.clear()>
                        <Show when=move || !loading.get() && events.with(Vec::is_empty)>
                            <li class="event-empty">"No events yet — tap the topic row to log one."</li>
                        </Show>
                        <For
                            each=move || events.get()
                            // Timestamp and note are part of the key so an edited row re-renders.
                            key=|ev| format!("{}|{}|{}", ev.id, ev.timestamp_ms, ev.note.as_deref().unwrap_or(""))
                            children=move |ev| view! { <EventListItem ev=ev swiped=swiped current_header=current_header /> }
                        />
                    </ul>
                    <Show when=has_more>
                        <button class="btn-load-more" on:click=load_more>
                            "Load more"
                        </button>
                    </Show>
                </div>
            </main>
            <Show when=move || show_add_modal.get()>
                <ManualAddSheet current_header=current_header on_close=move || show_add_modal.set(false) />
            </Show>
        </div>
    }
}

/// One event in the list: tap to open, swipe left to reveal Delete.
#[component]
fn EventListItem(ev: EventRow, swiped: Armed, current_header: CurrentTopic) -> impl IntoView {
    let nav = ctx::<Nav>();
    let detail = ctx::<DetailEvents>();
    let toasts = ctx::<Toasts>();
    let eid = StoredValue::new(ev.id.clone());
    let swipe_start_x = StoredValue::new(0.0f64);
    let is_swiped = move || eid.with_value(|id| swiped.is(id));

    let on_touch_start = move |te: web_sys::TouchEvent| {
        if let Some(t) = te.touches().get(0) {
            swipe_start_x.set_value(t.client_x() as f64);
        }
    };
    let on_touch_end = move |te: web_sys::TouchEvent| {
        if let Some(t) = te.changed_touches().get(0) {
            match row_swipe(t.client_x() as f64 - swipe_start_x.get_value()) {
                RowSwipe::Reveal => swiped.arm(eid.get_value()),
                RowSwipe::Hide => eid.with_value(|id| swiped.disarm(id)),
                RowSwipe::Nothing => {}
            }
        }
    };

    // Optimistic: drop the row at once, then delete it and store the counts
    // recomputed from what is left.
    let delete_event = move |me: leptos::ev::MouseEvent| {
        me.stop_propagation();
        let id = eid.get_value();
        detail.remove(&id);
        swiped.clear();
        if let Some(db) = get_db() {
            spawn_local(async move {
                if !db::delete_event(&db, &id).await {
                    toasts.unless_saved(false, "Event not deleted – reload to see it again");
                    return;
                }
                if let Some(sig) = current_header.get_untracked() {
                    let counts = detail
                        .all
                        .with_untracked(|v| event_row_counts(v, time_boundaries()));
                    sig.update(|h| h.set_counts(counts));
                    db::save_topic_header(&db, &sig.get_untracked()).await;
                }
            });
        }
    };

    // Look the row up at click time: <For> is keyed by id, so a row later
    // enriched with GPS does not re-run this component.
    let open_event_detail = move |me: leptos::ev::MouseEvent| {
        me.stop_propagation();
        if !is_swiped() {
            let current = eid.with_value(|id| {
                detail
                    .page
                    .with_untracked(|v| v.iter().find(|e| &e.id == id).cloned())
            });
            nav.open_event(current);
        }
    };

    view! {
        <li class="event-item" class:swiped=is_swiped on:touchstart=on_touch_start on:touchend=on_touch_end>
            <button class="event-item-content" type="button" on:click=open_event_detail>
                <span class="event-icon" aria-hidden="true">"🕐"</span>
                <span class="event-text">
                    <span class="event-time">{format_timestamp(&ev.timestamp)}</span>
                    {ev.note.map(|n| view! { <span class="event-note">{n}</span> })}
                </span>
            </button>
            <button
                class="btn-delete-swipe"
                on:click=delete_event
                on:touchend=|te: web_sys::TouchEvent| te.stop_propagation()
            >
                "Delete"
            </button>
        </li>
    }
}

/// A new event for `topic_id` at the `datetime-local` value `value`, or
/// the message to show if the value is not a date.
fn manual_add_row(value: &str, topic_id: String) -> Result<EventRow, &'static str> {
    parse_local_datetime(value)
        .map(|d| EventRow::at(topic_id, &d))
        .ok_or(INVALID_DATE)
}

/// Bottom sheet to log an event at a chosen time (defaults to now).
#[component]
fn ManualAddSheet(
    current_header: CurrentTopic,
    on_close: impl Fn() + Copy + 'static,
) -> impl IntoView {
    let nav = ctx::<Nav>();
    let toasts = ctx::<Toasts>();
    let detail = ctx::<DetailEvents>();
    // Created with the sheet, so every opening starts at the current time.
    let value = RwSignal::new(now_local_datetime_str());

    let add = move |_: leptos::ev::MouseEvent| {
        let row = match manual_add_row(&value.get(), nav.topic_id.get_untracked()) {
            Ok(row) => row,
            Err(message) => {
                // Keep the sheet open so the time can be corrected.
                toasts.show(message);
                return;
            }
        };
        if let Some(db) = get_db()
            && let Some(sig) = current_header.get_untracked()
        {
            spawn_local(async move {
                record_event(
                    &db,
                    row,
                    sig,
                    |row| {
                        detail.insert(row);
                        show_logged_toast(toasts, sig, row, move |id| detail.remove(id));
                    },
                    |row| detail.show_enriched(nav, row),
                )
                .await;
            });
        }
        on_close();
    };

    view! {
        <div class="modal-backdrop" on:click=move |_| on_close()>
            <div class="modal-sheet" on:click=|ev: leptos::ev::MouseEvent| ev.stop_propagation()>
                <p class="modal-title">"Log event"</p>
                <input
                    type="datetime-local"
                    step="1"
                    class="modal-datetime-input"
                    prop:value=move || value.get()
                    on:input=move |e| value.set(event_target_value(&e))
                />
                <div class="modal-actions">
                    <button class="modal-btn modal-btn-cancel" on:click=move |_| on_close()>"Cancel"</button>
                    <button class="modal-btn modal-btn-add" on:click=add>"Add"</button>
                </div>
            </div>
        </div>
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::*;
    use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
    wasm_bindgen_test_configure!(run_in_browser);

    /// Manual add reports an unparsable time like the event editor does,
    /// instead of closing the sheet without a word.
    #[wasm_bindgen_test]
    fn manual_add_rejects_invalid_date_with_a_message() {
        assert_eq!(
            manual_add_row("", "t1".into()).map(|_| ()),
            Err("Invalid date")
        );
        let row = manual_add_row("2026-11-20T09:30", "t1".into()).expect("valid time");
        assert_eq!(row.topic_id, "t1");
    }
}
