use dioxus::prelude::*;

/// In-memory auth state; there is no backend, so logging in just flips a flag.
#[derive(Clone, Copy)]
pub struct AuthState {
    logged_in: Signal<bool>,
}

impl AuthState {
    pub fn is_logged_in(&self) -> bool {
        (self.logged_in)()
    }

    pub fn login(self) {
        let mut flag = self.logged_in;
        flag.set(true);
    }

    pub fn logout(self) {
        let mut flag = self.logged_in;
        flag.set(false);
    }
}

/// Call once, above the router.
pub fn provide_auth() -> AuthState {
    let logged_in = use_signal(|| false);
    use_context_provider(|| AuthState { logged_in })
}

pub fn use_auth() -> AuthState {
    use_context::<AuthState>()
}
