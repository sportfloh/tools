//! Ten timed problems, for one topic or mixed.

use crate::answer::Entry;
use crate::keypad::{Key, Keypad};
use crate::problems::Problem;
use crate::progress::average;
use crate::rules::{RULES, Topic};
use crate::state::AppState;
use crate::work::{LevelPicker, ProblemView, StepSum};
use leptos::prelude::*;

const ROUND: usize = 10;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Ready,
    Asking,
    /// Answered wrongly; holds the index of the first wrong step.
    Mistake(usize),
    Done,
}

/// `topic: None` mixes the topics practised so far.
#[component]
pub fn Drill(topic: Option<Topic>) -> impl IntoView {
    let state = AppState::get();
    let phase = RwSignal::new(Phase::Ready);
    let problem = RwSignal::new(state.random_problem(topic));
    let entry = RwSignal::new(Entry::default());
    // This round's answers: right or wrong, and how long they took.
    let answers = RwSignal::new(Vec::<(bool, u32)>::new());
    let asked_at = StoredValue::new(0.0);
    let steps = Memo::new(move |_| problem.get().steps());

    let ask = move || {
        problem.set(state.random_problem(topic));
        entry.set(Entry::default());
        asked_at.set_value(js_sys::Date::now());
        phase.set(Phase::Asking);
    };
    let ask_or_finish = move || {
        if answers.with_untracked(Vec::len) < ROUND {
            ask();
        } else {
            phase.set(Phase::Done);
        }
    };
    let start = move |_| {
        answers.set(Vec::new());
        ask();
    };
    let submit = move || {
        let ms = (js_sys::Date::now() - asked_at.get_value()).max(0.0) as u32;
        let wrong =
            steps.with_untracked(|steps| entry.with_untracked(|e| e.first_wrong_step(steps)));
        answers.update(|a| a.push((wrong.is_none(), ms)));
        state.record(problem.get_untracked().topic, wrong.is_none(), ms);
        match wrong {
            None => ask_or_finish(),
            Some(index) => phase.set(Phase::Mistake(index)),
        }
    };
    let on_key = Callback::new(move |key| match (phase.get_untracked(), key) {
        (Phase::Asking, Key::Digit(d)) => {
            let max = steps.with_untracked(Vec::len);
            entry.update(|e| e.push(d, max));
        }
        (Phase::Asking, Key::Delete) => entry.update(Entry::pop),
        (Phase::Asking, Key::Enter) if !entry.with_untracked(Entry::is_empty) => submit(),
        (Phase::Mistake(_), Key::Enter) => ask_or_finish(),
        _ => {}
    });

    let asking = move || phase.get() == Phase::Asking;
    let running = Memo::new(move |_| matches!(phase.get(), Phase::Asking | Phase::Mistake(_)));
    let can_delete = Signal::derive(move || asking() && !entry.with(Entry::is_empty));
    let can_enter = Signal::derive(move || {
        matches!(phase.get(), Phase::Mistake(_)) || (asking() && !entry.with(Entry::is_empty))
    });
    let cursor = Signal::derive(move || match phase.get() {
        Phase::Mistake(index) => Some(index),
        _ => Some(entry.with(|e| e.digits().len())),
    });
    let position = move || {
        let answered = answers.with(Vec::len);
        // While a mistake is shown its problem is still the current one.
        let current = if asking() { answered + 1 } else { answered };
        format!("{} {current} / {ROUND}", state.t().problem)
    };

    let feedback = move || {
        let t = state.t();
        match phase.get() {
            Phase::Mistake(index) => {
                let Problem { a, b, .. } = problem.get();
                view! {
                    <p class="outcome bad">{format!("✗ {}: {a} × {b} = {}", t.wrong, a * b)}</p>
                    <ol class="all-steps">
                        {steps.get().into_iter().enumerate().map(|(i, step)| view! {
                            <li class:mistake=i == index>
                                {(i == index).then(|| view! { <p class="mistake-label">{t.first_mistake}</p> })}
                                <StepSum step=step />
                            </li>
                        }).collect_view()}
                    </ol>
                    <button class="btn-primary" type="button" on:click=move |_| ask_or_finish()>{t.next_step}</button>
                }
                .into_any()
            }
            // Confirms the previous answer: the next problem is already up.
            _ => answers
                .with(|a| a.last().copied())
                .filter(|(right, _)| *right)
                .map(|(_, ms)| view! {
                    <p class="outcome good">{format!("✓ {} · {}", t.correct, state.lang().seconds(ms))}</p>
                })
                .into_any(),
        }
    };
    let summary = move || {
        let t = state.t();
        answers.with(|answers| {
            let right = answers.iter().filter(|(right, _)| *right);
            let time = average(right.clone().map(|(_, ms)| *ms));
            view! {
                <h2>{t.result}</h2>
                <p class="score">{right.count()} " / " {answers.len()}</p>
                {time.map(|ms| view! {
                    <p>{t.average_time} ": " {state.lang().seconds(ms)}</p>
                })}
            }
        })
    };

    // In mixed practice the levels are labelled by the rules' digit counts.
    let level_topic = topic.unwrap_or(Topic::Times(&RULES[0]));
    view! {
        <Show when=move || !running.get()>
            <LevelPicker topic=level_topic />
            <section class="card start-card">
                {move || if phase.get() == Phase::Done {
                    summary().into_any()
                } else {
                    view! { <p>{move || state.t().drill_hint}</p> }.into_any()
                }}
                <button class="btn-primary" type="button" on:click=start>
                    {move || if phase.get() == Phase::Done { state.t().again } else { state.t().start }}
                </button>
            </section>
        </Show>
        <Show when=move || running.get()>
            <section class="card work">
                <p class="counter">{position}</p>
                <ProblemView
                    problem=problem
                    answer=Signal::derive(move || entry.with(|e| e.digits().to_vec()))
                    step=Signal::stored(None)
                    cursor=cursor
                />
                <div class="status" aria-live="polite">{feedback}</div>
            </section>
            <Keypad on_key=on_key can_delete=can_delete can_enter=can_enter />
        </Show>
    }
}
