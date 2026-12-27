use super::{ServiceError, validate_description, validate_id};
use crate::{
    dao::PgChecklistDao,
    domain::{Checklist, ChecklistInput, ReminderChecklist},
};

#[derive(Clone)]
pub struct ChecklistService {
    dao: PgChecklistDao,
}

impl ChecklistService {
    pub fn new(dao: PgChecklistDao) -> Self {
        Self { dao }
    }

    pub async fn list(&self) -> Result<Vec<Checklist>, ServiceError> {
        Ok(self.dao.list().await?)
    }

    pub async fn save(
        &self,
        id: Option<i64>,
        mut input: ChecklistInput,
    ) -> Result<Checklist, ServiceError> {
        if let Some(id) = id {
            validate_id(id)?;
        }
        input.name = input.name.trim().to_owned();
        if input.name.is_empty() {
            return Err(ServiceError::InvalidInput(
                "checklist name must not be blank",
            ));
        }
        if input.items.is_empty() {
            return Err(ServiceError::InvalidInput(
                "add at least one checklist item",
            ));
        }
        for item in &mut input.items {
            validate_description(item)?;
            if item.contains(['\r', '\n']) {
                return Err(ServiceError::InvalidInput(
                    "checklist items must be single lines",
                ));
            }
            *item = item.trim().to_owned();
        }
        self.dao
            .save(id, input)
            .await?
            .ok_or(ServiceError::NotFound("checklist"))
    }

    pub async fn delete(&self, id: i64) -> Result<(), ServiceError> {
        validate_id(id)?;
        if !self.dao.delete(id).await? {
            return Err(ServiceError::NotFound("checklist"));
        }
        Ok(())
    }

    pub async fn attach(
        &self,
        reminder_id: i64,
        checklist_id: i64,
    ) -> Result<ReminderChecklist, ServiceError> {
        validate_id(reminder_id)?;
        validate_id(checklist_id)?;
        self.dao
            .attach(reminder_id, checklist_id)
            .await?
            .ok_or(ServiceError::NotFound("attachable reminder or checklist"))
    }

    pub async fn detach(&self, reminder_id: i64, attachment_id: i64) -> Result<(), ServiceError> {
        validate_id(reminder_id)?;
        validate_id(attachment_id)?;
        if !self.dao.detach(reminder_id, attachment_id).await? {
            return Err(ServiceError::NotFound("attached checklist"));
        }
        Ok(())
    }

    pub async fn check(
        &self,
        reminder_id: i64,
        attachment_id: i64,
        index: i32,
        checked: bool,
    ) -> Result<ReminderChecklist, ServiceError> {
        validate_id(reminder_id)?;
        validate_id(attachment_id)?;
        self.dao
            .check(reminder_id, attachment_id, index, checked)
            .await?
            .ok_or(ServiceError::NotFound("attached checklist item"))
    }
}
