use std::sync::Arc;

use color_eyre::Result;
use color_eyre::eyre::bail;
use reqwest::{Client, Url};
use serde::Deserialize;
use tracing::info;

use crate::source::{ClipOrder, FetchFilesParams, MediaSource, Page, Pagination};
use crate::types::{MediaFile, PageResponse};

#[derive(Clone)]
pub struct AlexandriaMediaSource {
    api_url: Arc<str>,
    client: Client,
}

impl AlexandriaMediaSource {
    pub fn new(api_url: String) -> Self {
        Self {
            api_url: api_url.into(),
            client: Client::new(),
        }
    }
}

impl MediaSource for AlexandriaMediaSource {
    #[tracing::instrument(skip(self), fields(page = pagination.page, size = pagination.size), err)]
    async fn fetch_files(
        &self,
        params: FetchFilesParams,
        pagination: Pagination,
    ) -> Result<Page<MediaFile>> {
        info!("fetching files");
        let query = params
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty());
        let order = match (params.order, query) {
            (ClipOrder::Relevance, None) => ClipOrder::Newest,
            (order, _) => order,
        };
        let mut url = Url::parse(&self.api_url)?;
        url.set_path("/api/file");
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair(
                "sort",
                match order {
                    ClipOrder::Relevance => "relevance",
                    ClipOrder::Newest => "seqId,desc",
                    ClipOrder::Popularity => "popularity,desc",
                },
            );
            pairs.append_pair("fileType", "video");
            pairs.append_pair("page", &pagination.page.to_string());
            pairs.append_pair("size", &pagination.size.to_string());
            pairs.append_pair("withTags", "true");
            if let Some(query) = query {
                pairs.append_pair("query", query);
            }
            if let Some(category) = params
                .category
                .as_deref()
                .map(str::trim)
                .filter(|c| !c.is_empty())
            {
                pairs.append_pair("category", category);
            }
            if params.with_images {
                pairs.append_pair("fileType", "image");
            }
            if let Some(orientation) = params.orientation.as_api_param() {
                pairs.append_pair("orientation", orientation);
            }
            if let Some(duration) = params.max_duration_seconds {
                pairs.append_pair("maxDurationSeconds", &duration.to_string());
            }
            for person in &params.people {
                pairs.append_pair("person", person);
            }
            for tag in &params.tags {
                pairs.append_pair("tag", tag);
            }
        }
        info!(url = url.as_str(), "sending request");

        let response = self.client.get(url).send().await?;
        if !response.status().is_success() {
            bail!(
                "API request failed with status {}: {}",
                response.status(),
                response.text().await.unwrap_or_default()
            );
        }
        let response: PageResponse<MediaFile> = response.json().await?;
        let page = response.page;
        Ok(Page {
            content: response.content,
            page: page.number,
            first: page.number == 0,
            last: page.number.saturating_add(1) >= page.total_pages,
            total_pages: page.total_pages,
            size: page.size,
        })
    }

    #[tracing::instrument(skip(self), err)]
    async fn fetch_people(&self, prefix: Option<&str>) -> Result<Vec<String>> {
        info!("fetching people");
        let mut url = Url::parse(&format!("{}/api/people/autocomplete", self.api_url))?;
        if let Some(prefix) = prefix {
            url.query_pairs_mut().append_pair("query", prefix);
        }
        let people: Vec<PersonResponse> = self.client.get(url).send().await?.json().await?;
        Ok(people.into_iter().map(|p| p.name).collect())
    }

    #[tracing::instrument(skip(self), err)]
    async fn fetch_tags(&self, prefix: Option<&str>) -> Result<Vec<String>> {
        info!("fetching tags");
        let mut url = Url::parse(&format!("{}/api/tag", self.api_url))?;
        if let Some(prefix) = prefix {
            url.query_pairs_mut().append_pair("query", prefix);
        }
        let tags: Vec<TagCompletion> = self.client.get(url).send().await?.json().await?;
        Ok(tags.into_iter().map(|t| t.full_name()).collect())
    }
}

#[derive(Deserialize)]
struct PersonResponse {
    name: String,
}

#[derive(Deserialize)]
struct TagCompletion {
    name: String,
    category: Option<String>,
}

impl TagCompletion {
    fn full_name(&self) -> String {
        if let Some(category) = &self.category {
            format!("{}:{}", category, self.name)
        } else {
            self.name.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::extract::{RawQuery, State};
    use axum::routing::get;
    use axum::{Json, Router};
    use serde_json::json;
    use tokio::sync::Mutex;
    use uuid::Uuid;

    use super::*;
    use crate::types::Orientation;

    type Requests = Arc<Mutex<Vec<Vec<(String, String)>>>>;

    async fn files(
        State(requests): State<Requests>,
        RawQuery(query): RawQuery,
    ) -> Json<serde_json::Value> {
        let url = Url::parse(&format!("http://localhost/?{}", query.unwrap_or_default())).unwrap();
        let pairs: Vec<_> = url.query_pairs().into_owned().collect();
        requests.lock().await.push(pairs);
        Json(json!({
            "content": [
                {"id": Uuid::from_u128(2), "fileType": "video", "duration": 12_000,
                 "mimeType": "video/mp4", "popularity": 0.0, "seqId": 2, "slug": "clip"},
                {"id": Uuid::from_u128(1), "fileType": "video", "duration": 35_000,
                 "mimeType": "video/mp4", "popularity": 0.0, "seqId": 1, "slug": "clip"}
            ],
            "page": {"size": 2, "number": 2, "totalElements": 6, "totalPages": 3}
        }))
    }

    #[tokio::test]
    async fn forwards_filters_and_pagination_and_returns_alexandrias_page() {
        let requests = Requests::default();
        let app = Router::new()
            .route("/api/file", get(files))
            .with_state(requests.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let source = AlexandriaMediaSource::new(base_url);

        let page = source
            .fetch_files(
                FetchFilesParams {
                    max_duration_seconds: Some(30.5),
                    orientation: Orientation::Portrait,
                    tags: vec!["tag".into()],
                    people: vec!["Alice".into(), "Bob".into()],
                    with_images: true,
                    category: Some("independent".into()),
                    query: Some("two words & punctuation".into()),
                    order: ClipOrder::Relevance,
                },
                Pagination { page: 2, size: 2 },
            )
            .await
            .unwrap();

        assert_eq!(
            page.content
                .iter()
                .map(|file| file.seq_id)
                .collect::<Vec<_>>(),
            [2, 1]
        );
        assert_eq!((page.page, page.size, page.total_pages), (2, 2, 3));
        assert!(!page.first && page.last);

        let recorded = requests.lock().await;
        assert_eq!(recorded.len(), 1);
        for (key, value) in [
            ("tag", "tag"),
            ("person", "Alice"),
            ("person", "Bob"),
            ("orientation", "Portrait"),
            ("fileType", "video"),
            ("fileType", "image"),
            ("category", "independent"),
            ("maxDurationSeconds", "30.5"),
            ("query", "two words & punctuation"),
            ("sort", "relevance"),
            ("page", "2"),
            ("size", "2"),
        ] {
            assert!(recorded[0].contains(&(key.into(), value.into())));
        }
        server.abort();
    }
}
