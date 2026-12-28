use dioxus::prelude::*;

use crate::models::SpaceDto;
use crate::modules::spaces::queries::list_spaces;

/// All spaces, oldest first. `restart()` after creating one.
pub fn use_spaces() -> Resource<Result<Vec<SpaceDto>, ServerFnError>> {
    use_resource(list_spaces)
}
