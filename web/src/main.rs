mod api;
mod app;
mod compress;
mod pages;
mod types;

pub use api::AuthState;
pub use types::*;

fn main() {
    // Init console logger for debugging
    console_log::init_with_level(log::Level::Debug).ok();
    dioxus::launch(app::App);
}
