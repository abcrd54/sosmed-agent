pub mod agent_tokens;
pub mod api;
pub mod assets;
pub mod auth;
pub mod office;
pub mod profile;
pub mod shortlink;
pub mod tasks;
pub mod workspaces;

use std::sync::{Arc, Mutex};

use axum::extract::FromRef;
use rusqlite::Connection;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<AppStateInner>,
}

pub struct AppStateInner {
    pub db: Mutex<Connection>,
    pub config: Config,
    pub limiter: crate::auth::RateLimiter,
}

impl AppState {
    pub fn new(db: Connection, config: Config) -> Self {
        Self {
            inner: Arc::new(AppStateInner {
                db: Mutex::new(db),
                config,
                limiter: crate::auth::RateLimiter::new(),
            }),
        }
    }

    /// Kunci database. Error kalau lock teracuni (panic di thread lain).
    pub fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.inner.db.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl FromRef<AppState> for Config {
    fn from_ref(s: &AppState) -> Self {
        s.inner.config.clone()
    }
}
