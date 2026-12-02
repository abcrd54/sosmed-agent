mod auth;
mod config;
mod error;
mod office;
mod profile;
mod routes;
mod scheduler;
mod social;
mod store;
mod tasks;
mod worker;
mod workspace;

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
        .route("/status", get(routes::office::status))
        .route("/agent-chat", get(routes::office::agent_chat))
        .route("/vo-config", get(routes::office::vo_config))
        .route("/gateway-info", get(routes::office::gateway_info))
        .route("/agents-list", get(routes::office::agents_list))
        .route("/browser-status", get(routes::office::browser_status))
        .route("/sms-status", get(routes::office::sms_status))
        .route("/favicon.ico", get(routes::office::favicon))
        .route("/weather-proxy", get(routes::office::no_content))
        .route("/login", get(routes::office::login_page))
        .route("/login.html", get(routes::office::login_page))
        .route("/onboarding", get(routes::office::onboarding_page))
        .route("/onboarding.html", get(routes::office::onboarding_page))
        .nest("/api", routes::api::router())
        .nest_service("/app", ServeDir::new(config.web_dir.join("app")))
        .fallback_service(ServeDir::new(config.web_dir.join("office")))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr: SocketAddr = format!("{}:{}", config.listen, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("office-agent server di http://{addr} (data: {})", config.data_dir.display());
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ok": true,
        "status": "running",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}
