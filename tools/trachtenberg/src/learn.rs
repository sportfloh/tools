//! The rule in words, and a worked example to step through.

use crate::problems::Problem;
use crate::rules::Topic;
use crate::state::AppState;
use crate::work::{ProblemView, StepSum};
use leptos::prelude::*;

#[component]
pub fn Learn(topic: Topic) -> impl IntoView {
    let state = AppState::get();
    let problem = RwSignal::new(Problem::example(topic));
    let index = RwSignal::new(0usize);
    let steps = Memo::new(move |_| problem.get().steps());
    let step = Memo::new(move |_| steps.with(|s| s.get(index.get()).cloned()));
    let is_last = move || index.get() + 1 >= steps.with(Vec::len);
    let written = Signal::derive(move || {
        steps.with(|s| s.iter().take(index.get() + 1).map(|s| s.write).collect())
    });
    let new_example = move |_| {
        problem.set(state.random_problem(Some(topic)));
        index.set(0);
    };

    let lesson = move || {
        let lesson = (state.t().lesson)(topic);
        view! {
            <p>{lesson.intro}</p>
            <dl class="points">
                {lesson.points.iter().map(|(part, rule)| view! {
                    <div><dt>{*part}</dt><dd>{*rule}</dd></div>
                }).collect_view()}
            </dl>
        }
    };
    let result = move || {
        let Problem { a, b, .. } = problem.get();
        is_last().then(|| format!("{a} × {b} = {}", a * b))
    };

    view! {
        <section class="card">{lesson}</section>
        <section class="card work">
            <div class="card-head">
                <h2>{move || state.t().example}</h2>
                <span class="counter">{move || format!("{} / {}", index.get() + 1, steps.with(Vec::len))}</span>
            </div>
            <ProblemView problem=problem answer=written step=step cursor=Signal::derive(move || Some(index.get())) />
            <div aria-live="polite">
                {move || step.get().map(|step| view! { <StepSum step=step /> })}
                <p class="outcome good">{result}</p>
            </div>
            <div class="actions">
                <button class="btn-secondary" type="button" disabled=move || index.get() == 0 on:click=move |_| index.update(|i| *i -= 1)>
                    {move || state.t().previous_step}
                </button>
                <button class="btn-primary" type="button" disabled=is_last on:click=move |_| index.update(|i| *i += 1)>
                    {move || state.t().next_step}
                </button>
            </div>
            <button class="btn-link" type="button" on:click=new_example>
                {move || state.t().new_example}
            </button>
        </section>
    }
}
