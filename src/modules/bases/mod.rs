//! Inside a base: the layout (sidebar + main), its home page and the sidebar's base switcher.
mod base_home;
mod base_layout;
mod components;
pub mod queries;

pub use base_home::BaseHome;
pub use base_layout::{use_current_base, BaseLayout};
pub use components::BaseSwitcher;
