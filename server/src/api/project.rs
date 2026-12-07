use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::render::{self, ClipSelection, RenderRequest};
use crate::api::state::AppState;
use crate::database::{ProjectDetailsResponse, ProjectListResponse, SaveProjectError};
use crate::error::{ApiError, ApiResult};
use crate::render::Text;
use crate::types::{DRAFT_VERSION, DraftOverlay, FileType, ProjectDraft};

async fn load_project(state: &AppState, id: Uuid) -> ApiResult<ProjectDetailsResponse> {
    Ok(state.database.get_project(id).await?)
}

pub async fn list_projects(
    State(state): State<AppState>,
) -> ApiResult<Json<Vec<ProjectListResponse>>> {
    let projects = state.database.list_projects().await?;

    Ok(Json(projects))
}

#[derive(Deserialize)]
pub struct NewProjectRequest {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Serialize)]
pub struct NewProjectResponse {
    pub id: Uuid,
}

pub async fn create_new_project(
    State(state): State<AppState>,
    Json(body): Json<NewProjectRequest>,
) -> ApiResult<Json<NewProjectResponse>> {
    let id = state
        .database
        .create_new_project(&body.name, body.description.as_deref())
        .await?;

    Ok(Json(NewProjectResponse { id }))
}

pub async fn get_project_details(
    Path(id): Path<Uuid>,
    State(state): State<AppState>,
) -> ApiResult<Json<ProjectDetailsResponse>> {
    let project = load_project(&state, id).await?;
    Ok(Json(project))
}

#[derive(Deserialize)]
pub struct RevisionQuery {
    pub rev: i64,
}

#[derive(Serialize)]
pub struct SaveProjectResponse {
    pub rev: i64,
}

pub async fn save_project(
    Path(id): Path<Uuid>,
    Query(query): Query<RevisionQuery>,
    State(state): State<AppState>,
    Json(body): Json<ProjectDraft>,
) -> ApiResult<Json<SaveProjectResponse>> {
    let body = serde_json::to_value(body)?;
    let new_revision = state
        .database
        .save_project(id, body, None, None, query.rev)
        .await?;

    Ok(Json(SaveProjectResponse { rev: new_revision }))
}

pub async fn delete_project(
    Path(id): Path<Uuid>,
    Query(query): Query<RevisionQuery>,
    State(state): State<AppState>,
) -> ApiResult<StatusCode> {
    state.database.delete_project(id, query.rev).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct RenderProjectResponse {
    pub id: Uuid,
    pub rev: i64,
}

pub async fn render_project(
    Path(id): Path<Uuid>,
    Query(query): Query<RevisionQuery>,
    State(state): State<AppState>,
) -> ApiResult<(StatusCode, Json<RenderProjectResponse>)> {
    let project = load_project(&state, id).await?;
    if project.revision != query.rev {
        return Err(SaveProjectError::RevisionConflict.into());
    }
    if project.draft_version != DRAFT_VERSION {
        return Err(ApiError::BadRequest(
            "Unsupported project draft version".into(),
        ));
    }
    let draft: ProjectDraft = serde_json::from_str(&project.draft_json)
        .map_err(|error| ApiError::Internal(format!("Invalid saved project draft: {error}")))?;
    let request = render_request(draft)?;
    render::validate_request(&request)?;

    let job_id = Uuid::new_v4();
    let rev = state.database.record_render(id, query.rev, job_id).await?;
    render::start_job(state, request, job_id, Some(id)).await;
    Ok((
        StatusCode::ACCEPTED,
        Json(RenderProjectResponse { id: job_id, rev }),
    ))
}

pub async fn preview_project(
    Path(id): Path<Uuid>,
    State(state): State<AppState>,
    Json(mut request): Json<RenderRequest>,
) -> ApiResult<impl IntoResponse> {
    load_project(&state, id).await?;
    render::validate_request(&request)?;
    request.text = Some(Text::Index);

    let job_id = Uuid::new_v4();
    render::start_job(state, request, job_id, None).await;
    Ok((
        StatusCode::ACCEPTED,
        Json(render::JobCreated { id: job_id }),
    ))
}

fn render_request(draft: ProjectDraft) -> ApiResult<RenderRequest> {
    let duration_secs = draft.timing.duration_secs.ok_or_else(|| {
        ApiError::BadRequest("Set a compilation duration before rendering".into())
    })?;
    let clips_by_id: std::collections::HashMap<_, _> = draft
        .clips
        .into_iter()
        .flatten()
        .chain(draft.retained_clips)
        .map(|clip| (clip.id, clip))
        .collect();
    let mut clips = Vec::with_capacity(draft.selected.len());
    for id in draft.selected {
        let clip = clips_by_id.get(&id).ok_or_else(|| {
            ApiError::BadRequest(format!("Selected clip {id} is missing from the draft"))
        })?;
        let file_type = match clip.file_type.as_str() {
            "image" => FileType::Image,
            "video" => FileType::Video,
            _ => {
                return Err(ApiError::BadRequest(format!(
                    "Invalid file type for clip {id}"
                )));
            }
        };
        clips.push(ClipSelection {
            id,
            content_url: clip.content_url.clone(),
            title: clip.title.clone(),
            alexandria_url: clip.alexandria_url.clone(),
            file_type,
            mime_type: clip.mime_type.clone(),
            width: clip.width,
            height: clip.height,
            start_ms: draft
                .starts
                .get(&id)
                .copied()
                .unwrap_or_default()
                .min(clip.duration_ms.saturating_sub(1)),
            end_ms: clip.duration_ms,
            performers: clip.performers.clone(),
            tags: clip.tags.clone(),
        });
    }
    let song = draft.song.trim();
    Ok(RenderRequest {
        clips,
        viewport_width: draft.timing.viewport_width,
        viewport_height: draft.timing.viewport_height,
        duration_secs,
        codec: draft.encoding.codec,
        quality: draft.encoding.quality,
        effort: draft.encoding.effort,
        gpu: draft.encoding.gpu,
        easing: draft.timing.easing,
        text: match draft.overlay {
            DraftOverlay::None => None,
            DraftOverlay::Performers => Some(Text::Performers),
            DraftOverlay::Tags => Some(Text::Tags),
        },
        crop: (!draft.timing.crop.is_empty()).then_some(draft.timing.crop),
        song: (!song.is_empty()).then(|| song.to_owned()),
    })
}
