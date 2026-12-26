//! Who is signed in, shared with every component through context.

use dioxus::prelude::*;
use distributor_shared::dto::SessionView;
use distributor_shared::Capability;

use crate::{api, Route};

#[derive(Clone, PartialEq)]
pub enum SessionState {
    /// The first check has not finished yet.
    Unknown,
    Guest,
    SignedIn(SessionView),
}

#[derive(Clone, Copy, PartialEq)]
pub struct Session {
    state: Signal<SessionState>,
    /// Goes up on every sign-in and sign-out. Anything that shows prices
    /// reads it, so it reloads when the caller changes.
    changes: Signal<u32>,
    /// Page to return to after signing in.
    return_to: Signal<Option<Route>>,
}

impl Session {
    pub fn state(&self) -> SessionState {
        self.state.read().clone()
    }

    pub fn is_guest(&self) -> bool {
        *self.state.read() == SessionState::Guest
    }

    pub fn can(&self, capability: Capability) -> bool {
        matches!(&*self.state.read(), SessionState::SignedIn(user) if user.can(capability))
    }

    /// The delivery address saved in the account.
    pub fn address(&self) -> Option<String> {
        match &*self.state.read() {
            SessionState::SignedIn(user) => user.address.clone(),
            _ => None,
        }
    }

    /// Mirrors the server, which saves the first delivery address used.
    pub fn address_used(mut self, address: String) {
        if self.address().is_none() {
            if let SessionState::SignedIn(user) = &mut *self.state.write() {
                user.address = Some(address);
            }
        }
    }

    pub fn changes(&self) -> u32 {
        (self.changes)()
    }

    pub fn remember_page(mut self, route: Route) {
        if !matches!(route, Route::SignIn {} | Route::SignUp {}) {
            self.return_to.set(Some(route));
        }
    }

    pub fn signed_in(mut self, user: SessionView) {
        self.state.set(SessionState::SignedIn(user));
        self.changes += 1;
        let page = self.return_to.take().unwrap_or_else(Route::home);
        // Replace, so that Back does not lead to the form again.
        navigator().replace(page);
    }

    pub fn signed_out(mut self) {
        self.state.set(SessionState::Guest);
        self.changes += 1;
    }
}

/// Call once at the root: provides the session and looks up the current user.
pub fn use_session_provider() {
    let mut session = use_context_provider(|| Session {
        state: Signal::new(SessionState::Unknown),
        changes: Signal::new(0),
        return_to: Signal::new(None),
    });
    use_future(move || async move {
        let user = api::me().await;
        // Signing in may have finished first; do not overwrite it.
        if *session.state.peek() == SessionState::Unknown {
            session.state.set(match user {
                Ok(user) => SessionState::SignedIn(user),
                Err(_) => SessionState::Guest,
            });
        }
    });
}

pub fn use_session() -> Session {
    use_context::<Session>()
}
