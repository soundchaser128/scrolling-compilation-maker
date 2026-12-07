use std::collections::BTreeMap;
use std::num::ParseIntError;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::api::clips::ClipCandidate;
use crate::source::ClipOrder;

#[derive(Clone, Debug)]
pub struct AspectRatio {
    pub w: u32,
    pub h: u32,
}

impl AspectRatio {
    pub fn parse(s: &str) -> Result<AspectRatio, String> {
        let (w, h) = s
            .split_once(':')
            .ok_or_else(|| format!("expected W:H format, got '{s}'"))?;
        let w: u32 = w.trim().parse().map_err(|e: ParseIntError| e.to_string())?;
        let h: u32 = h.trim().parse().map_err(|e: ParseIntError| e.to_string())?;
        if w == 0 || h == 0 {
            return Err("aspect ratio components must be > 0".to_string());
        }
        Ok(AspectRatio { w, h })
    }

    /// Given a viewport height, return the crop width for this aspect ratio.
    pub fn crop_width(&self, height: u32) -> u32 {
        let mut w = (height as u64 * self.w as u64 / self.h as u64) as u32;
        w += w % 2; // round up to even
        w
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    Any,
    Portrait,
    Landscape,
    Square,
}

impl Orientation {
    pub fn as_api_param(&self) -> Option<&'static str> {
        match self {
            Orientation::Any => None,
            Orientation::Portrait => Some("Portrait"),
            Orientation::Landscape => Some("Landscape"),
            Orientation::Square => Some("Square"),
        }
    }
}

#[derive(Deserialize)]
pub struct PageResponse<T> {
    pub content: Vec<T>,
    pub page: PageInfo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub size: u32,
    pub number: u32,
    pub total_elements: u64,
    pub total_pages: u32,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FileType {
    Video,
    Image,
    Text,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MediaFile {
    pub id: Uuid,
    pub file_type: FileType,
    pub seq_id: u64,
    pub slug: String,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration: Option<u64>,
    pub mime_type: String,
    pub title: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub people: Vec<Person>,
    pub popularity: f64,
}

#[derive(Deserialize, Debug)]
pub struct Person {
    pub name: String,
}

impl MediaFile {
    pub fn is_image(&self) -> bool {
        matches!(self.file_type, FileType::Image)
    }

    pub fn content_url(&self, base_url: &str) -> String {
        let id = self.id.to_string();
        let first_char = &id[0..1];
        let ext = extension_for_mime(&self.mime_type);
        format!("{base_url}/{first_char}/{id}{ext}")
    }

    pub fn alexandria_url(&self) -> String {
        format!(
            "https://alexandria.soundchaser128.com/library/file/{}/{}?ref=share",
            self.seq_id, self.slug
        )
    }
}

pub fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "video/mp4"
        | "video/x-m4v"
        | "audio/mp4"
        | "video/quicktime"
        | "application/x-matroska"
        | "application/octet-stream" => ".mp4",
        "video/webm" => ".webm",
        "image/jpeg" => ".jpeg",
        "image/png" => ".png",
        "image/gif" => ".gif",
        "image/webp" => ".webp",
        "image/avif" => ".avif",
        _ => ".mp4",
    }
}

pub struct TextOverlay {
    pub text: String,
    pub font_size: u32,
}

pub struct ClipInfo {
    pub uri: String,
    pub scaled_width: u32,
    pub output_width: u32,
    pub start_ms: u64,
    pub end_ms: u64,
    pub overlay: Option<TextOverlay>,
    pub is_image: bool,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollEasing {
    Linear,
    Ease,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    X264,
    Hevc,
    Av1,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Low,
    Medium,
    High,
    VeryHigh,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
}

impl std::fmt::Display for Orientation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Orientation::Any => write!(f, "Any"),
            Orientation::Portrait => write!(f, "Portrait"),
            Orientation::Landscape => write!(f, "Landscape"),
            Orientation::Square => write!(f, "Square"),
        }
    }
}

impl std::fmt::Display for Codec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Codec::X264 => write!(f, "H.264 (x264)"),
            Codec::Hevc => write!(f, "HEVC (x265)"),
            Codec::Av1 => write!(f, "AV1 (SVT-AV1)"),
        }
    }
}

impl std::fmt::Display for Quality {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Quality::Low => write!(f, "Low"),
            Quality::Medium => write!(f, "Medium"),
            Quality::High => write!(f, "High"),
            Quality::VeryHigh => write!(f, "Very High"),
        }
    }
}

impl std::fmt::Display for Effort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Effort::Low => write!(f, "Low"),
            Effort::Medium => write!(f, "Medium"),
            Effort::High => write!(f, "High"),
        }
    }
}

impl std::fmt::Display for ScrollEasing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScrollEasing::Linear => write!(f, "Linear"),
            ScrollEasing::Ease => write!(f, "Ease (smoothstep)"),
        }
    }
}

impl Default for Orientation {
    fn default() -> Self {
        Self::Any
    }
}

impl Default for ScrollEasing {
    fn default() -> Self {
        Self::Linear
    }
}

impl Default for Codec {
    fn default() -> Self {
        Self::X264
    }
}

impl Default for Quality {
    fn default() -> Self {
        Self::Medium
    }
}

impl Default for Effort {
    fn default() -> Self {
        Self::Medium
    }
}

pub const DRAFT_VERSION: i64 = 1;

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProjectDraft {
    pub clips: Option<Vec<ClipCandidate>>,
    pub retained_clips: Vec<ClipCandidate>,
    pub search: Option<DraftSearch>,
    pub clip_pagination: Option<DraftPagination>,
    pub selected: Vec<Uuid>,
    pub starts: BTreeMap<Uuid, u64>,
    pub timing: DraftTiming,
    pub overlay: DraftOverlay,
    pub song: String,
    pub encoding: DraftEncoding,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSearch {
    pub query: String,
    pub tags: Vec<String>,
    pub people: Vec<String>,
    pub orientation: Orientation,
    pub category: String,
    pub order: ClipOrder,
    pub with_images: bool,
    pub max_duration_seconds: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftPagination {
    pub page: u32,
    pub first: bool,
    pub last: bool,
    pub total_pages: u32,
    pub size: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftTiming {
    pub duration_secs: Option<u32>,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub easing: ScrollEasing,
    pub crop: String,
}

impl Default for DraftTiming {
    fn default() -> Self {
        Self {
            duration_secs: Some(60),
            viewport_width: 1920,
            viewport_height: 1080,
            easing: ScrollEasing::Linear,
            crop: String::new(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DraftOverlay {
    #[default]
    None,
    Performers,
    Tags,
}

#[derive(Serialize, Deserialize)]
pub struct DraftEncoding {
    pub codec: Codec,
    pub quality: Quality,
    pub effort: Effort,
    pub gpu: bool,
}

impl Default for DraftEncoding {
    fn default() -> Self {
        Self {
            codec: Codec::X264,
            quality: Quality::Medium,
            effort: Effort::Medium,
            gpu: false,
        }
    }
}
