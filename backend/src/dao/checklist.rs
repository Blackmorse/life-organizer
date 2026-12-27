use super::DaoError;
use crate::domain::{Checklist, ChecklistInput, ReminderChecklist};
use sqlx::{PgPool, types::Json};

#[derive(Clone)]
pub struct PgChecklistDao {
    pool: PgPool,
    user_id: i64,
}

impl PgChecklistDao {
    pub fn new(pool: PgPool, user_id: i64) -> Self {
        Self { pool, user_id }
    }

    pub async fn list(&self) -> Result<Vec<Checklist>, DaoError> {
        let rows = sqlx::query_as::<_, (i64, String, Vec<String>)>(
            "SELECT id, name, items FROM checklists WHERE user_id=$1 ORDER BY id",
        )
        .bind(self.user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, name, items)| Checklist {
                id,
                details: ChecklistInput { name, items },
            })
            .collect())
    }

    pub async fn save(
        &self,
        id: Option<i64>,
        details: ChecklistInput,
    ) -> Result<Option<Checklist>, DaoError> {
        let id = if let Some(id) = id {
            sqlx::query_scalar(
                "UPDATE checklists SET name=$2, items=$3 WHERE user_id=$1 AND id=$4 RETURNING id",
            )
            .bind(self.user_id)
            .bind(&details.name)
            .bind(&details.items)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
        } else {
            Some(
                sqlx::query_scalar(
                    "INSERT INTO checklists(user_id, name, items) VALUES($1, $2, $3) RETURNING id",
                )
                .bind(self.user_id)
                .bind(&details.name)
                .bind(&details.items)
                .fetch_one(&self.pool)
                .await?,
            )
        };
        Ok(id.map(|id| Checklist { id, details }))
    }

    pub async fn delete(&self, id: i64) -> Result<bool, DaoError> {
        Ok(
            sqlx::query("DELETE FROM checklists WHERE user_id=$1 AND id=$2")
                .bind(self.user_id)
                .bind(id)
                .execute(&self.pool)
                .await?
                .rows_affected()
                > 0,
        )
    }

    pub async fn attach(
        &self,
        reminder_id: i64,
        checklist_id: i64,
    ) -> Result<Option<ReminderChecklist>, DaoError> {
        // Lock the two parents before copying, so concurrent deletion cannot race the FKs.
        let row = sqlx::query_scalar::<_, Json<ReminderChecklist>>(
            "WITH owned AS (
                SELECT r.id AS reminder_id, c.id AS checklist_id, c.name, c.items
                FROM reminder_tasks r CROSS JOIN checklists c
                WHERE r.user_id=$1 AND c.user_id=$1 AND r.id=$2 AND c.id=$3
                FOR KEY SHARE OF r, c
            )
            INSERT INTO reminder_checklists(reminder_id, checklist_id, name, items)
            SELECT reminder_id, checklist_id, name, items FROM owned
            ON CONFLICT (reminder_id) DO UPDATE SET checklist_id=EXCLUDED.checklist_id
                WHERE reminder_checklists.checklist_id=EXCLUDED.checklist_id
            RETURNING to_jsonb(reminder_checklists)",
        )
        .bind(self.user_id)
        .bind(reminder_id)
        .bind(checklist_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|Json(checklist)| checklist))
    }

    pub async fn detach(&self, reminder_id: i64, attachment_id: i64) -> Result<bool, DaoError> {
        Ok(sqlx::query(
            "DELETE FROM reminder_checklists c USING reminder_tasks r
             WHERE c.reminder_id=r.id AND r.user_id=$1 AND r.id=$2 AND c.id=$3",
        )
        .bind(self.user_id)
        .bind(reminder_id)
        .bind(attachment_id)
        .execute(&self.pool)
        .await?
        .rows_affected()
            > 0)
    }

    pub async fn check(
        &self,
        reminder_id: i64,
        attachment_id: i64,
        index: i32,
        checked: bool,
    ) -> Result<Option<ReminderChecklist>, DaoError> {
        let row = sqlx::query_scalar::<_, Json<ReminderChecklist>>(
            "UPDATE reminder_checklists c SET checked=CASE
                WHEN NOT $5 THEN array_remove(c.checked, $4)
                WHEN $4=ANY(c.checked) THEN c.checked
                ELSE array_append(c.checked, $4)
             END
             FROM reminder_tasks r
             WHERE c.reminder_id=r.id AND r.user_id=$1 AND r.id=$2 AND c.id=$3
                AND $4 >= 0 AND $4 < cardinality(c.items)
             RETURNING to_jsonb(c)",
        )
        .bind(self.user_id)
        .bind(reminder_id)
        .bind(attachment_id)
        .bind(index)
        .bind(checked)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|Json(checklist)| checklist))
    }
}
