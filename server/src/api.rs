use axum::Router;
use axum::routing::{get, post};

use crate::api::state::AppState;

mod clips;
mod project;
mod render;
pub mod state;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/config", get(clips::get_config))
        .route("/api/tags", get(clips::autocomplete_tags))
        .route("/api/people", get(clips::autocomplete_people))
        .route("/api/clips", post(clips::search_clips))
        .route("/api/render", post(render::start_render))
        .route("/api/render/{id}", get(render::render_status))
        .route("/api/preview", post(render::start_preview))
        .route(
            "/api/preview/{id}",
            get(render::render_status).delete(render::cancel_preview),
        )
        .route("/api/preview/{id}/{file}", get(render::preview_file))
        .route("/api/output/{id}", get(render::download_output))
        .route("/api/summary/{id}", get(render::download_summary))
        .route(
            "/api/projects",
            get(project::list_projects).post(project::create_new_project),
        )
        .route(
            "/api/projects/{id}",
            get(project::get_project_details)
                .put(project::save_project)
                .delete(project::delete_project),
        )
        .route("/api/projects/{id}/render", post(project::render_project))
        .with_state(state)
}
