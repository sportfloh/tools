//! One row of the topic list (log, rename, reorder, delete).

use crate::context::{DetailEvents, Editing, Nav, PendingDelete, TopicList, ctx};
use crate::db::{self, get_db};
use crate::import::other_topic_names;
use crate::logging::{record_event, show_logged_toast};
use crate::model::{Counts, EventRow, TopicHeader};
use crate::toasts::Toasts;
use crate::topics::{Direction, move_item, validate_topic_name};
use leptos::prelude::*;
use leptos::task::spawn_local;

/// The counts line of a topic row.
fn counts_summary(c: Counts) -> String {
    format!(
        "{} today · {} wk · {} mo · {} total",
        c.today, c.week, c.month, c.total
    )
}

#[component]
pub fn TopicCard(topic_signal: RwSignal<TopicHeader>) -> impl IntoView {
    let topic_list = ctx::<TopicList>();
    let editing = ctx::<Editing>().0;
    let nav = ctx::<Nav>();
    let toasts = ctx::<Toasts>();
    let detail_events = ctx::<DetailEvents>();
    let pending_delete = ctx::<PendingDelete>().0;
    // A card's topic never changes: <For> is keyed by id.
    let id = StoredValue::new(topic_signal.with_untracked(|h| h.id.clone()));
    let is_pending_delete = move || id.with_value(|id| pending_delete.is(id));

    // Draft name while renaming inline (edit mode only).
    let renaming: RwSignal<Option<String>> = RwSignal::new(None);
    let rename_input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = rename_input.get() {
            let _ = input.focus();
            input.select();
        }
    });
    let commit_rename = move || {
        let Some(draft) = renaming.get_untracked() else {
            return;
        };
        renaming.set(None);
        let current = topic_signal.with_untracked(|h| h.name.clone());
        let others = id.with_value(|id| other_topic_names(topic_list, id));
        match validate_topic_name(&draft, &others) {
            Ok(name) if name == current => {}
            Ok(name) => {
                topic_signal.update(|h| h.name = name.clone());
                if let Some(db) = get_db() {
                    let header = topic_signal.get_untracked();
                    spawn_local(async move {
                        let saved = db::save_topic_header(&db, &header).await;
                        toasts.unless_saved(saved, "Rename not saved");
                    });
                }
                toasts.show(format!("Renamed to “{name}” – update ?add= shortcuts"));
            }
            Err(e) => toasts.show(e.message()),
        }
    };

    let add_event = move |_| {
        if editing.get_untracked() {
            // Edit mode never logs: a tap cancels a pending delete or renames.
            if pending_delete.any() {
                pending_delete.clear();
            } else {
                renaming.set(Some(topic_signal.with_untracked(|h| h.name.clone())));
            }
            return;
        }
        let Some(db) = get_db() else { return };
        let row = EventRow::now(id.get_value());
        spawn_local(async move {
            record_event(
                &db,
                row,
                topic_signal,
                |row| show_logged_toast(toasts, topic_signal, row, |_| {}),
                |row| detail_events.show_enriched(nav, row),
            )
            .await;
        });
    };

    // "−" only arms the delete; the revealed "Delete" button performs it.
    let arm_delete = move |ev: leptos::ev::MouseEvent| {
        ev.stop_propagation();
        id.with_value(|id| pending_delete.toggle(id));
    };

    let delete_topic = move |ev: leptos::ev::MouseEvent| {
        ev.stop_propagation();
        pending_delete.clear();
        let id = id.get_value();
        topic_list.update(|rows| rows.retain(|s| s.with_untracked(|h| h.id != id)));
        if let Some(db) = get_db() {
            spawn_local(async move {
                let deleted = db::delete_topic(&db, &id).await;
                toasts.unless_saved(deleted, "Topic not deleted – reload to see it again");
            });
        }
    };

    // ▲/▼ in edit mode: swap with the neighbour, then persist every position
    // so legacy records (all position 0) get a stable order too.
    let move_topic = move |dir: Direction| {
        let mut moved = false;
        topic_list.update(|rows| {
            let idx =
                id.with_value(|id| rows.iter().position(|s| s.with_untracked(|h| &h.id == id)));
            if let Some(idx) = idx {
                moved = move_item(rows, idx, dir);
            }
        });
        if !moved {
            return;
        }
        let headers: Vec<TopicHeader> = topic_list.with_untracked(|rows| {
            rows.iter()
                .enumerate()
                .map(|(i, s)| {
                    let i = i as u32;
                    if s.with_untracked(|h| h.position != i) {
                        s.update(|h| h.position = i);
                    }
                    s.get_untracked()
                })
                .collect()
        });
        if let Some(db) = get_db() {
            spawn_local(async move {
                let saved = db::save_topic_headers(&db, &headers).await;
                toasts.unless_saved(saved, "New order not saved");
            });
        }
    };
    let is_at = move |first: bool| {
        topic_list.with(|rows| {
            let end = if first { rows.first() } else { rows.last() };
            end.is_some_and(|s| id.with_value(|id| s.with_untracked(|h| &h.id == id)))
        })
    };

    let go_detail = move |ev: leptos::ev::MouseEvent| {
        ev.stop_propagation();
        nav.open_topic(id.get_value());
    };

    let topic_name = Memo::new(move |_| topic_signal.with(|h| h.name.clone()));
    let counts = Memo::new(move |_| topic_signal.with(TopicHeader::counts));

    view! {
        <div class="topic-row">
            <Show when=move || editing.get()>
                <button
                    class="btn-delete-topic"
                    type="button"
                    on:click=arm_delete
                    title="Delete topic"
                    aria-label=move || format!("Delete topic {}", topic_name.get())
                >
                    "−"
                </button>
            </Show>
            <Show
                when=move || editing.get() && renaming.with(Option::is_some)
                fallback=move || view! {
                    <button
                        class="topic-row-main"
                        type="button"
                        on:click=add_event
                        aria-label=move || {
                            let verb = if editing.get() { "Rename" } else { "Log event for" };
                            format!("{verb} {}", topic_name.get())
                        }
                    >
                        <span class="topic-row-name">{topic_name}</span>
                        <span class="topic-row-counts">{move || counts_summary(counts.get())}</span>
                    </button>
                }
            >
                <input
                    class="topic-input topic-rename-input"
                    type="text"
                    node_ref=rename_input
                    aria-label="Topic name"
                    prop:value=move || renaming.get().unwrap_or_default()
                    on:input=move |e| renaming.set(Some(event_target_value(&e)))
                    on:keydown=move |e: leptos::ev::KeyboardEvent| match e.key().as_str() {
                        "Enter" => commit_rename(),
                        "Escape" => renaming.set(None),
                        _ => {}
                    }
                    on:blur=move |_| commit_rename()
                />
            </Show>
            <Show
                when=is_pending_delete
                fallback=move || if editing.get() {
                    view! {
                        <div class="reorder-buttons">
                            <button
                                class="btn-reorder"
                                type="button"
                                disabled=move || is_at(true)
                                on:click=move |_| move_topic(Direction::Up)
                                aria-label=move || format!("Move {} up", topic_name.get())
                            >
                                "▲"
                            </button>
                            <button
                                class="btn-reorder"
                                type="button"
                                disabled=move || is_at(false)
                                on:click=move |_| move_topic(Direction::Down)
                                aria-label=move || format!("Move {} down", topic_name.get())
                            >
                                "▼"
                            </button>
                        </div>
                    }
                    .into_any()
                } else {
                    view! {
                        <button
                            class="btn-detail"
                            type="button"
                            on:click=go_detail
                            title="Details"
                            aria-label=move || format!("Details for {}", topic_name.get())
                        >
                            "›"
                        </button>
                    }
                    .into_any()
                }
            >
                <button
                    class="btn-confirm-delete"
                    type="button"
                    on:click=delete_topic
                    aria-label=move || format!("Confirm deleting {}", topic_name.get())
                >
                    "Delete"
                </button>
            </Show>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_summary_lists_every_period() {
        let c = Counts {
            today: 1,
            week: 2,
            month: 3,
            total: 40,
        };
        assert_eq!(counts_summary(c), "1 today · 2 wk · 3 mo · 40 total");
    }
}
