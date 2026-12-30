use async_trait::async_trait;
use sqlx::PgPool;

use super::is_foreign_key_violation;
use crate::domain::information::{InformationEntry, InformationFolder, InformationLibrary};

pub(crate) enum InformationDaoError {
    FolderNotEmpty,
    Storage,
}

impl From<sqlx::Error> for InformationDaoError {
    fn from(_: sqlx::Error) -> Self {
        // Database diagnostics can contain user-supplied labels or row data.
        Self::Storage
    }
}

#[async_trait]
pub(crate) trait InformationDao: Send + Sync {
    async fn list(&self) -> Result<InformationLibrary, InformationDaoError>;
    async fn create_folder(
        &self,
        parent_id: Option<i64>,
        name: &str,
    ) -> Result<Option<InformationFolder>, InformationDaoError>;
    async fn rename_folder(
        &self,
        id: i64,
        name: &str,
    ) -> Result<Option<InformationFolder>, InformationDaoError>;
    async fn delete_folder(&self, id: i64) -> Result<bool, InformationDaoError>;
    async fn read_value(&self, id: i64) -> Result<Option<Vec<u8>>, InformationDaoError>;
    async fn save_entry(
        &self,
        id: Option<i64>,
        folder_id: i64,
        title: &str,
        value: &[u8],
    ) -> Result<Option<InformationEntry>, InformationDaoError>;
    async fn delete_entry(&self, id: i64) -> Result<bool, InformationDaoError>;
}

impl From<(i64, Option<i64>, String)> for InformationFolder {
    fn from((id, parent_id, name): (i64, Option<i64>, String)) -> Self {
        Self {
            id,
            parent_id,
            name,
        }
    }
}

impl From<(i64, i64, String)> for InformationEntry {
    fn from((id, folder_id, title): (i64, i64, String)) -> Self {
        Self {
            id,
            folder_id,
            title,
        }
    }
}

pub(crate) struct PgInformationDao {
    pool: PgPool,
    user_id: i64,
}

impl PgInformationDao {
    pub fn new(pool: PgPool, user_id: i64) -> Self {
        Self { pool, user_id }
    }
}

#[async_trait]
impl InformationDao for PgInformationDao {
    async fn list(&self) -> Result<InformationLibrary, InformationDaoError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await?;
        let folders = sqlx::query_as::<_, (i64, Option<i64>, String)>(
            "SELECT id, parent_id, name FROM information_folders WHERE user_id = $1 ORDER BY id",
        )
        .bind(self.user_id)
        .fetch_all(&mut *tx)
        .await?;
        let entries = sqlx::query_as::<_, (i64, i64, String)>(
            "SELECT id, folder_id, title FROM information_entries WHERE user_id = $1 ORDER BY id",
        )
        .bind(self.user_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(InformationLibrary {
            folders: folders.into_iter().map(Into::into).collect(),
            entries: entries.into_iter().map(Into::into).collect(),
        })
    }

    async fn create_folder(
        &self,
        parent_id: Option<i64>,
        name: &str,
    ) -> Result<Option<InformationFolder>, InformationDaoError> {
        let result = sqlx::query_as::<_, (i64, Option<i64>, String)>(
            "INSERT INTO information_folders (user_id, parent_id, name)
             SELECT $1, $2, $3
             WHERE $2 IS NULL OR EXISTS (
                 SELECT 1 FROM information_folders
                 WHERE user_id = $1 AND id = $2 AND parent_id IS NULL
             )
             RETURNING id, parent_id, name",
        )
        .bind(self.user_id)
        .bind(parent_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await;
        Ok(optional_destination(result)?.map(Into::into))
    }

    async fn rename_folder(
        &self,
        id: i64,
        name: &str,
    ) -> Result<Option<InformationFolder>, InformationDaoError> {
        let row = sqlx::query_as::<_, (i64, Option<i64>, String)>(
            "UPDATE information_folders SET name = $3 WHERE user_id = $1 AND id = $2
             RETURNING id, parent_id, name",
        )
        .bind(self.user_id)
        .bind(id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(Into::into))
    }

    async fn delete_folder(&self, id: i64) -> Result<bool, InformationDaoError> {
        let result = sqlx::query("DELETE FROM information_folders WHERE user_id = $1 AND id = $2")
            .bind(self.user_id)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|error| {
                if is_foreign_key_violation(&error) {
                    return InformationDaoError::FolderNotEmpty;
                }
                error.into()
            })?;
        Ok(result.rows_affected() != 0)
    }

    async fn read_value(&self, id: i64) -> Result<Option<Vec<u8>>, InformationDaoError> {
        Ok(sqlx::query_scalar(
            "SELECT value FROM information_entries
             WHERE user_id = $1 AND id = $2 AND NOT needs_decryption",
        )
        .bind(self.user_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    async fn save_entry(
        &self,
        id: Option<i64>,
        folder_id: i64,
        title: &str,
        value: &[u8],
    ) -> Result<Option<InformationEntry>, InformationDaoError> {
        let query = match id {
            Some(_) => {
                "UPDATE information_entries AS entry
                 SET folder_id = folder.id, title = $3, value = $4
                 FROM information_folders AS folder
                 WHERE folder.user_id = $1 AND folder.id = $2
                   AND entry.user_id = $1 AND entry.id = $5 AND NOT entry.needs_decryption
                 RETURNING entry.id, entry.folder_id, entry.title"
            }
            None => {
                "INSERT INTO information_entries (user_id, folder_id, title, value)
                 SELECT $1, id, $3, $4 FROM information_folders WHERE user_id = $1 AND id = $2
                 RETURNING id, folder_id, title"
            }
        };
        let query = sqlx::query_as::<_, (i64, i64, String)>(query)
            .bind(self.user_id)
            .bind(folder_id)
            .bind(title)
            .bind(value);
        let result = match id {
            Some(id) => query.bind(id).fetch_optional(&self.pool).await,
            None => query.fetch_optional(&self.pool).await,
        };
        Ok(optional_destination(result)?.map(Into::into))
    }

    async fn delete_entry(&self, id: i64) -> Result<bool, InformationDaoError> {
        let result = sqlx::query("DELETE FROM information_entries WHERE user_id = $1 AND id = $2")
            .bind(self.user_id)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() != 0)
    }
}

// The destination can be deleted concurrently after the query finds it.
fn optional_destination<T>(
    result: Result<Option<T>, sqlx::Error>,
) -> Result<Option<T>, InformationDaoError> {
    match result {
        Err(error) if is_foreign_key_violation(&error) => Ok(None),
        result => Ok(result?),
    }
}
