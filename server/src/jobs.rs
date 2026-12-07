use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub enum JobState {
    Queued,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct JobStatus {
    pub state: JobState,
    pub progress_us: Arc<AtomicU64>,
    pub duration_secs: u32,
    pub output_path: Option<PathBuf>,
    pub error: Option<String>,
    pub preview: bool,
    pub cancel: CancellationToken,
}

impl JobStatus {
    fn new(preview: bool) -> Self {
        Self {
            state: JobState::Queued,
            progress_us: Arc::new(AtomicU64::new(0)),
            duration_secs: 60,
            output_path: None,
            error: None,
            preview,
            cancel: CancellationToken::new(),
        }
    }
}

#[derive(Default)]
pub struct JobRegistry {
    jobs: Mutex<HashMap<Uuid, Arc<Mutex<JobStatus>>>>,
}

impl JobRegistry {
    pub async fn create(&self, preview: bool) -> (Uuid, Arc<Mutex<JobStatus>>) {
        let id = Uuid::new_v4();
        let status = Arc::new(Mutex::new(JobStatus::new(preview)));
        self.jobs.lock().await.insert(id, status.clone());
        (id, status)
    }

    pub async fn remove(&self, id: Uuid) {
        self.jobs.lock().await.remove(&id);
    }

    pub async fn get(&self, id: Uuid) -> Option<Arc<Mutex<JobStatus>>> {
        self.jobs.lock().await.get(&id).cloned()
    }
}
