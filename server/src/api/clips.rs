use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::state::AppState;
use crate::error::ApiResult;
use crate::source::{ClipOrder, FetchFilesParams, MediaSource, Page, Pagination};
use crate::types::{FileType, MediaFile, Orientation};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipCandidate {
    pub id: Uuid,
    pub content_url: String,
    pub title: Option<String>,
    pub alexandria_url: String,
    pub file_type: String,
    pub mime_type: String,
    pub width: i32,
    pub height: i32,
    pub duration_ms: u64,
    pub tags: Vec<String>,
    pub performers: Vec<String>,
    pub popularity: f64,
}

fn candidate(m: &MediaFile, content_base: &str) -> ClipCandidate {
    ClipCandidate {
        id: m.id,
        content_url: m.content_url(content_base),
        title: m.title.clone(),
        alexandria_url: m.alexandria_url(),
        file_type: match m.file_type {
            FileType::Image => "image".into(),
            _ => "video".into(),
        },
        mime_type: m.mime_type.clone(),
        width: m.width.unwrap_or(0),
        height: m.height.unwrap_or(0),
        duration_ms: m.duration.unwrap_or(0),
        tags: m.tags.clone(),
        performers: m.people.iter().map(|p| p.name.clone()).collect(),
        popularity: m.popularity,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipFilters {
    #[serde(default)]
    tags: Vec<String>,

    #[serde(default)]
    people: Vec<String>,

    #[serde(default)]
    orientation: Orientation,

    #[serde(default)]
    with_images: bool,

    max_duration_seconds: Option<f64>,

    category: Option<String>,

    #[serde(default)]
    order: ClipOrder,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutocompleteQuery {
    pub query: Option<String>,
}

#[derive(Deserialize)]
pub struct ClipQuery {
    query: Option<String>,

    #[serde(default)]
    page: u32,

    #[serde(default = "default_page_size")]
    size: u32,
}

fn default_page_size() -> u32 {
    50
}

#[tracing::instrument(skip_all, fields(page = search.page, size = search.size))]
pub async fn search_clips(
    State(state): State<AppState>,
    Query(search): Query<ClipQuery>,
    Json(filters): Json<ClipFilters>,
) -> ApiResult<Json<Page<ClipCandidate>>> {
    if !(1..=200).contains(&search.size) {
        return Err(crate::error::ApiError::BadRequest(
            "page size must be 1-200".into(),
        ));
    }
    let page = state
        .source
        .fetch_files(
            FetchFilesParams {
                max_duration_seconds: filters.max_duration_seconds,
                orientation: filters.orientation,
                tags: filters.tags,
                people: filters.people,
                with_images: filters.with_images,
                category: filters.category,
                query: search.query,
                order: filters.order,
            },
            Pagination {
                page: search.page,
                size: search.size,
            },
        )
        .await?;
    Ok(Json(Page {
        content: page
            .content
            .iter()
            .map(|file| candidate(file, &state.config.content_url))
            .collect(),
        page: page.page,
        first: page.first,
        last: page.last,
        total_pages: page.total_pages,
        size: page.size,
    }))
}

pub async fn autocomplete_tags(
    State(state): State<AppState>,
    Query(q): Query<AutocompleteQuery>,
) -> ApiResult<Json<Vec<String>>> {
    let tags = state.source.fetch_tags(q.query.as_deref()).await?;
    Ok(Json(tags))
}

pub async fn autocomplete_people(
    State(state): State<AppState>,
    Query(q): Query<AutocompleteQuery>,
) -> ApiResult<Json<Vec<String>>> {
    let people = state.source.fetch_people(q.query.as_deref()).await?;
    Ok(Json(people))
}

pub async fn get_config(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "gpu": state.config.gpu,
        "outputDir": state.config.output_dir.to_string_lossy(),
    }))
}
