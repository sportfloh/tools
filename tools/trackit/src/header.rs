//! Screen headers: the overview's (edit, backup, add topic) and the
//! "‹ Back" header of the two pushed screens.

use crate::backup::{export_all, parse_bulk_import, parse_import_line};
use crate::context::{AppOwner, Editing, TopicList, ctx};
use crate::db::{self, get_db};
use crate::files::{picked_file, read_text};
use crate::import::{
    import_backup, import_into_topic, import_message, next_position, other_topic_names,
};
use crate::model::{EventRow, TopicHeader};
use crate::time::new_id;
use crate::toasts::Toasts;
use crate::topics::{NameError, validate_topic_name};
use leptos::prelude::*;
use leptos::task::spawn_local;

/// Header of a pushed screen: "‹ Back", the title, and `children` on the
/// right (an empty slot of button width without them, to keep the title
/// centred).
#[component]
pub(crate) fn NavHeader(
    #[prop(into)] title: TextProp,
    on_back: impl Fn() + 'static,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <header class="app-header">
            <div class="header-bar">
                <button class="header-btn header-btn-back" on:click=move |_| on_back()>"‹ Back"</button>
                <h1>{move || title.get()}</h1>
                {match children {
                    Some(right) => view! { <div class="header-right">{right()}</div> }.into_any(),
                    None => view! { <div class="header-btn"></div> }.into_any(),
                }}
            </div>
        </header>
    }
}

/// The overview's header: Edit/Done, backup export/import, text import and
/// the add-topic form.
#[component]
pub(crate) fn OverviewHeader() -> impl IntoView {
    let topic_list = ctx::<TopicList>();
    let editing = ctx::<Editing>().0;
    let adding = RwSignal::new(false);
    let new_name = RwSignal::new(String::new());

    let toggle_adding = move |_| {
        let now_adding = !adding.get();
        adding.set(now_adding);
        if !now_adding {
            new_name.set(String::new());
        }
    };
    let on_added = move || {
        new_name.set(String::new());
        adding.set(false);
    };

    view! {
        <header class="app-header">
            <div class="header-bar">
                <Show
                    when=move || !topic_list.with(Vec::is_empty)
                    fallback=|| view! { <div class="header-btn header-btn-left"></div> }
                >
                    <button
                        class="header-btn header-btn-left"
                        on:click=move |_| editing.update(|e| *e = !*e)
                    >
                        {move || if editing.get() { "Done" } else { "Edit" }}
                    </button>
                </Show>
                <h1>"trackit"</h1>
                <div class="header-right">
                    <BackupButtons />
                    <button
                        class="header-btn header-btn-right"
                        type="button"
                        aria-label=move || if adding.get() { "Cancel adding topic" } else { "Add topic" }
                        on:click=toggle_adding
                    >
                        {move || if adding.get() { "Cancel" } else { "+" }}
                    </button>
                </div>
            </div>
            <Show when=move || adding.get()>
                <AddTopicBar name=new_name on_added=on_added />
            </Show>
        </header>
    }
}

/// Export all (JSON), import a backup (JSON), import one topic (.txt).
#[component]
fn BackupButtons() -> impl IntoView {
    let topic_list = ctx::<TopicList>();
    let owner = ctx::<AppOwner>();
    let toasts = ctx::<Toasts>();

    let on_export_all = move |_: leptos::ev::MouseEvent| {
        spawn_local(async move {
            let Some(db) = get_db() else { return };
            if let Some(all) = db::load_all_topics_with_events(&db).await {
                export_all(&all);
            }
        });
    };

    let on_import_json = move |ev: leptos::ev::Event| {
        let Some(file) = picked_file(&ev) else { return };
        spawn_local(async move {
            let Some(text) = read_text(&file).await else {
                return;
            };
            let Some(bulk) = parse_bulk_import(&text) else {
                toasts.show("Not a trackit backup");
                return;
            };
            let Some(db) = get_db() else { return };
            toasts.show(import_backup(&db, topic_list, owner, bulk).await);
        });
    };

    // A `<name>.txt` export goes into the topic `<name>`.
    let on_import_txt = move |ev: leptos::ev::Event| {
        let Some(file) = picked_file(&ev) else { return };
        spawn_local(async move {
            let Some(text) = read_text(&file).await else {
                return;
            };
            let file_name = file.name();
            let topic_name = file_name
                .strip_suffix(".txt")
                .unwrap_or(&file_name)
                .to_string();
            let rows: Vec<EventRow> = text.lines().filter_map(parse_import_line).collect();
            let Some(db) = get_db() else { return };
            let scope = format!("into {topic_name}");
            match import_into_topic(&db, topic_list, owner, topic_name, rows).await {
                Some(outcome) => toasts.show(import_message(&scope, outcome)),
                None => toasts.show("Import failed"),
            }
        });
    };

    view! {
        <button
            class="header-btn"
            type="button"
            title="Export all topics (JSON)"
            aria-label="Export all topics as JSON backup"
            on:click=on_export_all
        >
            "⬇"
        </button>
        <label class="header-btn header-btn-import" title="Import all topics (JSON)">
            "⬆"
            <input type="file" accept=".json" class="visually-hidden" aria-label="Import JSON backup" on:change=on_import_json />
        </label>
        <label class="header-btn header-btn-import" title="Import topic from .txt">
            "↑"
            <input type="file" accept=".txt" class="visually-hidden" aria-label="Import topic from text file" on:change=on_import_txt />
        </label>
    }
}

/// The "New topic…" form under the overview header.
#[component]
fn AddTopicBar(name: RwSignal<String>, on_added: impl Fn() + 'static) -> impl IntoView {
    let topic_list = ctx::<TopicList>();
    let owner = ctx::<AppOwner>();
    let toasts = ctx::<Toasts>();

    let add_topic = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = match validate_topic_name(&name.get(), &other_topic_names(topic_list, "")) {
            Ok(name) => name,
            Err(NameError::Empty) => return,
            Err(e) => {
                toasts.show(e.message());
                return;
            }
        };
        let header = TopicHeader {
            position: next_position(topic_list),
            ..TopicHeader::new(new_id(), name)
        };
        if let Some(db) = get_db() {
            let h2 = header.clone();
            spawn_local(async move {
                toasts.unless_saved(db::save_topic_header(&db, &h2).await, "Topic not saved");
            });
        }
        let sig = owner.topic_signal(header);
        topic_list.update(|rows| rows.push(sig));
        on_added();
    };

    view! {
        <form class="add-topic-bar" on:submit=add_topic>
            <input
                class="topic-input"
                type="text"
                placeholder="New topic…"
                prop:value=name
                on:input=move |e| name.set(event_target_value(&e))
            />
            <button class="btn btn-add" type="submit">"Add"</button>
        </form>
    }
}
