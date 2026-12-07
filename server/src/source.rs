use color_eyre::Result;
use serde::{Deserialize, Serialize};

use crate::types::{MediaFile, Orientation};

pub mod alexandria;

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipOrder {
    #[default]
    Relevance,
    Newest,
    Popularity,
}

#[derive(Debug)]
pub struct FetchFilesParams {
    pub max_duration_seconds: Option<f64>,
    pub orientation: Orientation,
    pub tags: Vec<String>,
    pub people: Vec<String>,
    pub with_images: bool,
    pub category: Option<String>,
    pub query: Option<String>,
    pub order: ClipOrder,
}

#[derive(Debug, Deserialize)]
pub struct Pagination {
    pub page: u32,
    pub size: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub content: Vec<T>,
    /// Zero-based page number.
    pub page: u32,
    /// are we on the first page?
    pub first: bool,
    /// are we on the last page?
    pub last: bool,
    /// number of total pages in the library for the given request
    pub total_pages: u32,
    /// requested page size
    pub size: u32,
}

#[allow(async_fn_in_trait)]
pub trait MediaSource: Send + Sync {
    async fn fetch_files(
        &self,
        params: FetchFilesParams,
        page: Pagination,
    ) -> Result<Page<MediaFile>>;

    async fn fetch_people(&self, prefix: Option<&str>) -> Result<Vec<String>>;

    async fn fetch_tags(&self, prefix: Option<&str>) -> Result<Vec<String>>;
}
