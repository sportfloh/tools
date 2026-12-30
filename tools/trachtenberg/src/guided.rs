//! Untimed practice: every digit is checked as soon as it is entered.

use crate::keypad::{Key, Keypad};
use crate::problems::Problem;
use crate::rules::Topic;
use crate::state::AppState;
use crate::work::{LevelPicker, ProblemView, StepSum};
use leptos::html::Div;
use leptos::prelude::*;

/// What to show about the current step.
#[derive(Clone, Copy, PartialEq)]
enum Help {
    None,
    Asked,
    AfterMistake,
}

#[component]
pub fn Guided(topic: Topic) -> impl IntoView {
    let state = AppState::get();
    let problem = RwSignal::new(state.random_problem(Some(topic)));
    // Digits found so far; also the index of the current step.
    let done = RwSignal::new(0usize);
    let help = RwSignal::new(Help::None);
    let show_carry = RwSignal::new(true);

    let steps = Memo::new(move |_| problem.get().steps());
    let step = Memo::new(move |_| steps.with(|s| s.get(done.get()).cloned()));
    let finished = Memo::new(move |_| step.with(Option::is_none));
    let written = Signal::derive(move || {
        steps.with(|s| s.iter().take(done.get()).map(|s| s.write).collect())
    });
    let carry = move || match done.get() {
        0 => 0,
        i => steps.with(|s| s.get(i - 1).map_or(0, |s| s.carry)),
    };

    let next_problem = move || {
        problem.set(state.random_problem(Some(topic)));
        done.set(0);
        help.set(Help::None);
    };
    // A new level applies at once.
    Effect::new(move |previous: Option<usize>| {
        let level = state.level();
        if previous.is_some_and(|p| p != level) {
            next_problem();
        }
        level
    });
    let on_key = Callback::new(move |key| match (key, step.get_untracked()) {
        (Key::Digit(d), Some(step)) if d == step.write => {
            help.set(Help::None);
            done.update(|i| *i += 1);
        }
        (Key::Digit(_), Some(_)) => help.set(Help::AfterMistake),
        (Key::Enter, None) => next_problem(),
        _ => {}
    });

    // On a small screen the step would open behind the keypad.
    let status_box = NodeRef::<Div>::new();
    Effect::new(move |_| {
        if help.get() != Help::None {
            request_animation_frame(move || {
                if let Some(status) = status_box.get_untracked() {
                    let options = web_sys::ScrollIntoViewOptions::new();
                    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
                    status.scroll_into_view_with_scroll_into_view_options(&options);
                }
            });
        }
    });

    let status = move || {
        let t = state.t();
        let Some(step) = step.get() else {
            let Problem { a, b, .. } = problem.get();
            return view! {
                <p class="outcome good">{format!("✓ {}: {a} × {b} = {}", t.correct, a * b)}</p>
                <button class="btn-primary" type="button" on:click=move |_| next_problem()>{t.next_problem}</button>
            }
            .into_any();
        };
        match help.get() {
            Help::None => view! {
                <p class="hint">{t.guided_hint}</p>
                <button class="btn-link" type="button" on:click=move |_| help.set(Help::Asked)>{t.show_step}</button>
            }
            .into_any(),
            Help::Asked => view! { <StepSum step=step /> }.into_any(),
            Help::AfterMistake => view! {
                <p class="outcome bad">{t.try_again}</p>
                <StepSum step=step />
            }
            .into_any(),
        }
    };

    view! {
        <LevelPicker topic=topic />
        <section class="card work">
            <ProblemView problem=problem answer=written step=step cursor=Signal::derive(move || Some(done.get())) />
            <div class="carry-row">
                <label>
                    <input
                        type="checkbox"
                        prop:checked=show_carry
                        on:change=move |ev| show_carry.set(event_target_checked(&ev))
                    />
                    {move || state.t().show_carry}
                </label>
                <span class="carry-dots" role="img" aria-label=move || format!("{} {}", state.t().carry, carry())>
                    {move || (show_carry.get() && !finished.get()).then(|| match carry() {
                        // Dots as in the book, but only as many as can be seen at a glance.
                        n @ 0..=3 => "•".repeat(n as usize),
                        n => n.to_string(),
                    })}
                </span>
            </div>
            <div class="status" node_ref=status_box aria-live="polite">{status}</div>
        </section>
        <Keypad on_key=on_key can_delete=Signal::stored(false) can_enter=finished />
    }
}
