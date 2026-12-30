use crate::domain::{DailyTaskSource, DailyTaskSummary};
use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};

pub struct MorningStore {
    pool: PgPool,
    bot_id: i64,
}

pub struct MorningReport {
    pub groups: Vec<i64>,
    pub user_id: i64,
    pub recipient: i64,
    pub tomorrow: Vec<DailyTaskSummary>,
    pub yesterday: Vec<DailyTaskSummary>,
}

impl MorningStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool, bot_id: 0 }
    }

    pub fn for_bot(mut self, bot_id: i64) -> Self {
        self.bot_id = bot_id;
        self
    }

    pub async fn sweep(&self) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE reminder_tasks SET selected_until=NULL WHERE selected_until <= statement_timestamp()")
            .execute(&self.pool).await?;
        let mut tx = self.pool.begin().await?;
        let instant = super::maintenance::now(&mut tx).await?;
        super::maintenance::expire_completed_reminders(&mut tx, None, instant).await?;
        // Both tables share parent locks. Acquire their union in stable order
        // before preserving either table, avoiding cross-table lock inversions.
        sqlx::query("SELECT t.id FROM tasks t WHERE EXISTS(SELECT 1 FROM daily_tasks d WHERE d.task_id=t.id AND d.expires_at <= $1) OR EXISTS(SELECT 1 FROM tomorrow_tasks d WHERE d.task_id=t.id AND d.expires_at <= $1) ORDER BY t.id FOR UPDATE")
            .bind(instant).fetch_all(&mut *tx).await?;
        super::maintenance::expire_picks(&mut tx, "tomorrow_tasks", None, None, instant).await?;
        super::maintenance::expire_picks(&mut tx, "daily_tasks", None, None, instant).await?;
        tx.commit().await?;
        super::maintenance::prepare_scheduled_at(&self.pool, instant).await?;
        super::maintenance::prepare_reminders_at(&self.pool, instant).await?;
        sqlx::query("UPDATE morning_offers SET state = 'expired' WHERE state IN ('pending', 'ready') AND valid_until <= statement_timestamp()")
            .execute(&self.pool).await?;
        Ok(())
    }

    /// Apply all currently due groups for one user before attempting delivery.
    /// Ready groups can retry the report without restoring any removed picks.
    pub async fn claim(&self) -> Result<Option<MorningReport>, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        let instant = super::maintenance::now(&mut tx).await?;
        let owner: Option<(i64, i64)> = sqlx::query_as(
            "SELECT o.user_id, u.telegram_id FROM morning_offers o JOIN users u ON u.id=o.user_id
             WHERE o.state IN ('pending', 'ready') AND o.due_at <= $1
               AND o.valid_until > $1 AND o.next_attempt_at <= $1
             ORDER BY o.due_at, o.id LIMIT 1 FOR NO KEY UPDATE OF o SKIP LOCKED",
        )
        .bind(instant)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((user_id, recipient)) = owner else {
            return Ok(None);
        };
        let groups: Vec<(i64, String, bool)> = sqlx::query_as(
            "SELECT id, timezone, state='pending' FROM morning_offers
             WHERE user_id=$1 AND state IN ('pending', 'ready') AND due_at <= $2
               AND valid_until > $2 AND next_attempt_at <= $2
             ORDER BY due_at, id FOR NO KEY UPDATE SKIP LOCKED",
        )
        .bind(user_id)
        .bind(instant)
        .fetch_all(&mut *tx)
        .await?;
        let pending: Vec<_> = groups
            .iter()
            .filter(|group| group.2)
            .map(|group| group.0)
            .collect();
        // Match the task locks used by Mini App edits and rollover, in stable order
        // across timezone groups. Recheck ownership and completion on selection.
        sqlx::query(
            "SELECT t.id FROM tasks t JOIN categories c ON c.id=t.category_id
            WHERE c.user_id=$2 AND EXISTS(SELECT 1 FROM morning_offer_items i
                WHERE i.offer_id=ANY($1) AND i.task_id=t.id) ORDER BY t.id FOR UPDATE OF t",
        )
        .bind(&pending)
        .bind(user_id)
        .fetch_all(&mut *tx)
        .await?;
        for (id, timezone, apply) in &groups {
            if *apply {
                apply_group(&mut tx, *id, user_id, timezone, instant).await?;
            }
        }
        let ids: Vec<_> = groups.into_iter().map(|group| group.0).collect();
        sqlx::query("UPDATE morning_offers SET state='ready', next_attempt_at=$2::timestamptz + interval '5 minutes' WHERE id=ANY($1)")
            .bind(&ids).bind(instant).execute(&mut *tx).await?;
        tx.commit().await?;

        let reminders: Vec<(i64, String, String, DateTime<Utc>)> = sqlx::query_as(
            "SELECT DISTINCT r.id, r.description || ' — ' || to_char(r.due_at AT TIME ZONE r.timezone, CASE WHEN r.all_day THEN 'YYYY-MM-DD' ELSE 'YYYY-MM-DD HH24:MI' END) || CASE WHEN r.all_day THEN ' (All day)' ELSE '' END || ' (' || r.timezone || ')', i.kind, r.due_at
             FROM morning_offer_reminder_items i JOIN reminder_tasks r ON r.id=i.reminder_id
             WHERE i.offer_id=ANY($1) AND r.user_id=$2 AND NOT r.completed
               AND r.due_at=i.due_at AND r.timezone=i.timezone AND r.all_day=i.all_day
               AND ((i.kind='tomorrow' AND r.selected_until IS NULL AND (r.due_at AT TIME ZONE r.timezone)::date = (statement_timestamp() AT TIME ZONE r.timezone)::date + 1)
                 OR (i.kind='yesterday' AND (r.due_at AT TIME ZONE r.timezone)::date = (statement_timestamp() AT TIME ZONE r.timezone)::date - 1))
             ORDER BY r.due_at, r.id")
            .bind(&ids).bind(user_id).fetch_all(&self.pool).await?;
        let mut report = MorningReport {
            groups: ids,
            user_id,
            recipient,
            tomorrow: Vec::new(),
            yesterday: Vec::new(),
        };
        for (task_id, task, kind, _) in reminders {
            let item = DailyTaskSummary {
                source: DailyTaskSource::Reminder,
                task_id,
                category_id: None,
                category: "⏰ Reminders".into(),
                task,
                subtask: None,
                completed: false,
            };
            if kind == "tomorrow" {
                report.tomorrow.push(item);
            } else {
                report.yesterday.push(item);
            }
        }
        Ok(Some(report))
    }

    pub async fn sent(&self, groups: &[i64]) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE morning_offers SET state='sent' WHERE id=ANY($1) AND state='ready'")
            .bind(groups)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn offset(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT COALESCE((SELECT next_update_id FROM bot_poll_offsets WHERE bot_id = $1), 0)",
        )
        .bind(self.bot_id)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn advance(&self, offset: i64) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO bot_poll_offsets (bot_id, next_update_id) VALUES ($1, $2) ON CONFLICT (bot_id) DO UPDATE SET next_update_id = GREATEST(bot_poll_offsets.next_update_id, EXCLUDED.next_update_id)")
            .bind(self.bot_id)
            .bind(offset)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

