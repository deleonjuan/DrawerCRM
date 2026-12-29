use dioxus::prelude::*;

use crate::modules::auth::{AuthGuard, Login};
use crate::modules::bases::{BaseHome, BaseLayout};
use crate::modules::spaces::{SpacePage, Spaces};
use crate::modules::tables::TablePage;
use crate::modules::trash::{BaseTrash, Trash};

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
pub enum Route {
    #[route("/login")]
    Login {},
    #[layout(AuthGuard)]
        // After login: the last space (or "create your first space").
        #[route("/")]
        Spaces {},
        // The Bases screen of a space.
        #[route("/space/:space_id")]
        SpacePage { space_id: String },
        // Everything in the trash.
        #[route("/trash")]
        Trash {},
        #[nest("/base/:base_id")]
            #[layout(BaseLayout)]
                #[route("/")]
                BaseHome { base_id: String },
                #[route("/table/:table_id")]
                TablePage { base_id: String, table_id: String },
                #[route("/trash")]
                BaseTrash { base_id: String },
}

impl Route {
    /// Default title shown in the shared page header. Add one arm per new page.
    pub fn title(&self) -> &'static str {
        match self {
            Route::Login {} => "Login",
            Route::Spaces {} | Route::SpacePage { .. } => "Bases",
            Route::Trash {} | Route::BaseTrash { .. } => "Trash",
            Route::BaseHome { .. } => "Base",
            Route::TablePage { .. } => "Table",
        }
    }

    /// The base this route is inside, if any.
    pub fn base_id(&self) -> Option<&str> {
        match self {
            Route::BaseHome { base_id } | Route::TablePage { base_id, .. } | Route::BaseTrash { base_id } => Some(base_id),
            _ => None,
        }
    }
}
