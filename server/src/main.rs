use sqlx::SqlitePool;

use crate::api::state::AppState;
use crate::database::Database;

mod api;
mod assets;
mod config;
mod database;
mod error;
mod jobs;
mod render;
mod song;
mod source;
mod timeline;
mod types;

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("scm_server=info,tower_http=info")
            }),
        )
        .init();

    let config = config::Config::from_env();
    let pool = SqlitePool::connect(&config.database_url).await?;
    let database = Database::new(pool);
    database.migrate().await?;

    gstreamer::init()?;
    let bind_addr = config.bind_addr.clone();
    let state = AppState::new(config, database)?;
    let app = api::router(state).fallback(assets::serve);

    let listener = tokio::net::TcpListener::bind(bind_addr).await?;
    tracing::info!("listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
