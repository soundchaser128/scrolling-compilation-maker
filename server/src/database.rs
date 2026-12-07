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
            "SELECT id, name, created_at, updated_at, revision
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
        new_name: Option<&str>,
        new_description: Option<&str>,
        revision: i64,
    ) -> Result<i64, SaveProjectError> {
        let id_string = id.to_string();
        let json = serde_json::to_string(&project_data).unwrap();
        let new_revision = sqlx::query_scalar!(
            "
            UPDATE projects SET 
                draft_json = $1,
                revision = revision + 1,
                name = coalesce($4, name),
                description = coalesce($5, description)
            WHERE id = $2 AND revision = $3
            RETURNING revision
        ",
            &json,
            &id_string,
            revision,
            new_name,
            new_description,
        )
        .fetch_optional(&self.db)
        .await?;

        self.checked_revision(id, new_revision).await
    }

    pub async fn delete_project(&self, id: Uuid, revision: i64) -> Result<(), SaveProjectError> {
        let deleted = sqlx::query_scalar!(
            "DELETE FROM projects WHERE id = $1 AND revision = $2 RETURNING revision",
            id.to_string(),
            revision,
        )
        .fetch_optional(&self.db)
        .await?;

        self.checked_revision(id, deleted).await?;

        Ok(())
    }

    pub async fn record_render(
        &self,
        id: Uuid,
        revision: i64,
        render_id: Uuid,
    ) -> Result<i64, SaveProjectError> {
        let new_revision = sqlx::query_scalar!(
            "UPDATE projects SET render_id = $1, render_error = NULL, revision = revision + 1
             WHERE id = $2 AND revision = $3 RETURNING revision",
            render_id.to_string(),
            id.to_string(),
            revision,
        )
        .fetch_optional(&self.db)
        .await?;

        self.checked_revision(id, new_revision).await
    }

    pub async fn record_render_error(
        &self,
        id: Uuid,
        render_id: Uuid,
        error: &str,
    ) -> sqlx::Result<()> {
        sqlx::query!(
            "UPDATE projects SET render_error = $1 WHERE id = $2 AND render_id = $3",
            error,
            id.to_string(),
            render_id.to_string()
        )
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn latest_render_error(
        &self,
        render_id: Uuid,
    ) -> sqlx::Result<Option<Option<String>>> {
        sqlx::query_scalar!(
            "SELECT render_error FROM projects WHERE render_id = $1",
            render_id.to_string()
        )
        .fetch_optional(&self.db)
        .await
    }

    async fn checked_revision(
        &self,
        id: Uuid,
        revision: Option<i64>,
    ) -> Result<i64, SaveProjectError> {
        if let Some(revision) = revision {
            return Ok(revision);
        }

        let exists = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE id = $1)",
            id.to_string()
        )
        .fetch_one(&self.db)
        .await?;
        if exists == 1 {
            Err(SaveProjectError::RevisionConflict)
        } else {
            Err(SaveProjectError::NotFound(id))
        }
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::Result;
    use serde_json::json;
    use sqlx::SqlitePool;

    use crate::database::Database;

    #[sqlx::test]
    async fn test_save_project(pool: SqlitePool) -> Result<()> {
        let db = Database::new(pool);
        let id = db.create_new_project("Demo", None).await?;
        let details = db.get_project(id).await?;
        assert_eq!(details.name, "Demo");
        assert_eq!(details.description, None);

        db.save_project(
            id,
            json!({}),
            Some("Demo 2"),
            Some("description"),
            details.revision,
        )
        .await?;

        let details = db.get_project(id).await?;
        assert_eq!(details.name, "Demo 2");
        assert_eq!(details.description, Some("description".into()));

        db.save_project(id, json!({"type": "result"}), None, None, details.revision)
            .await?;

        let details = db.get_project(id).await?;
        assert_eq!(details.name, "Demo 2");
        assert_eq!(details.description, Some("description".into()));

        Ok(())
    }
}
