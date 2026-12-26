mod app;
mod browser;
mod date;
mod mailto;
mod mastodon;
#[path = "../../_shared/storage.rs"]
mod storage;
mod templates;

pub use app::App;
