use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;
use uuid::Uuid;

use crate::api::state::AppState;
use crate::error::ApiResult;
use crate::jobs::{JobState, JobStatus};
use crate::render::{self, ExportEncoding, RenderMode, RenderParams, Text};
use crate::types::{
    AspectRatio, ClipInfo, Codec, Effort, FileType, Quality, ScrollEasing, TextOverlay,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipSelection {
    pub id: Uuid,
    pub content_url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub alexandria_url: String,
    pub file_type: FileType,
    pub mime_type: String,
    pub width: i32,
    pub height: i32,
    #[serde(default)]
    pub start_ms: u64,
    #[serde(default)]
    pub end_ms: u64,
    #[serde(default)]
    pub performers: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_video() -> String {
    "video".into()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderRequest {
    pub clips: Vec<ClipSelection>,
    #[serde(default = "default_viewport_w")]
    pub viewport_width: u32,

    #[serde(default = "default_viewport_h")]
    pub viewport_height: u32,

    #[serde(default = "default_60")]
    pub duration_secs: u32,

    #[serde(default)]
    pub codec: Codec,

    #[serde(default)]
    pub quality: Quality,

    #[serde(default)]
    pub effort: Effort,

    #[serde(default)]
    pub gpu: bool,

    #[serde(default)]
    pub easing: ScrollEasing,

    #[serde(default)]
    pub text: Option<Text>,
    pub crop: Option<String>,
    pub song: Option<String>,
}

fn default_viewport_w() -> u32 {
    1920
}
fn default_viewport_h() -> u32 {
    1080
}
fn default_60() -> u32 {
    60
}

const PREVIEW_TTL: Duration = Duration::from_secs(15 * 60);

pub async fn run_render(
    state: &AppState,
    req: RenderRequest,
    status: Arc<Mutex<JobStatus>>,
    id: Uuid,
    progress: Arc<AtomicU64>,
    cancel: CancellationToken,
    preview: bool,
) {
    status.lock().await.state = JobState::Running;
    let job_dir = state.work_dir.join(id.to_string());
    let output = state.config.output_dir.join(format!("{id}.mp4"));
    let partial = output.with_extension("mp4.part");
    let result: color_eyre::Result<()> = async {
        let crop_width = req
            .crop
            .as_deref()
            .map(AspectRatio::parse)
            .transpose()
            .map_err(|error| color_eyre::eyre::eyre!(error))?
            .map(|aspect| aspect.crop_width(req.viewport_height));
        let clips: Vec<_> = req
            .clips
            .iter()
            .enumerate()
            .map(|(idx, sel)| {
                let width =
                    (sel.width as u64 * u64::from(req.viewport_height) / sel.height as u64).max(1);
                let scaled_width = i32::try_from(width.next_multiple_of(2))? as u32;
                Ok::<_, color_eyre::Report>(ClipInfo {
                    uri: sel.content_url.clone(),
                    scaled_width,
                    output_width: crop_width.map_or(scaled_width, |width| scaled_width.min(width)),
                    start_ms: sel.start_ms,
                    end_ms: sel.end_ms,
                    overlay: req
                        .text
                        .map(|text| {
                            let (text, font_size) = match text {
                                Text::Performers => (sel.performers.join(", "), 24),
                                Text::Tags => (sel.tags.join(", "), 24),
                                Text::Index => ((idx + 1).to_string(), 48),
                            };
                            TextOverlay { text, font_size }
                        })
                        .filter(|overlay| !overlay.text.is_empty()),
                    is_image: sel.file_type == FileType::Image,
                })
            })
            .collect::<Result<_, _>>()?;

        tokio::fs::create_dir_all(&job_dir).await?;
        let audio = if let Some(song) = &req.song {
            let song = tokio::select! {
                result = crate::song::download_song(song, &job_dir) => result?,
                () = cancel.cancelled() => color_eyre::eyre::bail!("Render canceled"),
            };
            Some(song)
        } else {
            None
        };
        let mode = if preview {
            RenderMode::Preview(job_dir.clone())
        } else {
            RenderMode::Export {
                path: partial.clone(),
                encoding: ExportEncoding::new(
                    req.codec,
                    req.quality,
                    req.effort,
                    req.gpu || state.config.gpu,
                ),
            }
        };
        let params = RenderParams {
            clips,
            mode,
            width: req.viewport_width,
            height: req.viewport_height,
            duration_secs: req.duration_secs,
            audio,
            easing: req.easing,
            progress,
            cancel,
        };
        tokio::task::spawn_blocking(move || render::render(params)).await??;
        if !preview {
            tokio::fs::write(
                state.config.output_dir.join(format!("{id}.md")),
                markdown_summary(&req.clips),
            )
            .await?;
            tokio::fs::rename(&partial, &output).await?;
        }
        Ok(())
    }
    .await;

    if !preview {
        let _ = tokio::fs::remove_dir_all(&job_dir).await;
    }
    let mut status = status.lock().await;
    match result {
        Ok(()) => {
            status.state = JobState::Done;
            status.output_path = (!preview).then_some(output);
        }
        Err(error) => {
            if !preview {
                let _ = tokio::fs::remove_file(&partial).await;
            }
            tracing::debug!(%error, "render stopped");
            status.state = JobState::Failed;
            status.error = Some(format!("{error:#}"));
        }
    }
}

#[derive(Serialize)]
pub struct JobCreated {
    pub id: Uuid,
}

pub fn validate_request(req: &RenderRequest) -> ApiResult<()> {
    let output_dimension = |size| (16..=3840).contains(&size) && size % 2 == 0;
    let http_url = |url: &str| {
        reqwest::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    };
    if req.clips.len() < 2
        || !(1..=120).contains(&req.duration_secs)
        || !output_dimension(req.viewport_width)
        || !output_dimension(req.viewport_height)
        || req.song.as_deref().is_some_and(|url| !http_url(url))
        || req.clips.iter().any(|clip| {
            clip.width <= 0
                || clip.height <= 0
                || !http_url(&clip.content_url)
                || !matches!(clip.file_type, FileType::Image | FileType::Video)
                || (clip.file_type == FileType::Video
                    && (clip.end_ms <= clip.start_ms || clip.end_ms >= u64::MAX / 1_000_000))
        })
    {
        return Err(crate::error::ApiError::BadRequest(
            "Invalid render settings, media URL, or clip range".into(),
        ));
    }
    if let Some(crop) = &req.crop {
        AspectRatio::parse(crop).map_err(crate::error::ApiError::BadRequest)?;
    }
    Ok(())
}

pub async fn start_job(state: AppState, req: RenderRequest, id: Uuid, project_id: Option<Uuid>) {
    let preview = project_id.is_none();
    let status = state.jobs.create(id, preview).await;
    let progress = Arc::new(AtomicU64::new(0));
    let cancel = {
        let mut status = status.lock().await;
        status.progress_us = progress.clone();
        status.duration_secs = req.duration_secs;
        status.cancel.clone()
    };
    tokio::spawn(
        async move {
            let task = run_render(
                &state,
                req,
                status.clone(),
                id,
                progress,
                cancel.clone(),
                preview,
            );
            if let Some(project_id) = project_id {
                task.await;
                let error = status.lock().await.error.clone();
                if let Some(error) = error
                    && let Err(error) = state
                        .database
                        .record_render_error(project_id, id, &error)
                        .await
                {
                    tracing::error!(%error, "could not record project render failure");
                }
                return;
            }

            let expiry = tokio::time::sleep(PREVIEW_TTL);
            tokio::pin!(task, expiry);
            tokio::select! {
                () = &mut task => {
                    tokio::select! {
                        () = &mut expiry => {},
                        () = cancel.cancelled() => {},
                    }
                },
                () = &mut expiry => {
                    cancel.cancel();
                    task.await;
                },
            }
            state.jobs.remove(id).await;
            let _ = tokio::fs::remove_dir_all(state.work_dir.join(id.to_string())).await;
        }
        .instrument(tracing::info_span!("render_job", %id, preview)),
    );
}

pub async fn cancel_preview(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> axum::http::StatusCode {
    if let Some(status) = state.jobs.get(id).await {
        let status = status.lock().await;
        if status.preview {
            status.cancel.cancel();
        }
    }
    axum::http::StatusCode::NO_CONTENT
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderStatus {
    pub state: String,
    pub progress: f32,
    pub output_path: Option<String>,
    pub preview_url: Option<String>,
    pub error: Option<String>,
}

pub async fn export_status(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<RenderStatus>> {
    match render_status(State(state.clone()), Path(id)).await {
        Err(crate::error::ApiError::NotFound(_)) => {}
        result => return result,
    }

    // The renderer renames the MP4 into place after writing the summary.
    let output = state.config.output_dir.join(format!("{id}.mp4"));
    match tokio::fs::metadata(&output).await {
        Ok(metadata) if metadata.is_file() => {
            return Ok(Json(RenderStatus {
                state: "done".into(),
                progress: 1.0,
                output_path: Some(output.to_string_lossy().into_owned()),
                preview_url: None,
                error: None,
            }));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let error = state
        .database
        .latest_render_error(id)
        .await?
        .ok_or_else(|| crate::error::ApiError::NotFound("job not found".into()))?;
    Ok(Json(RenderStatus {
        state: "failed".into(),
        progress: 0.0,
        output_path: None,
        preview_url: None,
        error: Some(
            error.unwrap_or_else(|| "Render interrupted. Start a new export to retry.".into()),
        ),
    }))
}

pub async fn render_status(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<RenderStatus>> {
    let job = state
        .jobs
        .get(id)
        .await
        .ok_or(crate::error::ApiError::NotFound("job not found".into()))?;
    let s = job.lock().await.clone();
    let preview_url =
        if s.preview && !s.cancel.is_cancelled() && !matches!(s.state, JobState::Failed) {
            let path = state.work_dir.join(id.to_string()).join("index.m3u8");
            tokio::fs::read_to_string(path)
                .await
                .ok()
                .filter(|playlist| playlist.contains("#EXTINF:"))
                .map(|_| format!("/api/preview/{id}/index.m3u8"))
        } else {
            None
        };
    Ok(Json(RenderStatus {
        state: match s.state {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Done => "done",
            JobState::Failed => "failed",
        }
        .into(),
        progress: if matches!(s.state, JobState::Done) {
            1.0
        } else {
            (s.progress_us.load(Ordering::Relaxed) as f32 / (s.duration_secs as f32 * 1_000_000.0))
                .clamp(0.0, 0.99)
        },
        output_path: s
            .output_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned()),
        preview_url,
        error: s.error,
    }))
}

pub async fn preview_file(
    State(state): State<AppState>,
    Path((id, file)): Path<(Uuid, String)>,
) -> ApiResult<impl IntoResponse> {
    let missing = || crate::error::ApiError::NotFound("Preview media is unavailable".into());
    let mime = if file == "index.m3u8" {
        "application/vnd.apple.mpegurl"
    } else if file
        .strip_prefix("segment")
        .and_then(|name| name.strip_suffix(".ts"))
        .is_some_and(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
    {
        "video/mp2t"
    } else {
        return Err(missing());
    };
    let status = state.jobs.get(id).await.ok_or_else(missing)?;
    {
        let status = status.lock().await;
        if !status.preview || status.cancel.is_cancelled() {
            return Err(missing());
        }
    }
    let file = tokio::fs::File::open(state.work_dir.join(id.to_string()).join(file))
        .await
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                missing()
            } else {
                error.into()
            }
        })?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "no-store"),
        ],
        Body::from_stream(tokio_util::io::ReaderStream::new(file)),
    ))
}

pub async fn download_output(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let path = state.config.output_dir.join(format!("{id}.mp4"));
    if !path.exists() {
        return Err(crate::error::ApiError::NotFound("output not found".into()));
    }
    let file = tokio::fs::File::open(&path).await?;
    let stream = tokio_util::io::ReaderStream::new(file);
    let body = Body::from_stream(stream);
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("video/mp4")),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&format!("attachment; filename=\"{id}.mp4\"")).unwrap(),
            ),
        ],
        body,
    ))
}

