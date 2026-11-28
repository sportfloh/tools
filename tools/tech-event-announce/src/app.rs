//! The form (date, topic, description, settings) and the four output cards.

use crate::browser::{share_supported, share_text, write_clipboard};
use crate::date::{date_warning, next_saturday_str};
use crate::mailto::mailto_url;
use crate::mastodon::{MASTODON_LIMIT, mastodon_char_count};
use crate::storage::persisted;
use crate::templates::{self, DEFAULT_SIGNATURE, DEFAULT_TIME, Settings};
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen_futures::spawn_local;

// localStorage keys for the draft (the date is not stored: it always
// defaults to the next Saturday, so a stale date cannot come back).
const KEY_TOPIC: &str = "tea.topic";
const KEY_DESCR: &str = "tea.descr";
const KEY_TIME: &str = "tea.time";
const KEY_SIGNATURE: &str = "tea.signature";

/// How long "Kopiert!" / "Fehler" stays on a copy button.
const COPY_FEEDBACK: Duration = Duration::from_millis(1500);

/// The form fields, trimmed.
#[derive(Clone, PartialEq)]
struct Draft {
    date: String,
    topic: String,
    descr: String,
}

impl Draft {
    fn is_complete(&self) -> bool {
        !self.date.is_empty() && !self.topic.is_empty() && !self.descr.is_empty()
    }
}

#[component]
pub fn App() -> impl IntoView {
    // Date is stored and displayed directly as DD.MM.YYYY — no conversion layer.
    let date = RwSignal::new(next_saturday_str());
    let topic = persisted(KEY_TOPIC);
    let descr = persisted(KEY_DESCR);
    // Settings as typed (persisted); an emptied field falls back to the default.
    let time_input = persisted(KEY_TIME);
    let signature_input = persisted(KEY_SIGNATURE);
    let settings =
        Memo::new(move |_| Settings::from_inputs(&time_input.get(), &signature_input.get()));
    let clear_draft = move |_| {
        topic.set(String::new());
        descr.set(String::new());
    };

    let draft = Memo::new(move |_| Draft {
        date: date.get().trim().to_string(),
        topic: topic.get().trim().to_string(),
        descr: descr.get().trim().to_string(),
    });
    let text = move |render: fn(&Draft, &Settings) -> String| {
        Memo::new(move |_| draft.with(|d| settings.with(|s| render(d, s))))
    };
    let chat_text = text(|d, s| templates::chat(&d.date, &d.topic, &d.descr, s));
    let email_subj = text(|d, s| templates::email_subject(&d.date, &d.topic, s));
    let email_body = text(|d, s| templates::email_body(&d.date, &d.topic, &d.descr, s));
    let mastodon_text = text(|d, s| templates::mastodon(&d.date, &d.topic, &d.descr, s));
    let mail_href = Memo::new(move |_| mailto_url(&email_subj.get(), &email_body.get()));
    let inputs_complete = Memo::new(move |_| draft.with(Draft::is_complete));

    view! {
        <div class="app">
            <header class="app-header">
                <div class="header-bar">
                    <h1>"Tech-Event Announce"</h1>
                </div>
            </header>
            <main class="app-main">
                // ── Left column: inputs ──────────────────────────────────────
                <section class="form-card">
                    <TextField id="inp-date" label="Datum" placeholder="dd.mm.yyyy" value=date described_by="date-hint">
                        <p id="date-hint" class="form-hint" aria-live="polite">
                            {move || date_warning(&date.get())}
                        </p>
                    </TextField>
                    <TextField id="inp-topic" label="Thema" placeholder="z. B. Rust im Alltag" value=topic />
                    <div class="form-field">
                        <label class="form-label" for="inp-descr">"Beschreibung"</label>
                        <textarea
                            id="inp-descr"
                            class="form-textarea"
                            placeholder="Kurze Beschreibung des Themas…"
                            prop:value=descr
                            on:input=move |ev| descr.set(event_target_value(&ev))
                        />
                    </div>
                    <details class="settings">
                        <summary>"Einstellungen"</summary>
                        <TextField id="inp-time" label="Uhrzeit" placeholder=DEFAULT_TIME value=time_input />
                        <TextField id="inp-signature" label="Signatur (E-Mail)" placeholder=DEFAULT_SIGNATURE value=signature_input />
                    </details>
                    <div class="form-actions">
                        <button
                            class="btn-clear"
                            type="button"
                            on:click=clear_draft
                            disabled=move || topic.with(String::is_empty) && descr.with(String::is_empty)
                        >
                            "Leeren"
                        </button>
                    </div>
                </section>

                // ── Right column: outputs ────────────────────────────────────
                <div class="outputs-col">
                    <OutputCard title="Chat" text=chat_text enabled=inputs_complete shareable=true/>
                    <OutputCard title="E-Mail-Betreff" text=email_subj enabled=inputs_complete/>
                    <OutputCard
                        title="E-Mail-Text"
                        text=email_body
                        enabled=inputs_complete
                        mail_href=mail_href
                    />
                    <OutputCard
                        title="Mastodon"
                        text=mastodon_text
                        enabled=inputs_complete
                        counter=(MASTODON_LIMIT, mastodon_char_count)
                        shareable=true
                    />
                </div>
            </main>
        </div>
    }
}

