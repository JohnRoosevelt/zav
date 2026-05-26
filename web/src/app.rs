use dioxus::prelude::*;

use crate::api;
use crate::pages::*;
use crate::types::UserInfo;

/// Application routes
#[derive(Routable, Clone, PartialEq, Debug)]
pub enum Route {
    #[route("/")]
    Home {},

    #[route("/pricing")]
    Pricing {},

    #[route("/login")]
    Login {},

    #[route("/dashboard")]
    Dashboard {},

    #[route("/upload")]
    Upload {},

    #[route("/redeem")]
    Redeem {},

    #[route("/admin")]
    Admin {},
}

/// Global auth state shared via context
#[derive(Clone)]
pub struct AuthContext {
    pub access_token: Signal<Option<String>>,
    pub user: Signal<Option<UserInfo>>,
}

impl AuthContext {
    pub fn is_logged_in(&self) -> bool {
        self.access_token.read().is_some()
    }

    pub fn login(&self, token: &str, refresh: &str, user_info: &UserInfo) {
        let mut at = self.access_token;
        let mut u = self.user;
        *at.write() = Some(token.to_string());
        *u.write() = Some(user_info.clone());
        api::AuthState::persist(refresh, user_info);
    }

    pub fn logout(&self) {
        let mut at = self.access_token;
        let mut u = self.user;
        *at.write() = None;
        *u.write() = None;
        api::AuthState::clear();
    }

    pub fn set_token(&self, token: &str) {
        let mut at = self.access_token;
        *at.write() = Some(token.to_string());
    }
}

/// Root component
pub fn App() -> Element {
    // Restore saved user from localStorage
    let saved_user = api::AuthState::get_saved_user();
    let user: Signal<Option<UserInfo>> = use_signal(|| saved_user.clone());
    let access_token: Signal<Option<String>> = use_signal(|| None);

    let auth = AuthContext { access_token, user };

    // Try to refresh token on mount if we have a saved user
    let auth_effect = auth.clone();
    use_effect(move || {
        if auth_effect.user.read().is_some() && auth_effect.access_token.read().is_none() {
            let a = auth_effect.clone();
            spawn(async move {
                match api::try_refresh().await {
                    Ok(token) => {
                        a.set_token(&token);
                    }
                    Err(_) => {
                        a.logout();
                    }
                }
            });
        }
    });

    // Provide auth context to all child components
    use_context_provider(|| auth);

    rsx! {
        Router::<Route> {}
    }
}
