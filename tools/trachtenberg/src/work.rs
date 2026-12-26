//! Views of a calculation: the written problem, one step's sum, the level picker.

use crate::problems::{LEVELS, Problem, level_digits};
use crate::rules::Topic;
use crate::state::AppState;
use crate::steps::{Mark, Step, digits};
use leptos::prelude::*;

/// Both factors with the answer digits below the first one, as on paper.
#[component]
pub fn ProblemView(
    #[prop(into)] problem: Signal<Problem>,
    /// Digits written so far, rightmost first.
    #[prop(into)]
    answer: Signal<Vec<u8>>,
    /// Highlight the digits this step uses.
    #[prop(into)]
    step: Signal<Option<Step>>,
    /// Place of the answer digit to emphasise.
    #[prop(into)]
    cursor: Signal<Option<usize>>,
) -> impl IntoView {
    let factors = move || {
        let Problem { topic, a, b } = problem.get();
        let step = step.get();
        let marks = |pick: fn(&Step) -> &Vec<(usize, Mark)>| {
            step.as_ref().map(|s| pick(s).clone()).unwrap_or_default()
        };
        let (a, b) = (digits(a), digits(b));
        let zeros = match topic {
            Topic::Times(_) => 1,
            Topic::AnyByAny => b.len(),
        };
        view! {
            <span class="cells">{number(&a, zeros, &marks(|s| &s.marks_a))}</span>
            <span class="cells times">"×" {number(&b, 0, &marks(|s| &s.marks_b))}</span>
        }
    };
    let written = move || {
        let answer = answer.get();
        let cursor = cursor.get();
        (0..problem.get().steps().len())
            .rev()
            .map(|place| {
                let class = if cursor == Some(place) {
                    "cell slot cursor"
                } else {
                    "cell slot"
                };
                view! { <span class=class>{answer.get(place).map(|d| d.to_string())}</span> }
            })
            .collect_view()
    };
    let spoken = move || {
        let Problem { a, b, .. } = problem.get();
        let written: String = answer.get().iter().rev().map(|d| d.to_string()).collect();
        format!("{a} × {b} = {written}")
    };
    view! {
        <div class="problem" role="img" aria-label=spoken>
            {factors}
            <span class="cells">{written}</span>
        </div>
    }
}

/// `digits` (rightmost first) after `zeros` leading zeros, as marked cells.
fn number(digits: &[u8], zeros: usize, marks: &[(usize, Mark)]) -> Vec<impl IntoView + use<>> {
    (0..digits.len() + zeros)
        .rev()
        .map(|place| {
            let mark = marks.iter().find(|(p, _)| *p == place).map(|(_, m)| *m);
            let digit = digits.get(place);
            let class = match (mark, digit) {
                (Some(Mark::Current), _) => "cell current",
                (Some(Mark::Neighbor), _) => "cell neighbor",
                (None, None) => "cell zero",
                (None, Some(_)) => "cell",
            };
            view! { <span class=class>{digit.copied().unwrap_or(0).to_string()}</span> }
        })
        .collect()
}

/// One step spelled out: the labelled terms, their total, what to write and carry.
#[component]
pub fn StepSum(step: Step) -> impl IntoView {
    let state = AppState::get();
    let terms = step.terms.clone();
    let terms = move || {
        let t = state.t();
        terms
            .iter()
            .enumerate()
            .map(|(i, &term)| {
                let value = term.value();
                let sign = match (i, value < 0) {
                    (_, true) => "−",
                    (0, false) => "",
                    (_, false) => "+",
                };
                view! {
                    <span class="sign">{sign}</span>
                    <span class="term">
                        <span class="term-expression">{term.expression()}</span>
                        <span class="term-value">{value.abs()}</span>
                        <span class="term-label">{(t.term)(term)}</span>
                    </span>
                }
            })
            .collect_view()
    };
    let result = move || {
        let t = state.t();
        let carry = match step.carry {
            0 => t.no_carry.to_string(),
            c => format!("{} {c}", t.carry),
        };
        view! {
            "= " {step.total} " → " {t.write} " " <strong>{step.write}</strong> ", " {carry}
        }
    };
    view! {
        <div class="step-sum">
            <div class="terms">{terms}</div>
            <p class="step-result">{result}</p>
        </div>
    }
}

/// How many digits the problems have.
#[component]
pub fn LevelPicker(topic: Topic) -> impl IntoView {
    let state = AppState::get();
    let label = move |level| match level_digits(topic, level) {
        (a, None) => a.to_string(),
        (a, Some(b)) => format!("{a} × {b}"),
    };
    view! {
        <div class="level">
            <span id="level-label" class="level-label">{move || state.t().digits}</span>
            <div class="segments" role="group" aria-labelledby="level-label">
                {(0..LEVELS).map(|level| view! {
                    <button
                        type="button"
                        aria-pressed=move || (state.level() == level).to_string()
                        on:click=move |_| state.set_level(level)
                    >
                        {label(level)}
                    </button>
                }).collect_view()}
            </div>
        </div>
    }
}