/// A labelled one-line text input bound to `value`; `children` (e.g. a hint
/// paragraph, referenced by `described_by`) follow the input.
#[component]
fn TextField(
    id: &'static str,
    label: &'static str,
    placeholder: &'static str,
    value: RwSignal<String>,
    #[prop(optional)] described_by: Option<&'static str>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="form-field">
            <label class="form-label" for=id>{label}</label>
            <input
                id=id
                type="text"
                class="form-input"
                placeholder=placeholder
                prop:value=value
                on:input=move |ev| value.set(event_target_value(&ev))
                aria-describedby=described_by
            />
            {children.map(|c| c())}
        </div>
    }
}

/// A character limit and the function that counts characters against it.
type Counter = (usize, fn(&str) -> usize);

#[derive(Clone, Copy, PartialEq)]
enum CopyState {
    Idle,
    Copied,
    Failed,
}

impl CopyState {
    fn class(self) -> &'static str {
        match self {
            CopyState::Idle => "btn-copy",
            CopyState::Copied => "btn-copy copied",
            CopyState::Failed => "btn-copy copy-failed",
        }
    }

    fn label(self) -> &'static str {
        match self {
            CopyState::Idle => "Kopieren",
            CopyState::Copied => "Kopiert!",
            CopyState::Failed => "Fehler",
        }
    }
}

#[component]
fn OutputCard(
    title: &'static str,
    text: Memo<String>,
    enabled: Memo<bool>,
    /// Shows "<count>/<limit>" next to the title, counted by the function.
    #[prop(optional)]
    counter: Option<Counter>,
    /// Adds an "E-Mail öffnen" link with this `mailto:` URL.
    #[prop(optional)]
    mail_href: Option<Memo<String>>,
    /// Adds a "Teilen" button (Web Share API) where the browser supports it.
    #[prop(optional)]
    shareable: bool,
) -> impl IntoView {
    let disabled = move || !enabled.get();
    let can_share = shareable && share_supported();
    let on_share = move |_| {
        let t = text.get_untracked();
        spawn_local(async move { share_text(&t).await });
    };
    let copy_state = RwSignal::new(CopyState::Idle);
    let on_copy = move |_| {
        let t = text.get_untracked();
        spawn_local(async move {
            copy_state.set(if write_clipboard(&t).await {
                CopyState::Copied
            } else {
                CopyState::Failed
            });
            set_timeout(move || copy_state.set(CopyState::Idle), COPY_FEEDBACK);
        });
    };

    view! {
        <div class="output-card">
            <div class="output-header">
                <div class="output-title-group">
                    <span class="output-title">{title}</span>
                    {counter.map(|(limit, count)| {
                        let n = Memo::new(move |_| text.with(|t| count(t)));
                        view! {
                            <span class=move || {
                                if n.get() > limit { "char-count over-limit" } else { "char-count" }
                            }>
                                {move || format!("{}/{limit}", n.get())}
                            </span>
                        }
                    })}
                </div>
                <div class="output-actions">
                {mail_href.map(|href| view! {
                    <a
                        class="btn-copy btn-link"
                        class:disabled=disabled
                        href=move || enabled.get().then(|| href.get())
                        aria-disabled=move || disabled().to_string()
                    >
                        "E-Mail öffnen"
                    </a>
                })}
                {can_share.then(|| view! {
                    <button class="btn-copy" type="button" disabled=disabled on:click=on_share>
                        "Teilen"
                    </button>
                })}
                <button class=move || copy_state.get().class() disabled=disabled on:click=on_copy>
                    {move || copy_state.get().label()}
                </button>
                </div>
            </div>
            <textarea
                class="output-text"
                readonly
                prop:value=move || text.get()
            />
        </div>
    }
}