async fn apply_group(
    connection: &mut PgConnection,
    id: i64,
    user_id: i64,
    timezone: &str,
    instant: DateTime<Utc>,
) -> Result<(), sqlx::Error> {
    // Preserve replaced expired picks before adding the new day's work.
    let tasks: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT task_id FROM morning_offer_items WHERE offer_id=$1 ORDER BY task_id",
    )
    .bind(id)
    .fetch_all(&mut *connection)
    .await?;
    for task in tasks {
        super::maintenance::expire_picks(
            connection,
            "daily_tasks",
            Some(user_id),
            Some(task),
            instant,
        )
        .await?;
    }
    let reset = crate::planning::daily_reset(super::maintenance::timezone(timezone)?, instant);
    sqlx::query(
        "INSERT INTO daily_tasks(task_id, subtask_id, expires_at, timezone)
          SELECT t.id, i.subtask_id, $4, $3
         FROM morning_offer_items i JOIN tasks t ON t.id = i.task_id JOIN categories c ON c.id = t.category_id
         WHERE i.offer_id = $1 AND c.user_id = $2 AND NOT t.completed
           AND (i.subtask_id = '' OR EXISTS (SELECT 1 FROM jsonb_array_elements(t.subtasks) s
               WHERE s->>'id' = i.subtask_id AND NOT (s->>'completed')::boolean))
         ORDER BY t.id, i.subtask_id
         ON CONFLICT(task_id, subtask_id) DO UPDATE SET expires_at = EXCLUDED.expires_at, timezone = EXCLUDED.timezone
         WHERE daily_tasks.expires_at <= statement_timestamp()")
        .bind(id).bind(user_id).bind(timezone).bind(reset).execute(&mut *connection).await?;
    sqlx::query(
        "UPDATE scheduled_occurrences o SET selected = true
         FROM morning_offer_scheduled_items i, scheduled_tasks s
         WHERE i.offer_id = $1 AND i.occurrence_id = o.id
             AND s.id = o.scheduled_task_id AND s.user_id = $2
             AND NOT o.selected AND NOT o.hidden AND NOT o.completed
             AND o.expires_at > statement_timestamp()",
    )
    .bind(id)
    .bind(user_id)
    .execute(&mut *connection)
    .await?;
    let reminders: Vec<(i64, DateTime<Utc>, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT r.id,r.due_at,r.timezone,m.valid_until FROM reminder_tasks r
         JOIN morning_offer_reminder_items i ON i.reminder_id=r.id
         JOIN morning_offers m ON m.id=i.offer_id
         WHERE i.offer_id=$1 AND i.kind='today' AND r.user_id=$2 AND NOT r.completed
             AND r.due_at=i.due_at AND r.timezone=i.timezone AND r.all_day=i.all_day AND r.selected_until IS NULL
         ORDER BY r.id FOR UPDATE OF r",
    )
    .bind(id)
    .bind(user_id)
    .fetch_all(&mut *connection)
    .await?;
    for (reminder, event, timezone, until) in reminders {
        let zone = super::maintenance::timezone(&timezone)?;
        let expiry = crate::planning::at(
            zone,
            event.with_timezone(&zone).date_naive().succ_opt().unwrap(),
            2,
        )
        .min(until);
        sqlx::query("UPDATE reminder_tasks SET selected_until=$2 WHERE id=$1")
            .bind(reminder)
            .bind(expiry)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}
