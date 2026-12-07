use color_eyre::eyre::bail;
use serde::Serialize;
use sqlx::SqlitePool;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct ProjectListResponse {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub revision: i64,
}

#[derive(Debug, Serialize)]
pub struct ProjectDetailsResponse {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub revision: i64,
    pub draft_version: i64,
    pub draft_json: String,

    pub render_id: Option<String>,
    pub render_error: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveProjectError {
    #[error("project {0} not found")]
    NotFound(Uuid),

    #[error("project revision does not match")]
    RevisionConflict,

    #[error("database error while saving project")]
    Database(#[from] sqlx::Error),
}

#[derive(Clone)]
pub struct Database {
    db: SqlitePool,
}

impl Database {
    pub fn new(db: SqlitePool) -> Self {
        Database { db }
    }

    pub async fn migrate(&self) -> sqlx::Result<()> {
        sqlx::migrate!("./migrations").run(&self.db).await?;
        Ok(())
    }

    pub async fn list_projects(&self) -> sqlx::Result<Vec<ProjectListResponse>> {
        sqlx::query_as!(
            ProjectListResponse,
            "
            SELECT id, name, created_at, updated_at, revision
            FROM projects
            ORDER BY updated_at DESC"
        )
        .fetch_all(&self.db)
        .await
    }

    pub async fn create_new_project(
        &self,
        name: &str,
        description: Option<&str>,
    ) -> sqlx::Result<Uuid> {
        let id = Uuid::new_v4();
        let id_string = id.to_string();

        sqlx::query!(
            "INSERT INTO projects (id, name, description, draft_json)
            VALUES ($1, $2, $3, '{}')",
            &id_string,
            name,
            description
        )
        .execute(&self.db)
        .await?;

        Ok(id)
    }

    pub async fn get_project(&self, id: Uuid) -> sqlx::Result<ProjectDetailsResponse> {
        let id_string = id.to_string();
        sqlx::query_as!(
            ProjectDetailsResponse,
            "SELECT * FROM projects WHERE id = $1",
            id_string
        )
        .fetch_one(&self.db)
        .await
    }

    pub async fn save_project(
        &self,
        id: Uuid,
        project_data: serde_json::Value,
        revision: i64,
    ) -> Result<i64, SaveProjectError> {
        let id_string = id.to_string();
        let json = serde_json::to_string(&project_data).unwrap();
        let new_revision = sqlx::query_scalar!(
            "
            UPDATE projects SET 
                draft_json = $1,
                revision = revision + 1
            WHERE id = $2 AND revision = $3
            RETURNING revision
        ",
            &json,
            &id_string,
            revision
        )
        .fetch_optional(&self.db)
        .await?;

        match new_revision {
            Some(rev) => Ok(rev),
            None => {
                let count =
                    sqlx::query_scalar!("SELECT count(*) FROM projects WHERE id = $1", &id_string)
                        .fetch_one(&self.db)
                        .await?;
                let project_exists = count != 0;
                if project_exists {
                    Err(SaveProjectError::RevisionConflict)
                } else {
                    Err(SaveProjectError::NotFound(id))
                }
            }
        }
    }

    pub async fn delete_project(&self, id: Uuid) -> sqlx::Result<()> {
        sqlx::query!("DELETE FROM projects WHERE id = $1", &id.to_string())
            .execute(&self.db)
            .await?;
        Ok(())
    }
}
