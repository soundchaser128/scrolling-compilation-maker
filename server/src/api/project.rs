use axum::extract::State;

use crate::api::state::AppState;

pub async fn list_projects(State(state): State<AppState>) {}

pub async fn create_new_project(State(state): State<AppState>) {}

pub async fn get_project_details(State(state): State<AppState>) {}

pub async fn save_project(State(state): State<AppState>) {}

pub async fn delete_project(State(state): State<AppState>) {}

pub async fn render_project(State(state): State<AppState>) {}
