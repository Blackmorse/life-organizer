mod backlog;
mod category;
mod checklist;
pub use backlog::BacklogService;
pub use checklist::ChecklistService;
mod daily;
mod daily_work;
pub mod information;
pub use daily_work::DailyWorkService;
mod reminder;
pub use reminder::ReminderService;
mod notification;
pub use daily::{DailyPlanningService, DailyService};
pub use notification::{MessageSender, NotificationError};
mod scheduled;
mod task;
pub use scheduled::ScheduledService;

pub use category::CategoryService;
pub use task::TaskService;

use crate::dao::DaoError;

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Notification(#[from] NotificationError),
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("{0}")]
    InvalidInput(&'static str),
    #[error("category still contains tasks")]
    Conflict,
    #[error("Move or delete the entries and subcategories in this folder first")]
    InformationFolderNotEmpty,
    #[error("Important info needs a storage key configured on the server")]
    InformationUnavailable,
    #[error("Important info storage operation failed")]
    InformationStorage,
    #[error("archived tasks are read-only; restore the task first")]
    TaskArchived,
    #[error("storage operation failed")]
    Storage(#[source] DaoError),
}

impl From<DaoError> for ServiceError {
    fn from(error: DaoError) -> Self {
        match error {
            DaoError::InvalidMove(message) => Self::InvalidInput(message),
            DaoError::InvalidSubtaskIds => {
                Self::InvalidInput("subtask IDs must be unique and belong to the task")
            }
            DaoError::CategoryMissing => Self::NotFound("category"),
            DaoError::CategoryNotEmpty => Self::Conflict,
            DaoError::TaskArchived => Self::TaskArchived,
            error => Self::Storage(error),
        }
    }
}

fn validate_description(description: &str) -> Result<(), ServiceError> {
    if description.trim().is_empty() {
        Err(ServiceError::InvalidInput("description must not be blank"))
    } else {
        Ok(())
    }
}

fn validate_id(id: i64) -> Result<(), ServiceError> {
    if id <= 0 {
        Err(ServiceError::InvalidInput("id must be positive"))
    } else {
        Ok(())
    }
}
pub(crate) use notification::morning_messages;
pub(crate) use notification::reminder_alert_messages;
