use dioxus::prelude::*;

use crate::components::toast::use_toasts;
use crate::models::SpaceDto;
use crate::modules::spaces::queries::list_spaces;

/// All spaces, oldest first. `restart()` after creating one.
pub fn use_spaces() -> Resource<Result<Vec<SpaceDto>, ServerFnError>> {
    let toasts = use_toasts();
    use_resource(move || {
        let _ = toasts.version();
        list_spaces()
    })
}
