use super::{ServiceError, validate_id};
use crate::{
    dao::information::{InformationDao, InformationDaoError},
    domain::information::{
        InformationEntry, InformationEntryInput, InformationFolder, InformationLibrary,
        InformationValue,
    },
};
pub(crate) struct InformationService {
    dao: Box<dyn InformationDao>,
}

impl InformationService {
    pub fn new(dao: Box<dyn InformationDao>) -> Self {
        Self { dao }
    }

    pub async fn list(&self) -> Result<InformationLibrary, ServiceError> {
        Ok(self.dao.list().await?)
    }

    pub async fn create_folder(
        &self,
        parent_id: Option<i64>,
        name: &str,
    ) -> Result<InformationFolder, ServiceError> {
        if let Some(id) = parent_id {
            validate_id(id)?;
        }
        self.dao
            .create_folder(parent_id, label(name)?)
            .await?
            .ok_or(ServiceError::NotFound("parent category"))
    }

    pub async fn rename_folder(
        &self,
        id: i64,
        name: &str,
    ) -> Result<InformationFolder, ServiceError> {
        validate_id(id)?;
        self.dao
            .rename_folder(id, label(name)?)
            .await?
            .ok_or(ServiceError::NotFound("folder"))
    }

    pub async fn delete_folder(&self, id: i64) -> Result<(), ServiceError> {
        validate_id(id)?;
        if !self.dao.delete_folder(id).await? {
            return Err(ServiceError::NotFound("folder"));
        }
        Ok(())
    }

    pub async fn read_value(&self, id: i64) -> Result<InformationValue, ServiceError> {
        validate_id(id)?;
        let value = self
            .dao
            .read_value(id)
            .await?
            .ok_or(ServiceError::NotFound("entry"))?;
        let value = String::from_utf8(value).map_err(|_| ServiceError::InformationStorage)?;
        Ok(InformationValue { value })
    }

    pub async fn save_entry(
        &self,
        id: Option<i64>,
        input: InformationEntryInput,
    ) -> Result<InformationEntry, ServiceError> {
        if let Some(id) = id {
            validate_id(id)?;
        }
        validate_id(input.folder_id)?;
        let title = label(&input.title)?;
        if input.value.trim().is_empty() || input.value.len() > 16 * 1024 {
            return Err(ServiceError::InvalidInput(
                "value must be nonblank and at most 16 KiB",
            ));
        }
        self.dao
            .save_entry(id, input.folder_id, title, input.value.as_bytes())
            .await?
            .ok_or(ServiceError::NotFound("entry or destination folder"))
    }

    pub async fn delete_entry(&self, id: i64) -> Result<(), ServiceError> {
        validate_id(id)?;
        if !self.dao.delete_entry(id).await? {
            return Err(ServiceError::NotFound("entry"));
        }
        Ok(())
    }
}

fn label(value: &str) -> Result<&str, ServiceError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 200 || trimmed.contains(['\0', '\r', '\n']) {
        return Err(ServiceError::InvalidInput(
            "names and titles must be nonblank single lines of at most 200 characters",
        ));
    }
    Ok(trimmed)
}

impl From<InformationDaoError> for ServiceError {
    fn from(error: InformationDaoError) -> Self {
        match error {
            InformationDaoError::FolderNotEmpty => Self::InformationFolderNotEmpty,
            InformationDaoError::Storage => Self::InformationStorage,
        }
    }
}
