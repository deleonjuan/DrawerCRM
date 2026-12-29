//! Spaces and the Bases screen: after login, a space's bases; switching spaces; new space / base.
mod components;
mod hooks;
pub mod queries;
mod space_page;
mod spaces_page;

pub use components::CreateSpaceDialog;
pub use space_page::SpacePage;
pub use spaces_page::Spaces;
