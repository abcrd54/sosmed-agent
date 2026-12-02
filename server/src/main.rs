mod auth;
mod config;
mod error;
mod routes;
mod scheduler;
mod social;
mod store;
mod tasks;
mod worker;

#[cfg(test)]
mod tests;

use std::net::SocketAddr;

use axum::routing::get;
use axum::{Json, Router};
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

use crate::routes::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    let config = config::Config::from_env();
    std::fs::create_dir_all(&config.data_dir)?;
    std::fs::create_dir_all(config.assets_dir())?;

    let db = store::open(&config.db_path())?;
    let state = AppState::new(db, config.clone());

    scheduler::spawn(state.clone());

    let app = Router::new()
        .route("/health", get(health))
        .route("/l/{code}", get(routes::shortlink::redirect))
        .nest("/api", routes::api::router())
        .fallback_service(ServeDir::new(&config.web_dir))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr: SocketAddr = format!("{}:{}", config.listen, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("office-agent server di http://{addr} (data: {})", config.data_dir.display());
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ok": true,
        "status": "running",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}
