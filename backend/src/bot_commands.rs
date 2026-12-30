//! Private-chat commands resolve live, user-scoped daily work and backlog.
use crate::{
    dao::{PgBacklogDao, PgDailyDao, PgUserDao},
    morning::MorningBot,
    service::{BacklogService, DailyService, ServiceError},
};
use sqlx::PgPool;
use std::sync::Arc;

pub(crate) const TODAY_COMMAND: &str = "/today";

pub struct BotMessage {
    pub sender: i64,
    pub private_chat: Option<i64>,
    pub text: String,
    pub voice: Option<crate::bot_voice::VoiceMessage>,
}

pub struct BotCommands {
    pool: PgPool,
}

impl BotCommands {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn handle(
        &self,
        message: &BotMessage,
        sender: &(impl MorningBot + ?Sized),
    ) -> Result<(), ServiceError> {
        if message.sender <= 0 || message.private_chat != Some(message.sender) {
            return Ok(());
        }
        let messages = match message.text.split_whitespace().next() {
            Some(TODAY_COMMAND | "/morning") => return self.today(message.sender, sender).await,
            Some("/remind") => {
                let user = PgUserDao::new(self.pool.clone()).get_or_create(message.sender).await?;
                let messages = BacklogService::new(Arc::new(PgBacklogDao::new(self.pool.clone(), user.id)))
                    .current_messages().await?;
                if messages.is_empty() {
                    vec!["No unfinished ordinary tasks outside Tasks of the day. Manage your plan in the Mini App.".into()]
                } else {
                    messages
                }
            }
            Some("/start" | "/help") => vec![
                "Use /today to show your current Tasks of the day, including automatically added morning work. Use /remind to show unfinished ordinary tasks outside today's list, most urgent first. Send a text or voice message to list today's tasks or mark a task/subtask done, for example: 'Mark buy groceries completed'. Include the full name and category if names overlap. Each message is independent. Manage tasks and progress in the Mini App.".into(),
            ],
            _ => return Ok(()),
        };
        sender.send(message.sender, &messages).await?;
        Ok(())
    }

    pub(crate) async fn today(
        &self,
        recipient: i64,
        sender: &(impl MorningBot + ?Sized),
    ) -> Result<(), ServiceError> {
        let user = PgUserDao::new(self.pool.clone())
            .get_or_create(recipient)
            .await?;
        let daily = DailyService::new(Arc::new(PgDailyDao::new(self.pool.clone(), user.id)));
        let messages = daily.current_messages().await?;
        if messages.is_empty() {
            sender
                .send(
                    recipient,
                    &["No tasks in Tasks of the day yet. Open the Mini App to add tasks.".into()],
                )
                .await?;
        } else {
            sender
                .send_with_daily_summary(recipient, &[], &messages)
                .await?;
        }
        Ok(())
    }
}
