//! The `App` root: provides the shared state, starts up, and lays out the
//! three screens (overview, topic detail, event detail).

use crate::context::provide_app_state;
use crate::deep_link::read_add_param;
use crate::event_detail::EventDetail;
use crate::header::OverviewHeader;
use crate::startup::{boot, install_foreground_refresh};
use crate::toasts::ToastBar;
use crate::topic_detail::TopicDetail;
use crate::topic_list::TopicListView;
use leptos::prelude::*;
use leptos::task::spawn_local;

#[component]
pub fn App() -> impl IntoView {
    let state = provide_app_state();
    let nav = state.nav;
    let ready = RwSignal::new(false);
    let error: RwSignal<Option<String>> = RwSignal::new(None);

    // Read ?add=<topic-name> synchronously, before the async startup.
    let pending_add = read_add_param();
    spawn_local(boot(
        state.topic_list,
        state.owner,
        pending_add,
        ready,
        error,
    ));
    install_foreground_refresh(state.topic_list);

    view! {
        <div class="app">
            <div class="screen screen-overview" class:pushed=move || nav.show_detail.get()>
                <OverviewHeader />
                <TopicListView ready=ready error=error />
            </div>
            <div
                class="screen screen-detail"
                class:active=move || nav.show_detail.get()
                class:pushed=move || nav.show_event.get()
            >
                <TopicDetail />
            </div>
            <div class="screen screen-event-detail" class:active=move || nav.show_event.get()>
                <EventDetail />
            </div>
            <ToastBar />
        </div>
    }
}