fn markdown_summary(clips: &[ClipSelection]) -> String {
    fn escape(value: &str) -> String {
        value
            .chars()
            .flat_map(|c| match c {
                '\n' | '\r' => " ".to_string().chars().collect::<Vec<_>>(),
                '\\' | '*' | '_' | '[' | ']' | '`' | '<' | '>' | '#' => vec!['\\', c],
                _ => vec![c],
            })
            .collect()
    }
    let mut summary = String::from("## Clips\n\n");
    for (i, clip) in clips.iter().enumerate() {
        let people = if clip.performers.is_empty() {
            "Unknown performer".into()
        } else {
            clip.performers
                .iter()
                .map(|p| escape(p))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let title = clip
            .title
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or("Untitled");
        let mut chars = title.chars();
        let truncated: String = chars.by_ref().take(100).collect();
        let title = if chars.next().is_some() {
            format!("{}…", truncated.trim_end())
        } else {
            truncated
        };
        let url = clip
            .alexandria_url
            .replace('>', "%3E")
            .replace('<', "%3C")
            .replace(' ', "%20")
            .replace('\n', "")
            .replace('\r', "");
        if url.is_empty() {
            summary.push_str(&format!("{}. {} — {}\n", i + 1, escape(&title), people));
        } else {
            summary.push_str(&format!(
                "{}. [{}](<{}>) — {}\n",
                i + 1,
                escape(&title),
                url,
                people
            ));
        }
    }
    summary
}

pub async fn download_summary(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let path = state.config.output_dir.join(format!("{id}.md"));
    if !path.exists() {
        return Err(crate::error::ApiError::NotFound("summary not found".into()));
    }
    let bytes = tokio::fs::read(path).await?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/markdown; charset=utf-8"),
            ),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&format!("attachment; filename=\"{id}.md\"")).unwrap(),
            ),
        ],
        bytes,
    ))
}
