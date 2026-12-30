use std::sync::Arc;

use super::{ServiceError, validate_id};
use crate::{
    dao::information::{InformationDao, InformationDaoError},
    domain::information::{
        InformationEntry, InformationEntryInput, InformationFolder, InformationLibrary,
        InformationValue,
    },
};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};

#[derive(Clone)]
pub struct InformationCipher(Arc<LessSafeKey>);

impl InformationCipher {
    pub fn from_hex(encoded: &str) -> Result<Self, &'static str> {
        const INVALID_KEY: &str = "IMPORTANT_INFO_KEY must be a 64-character hex key";
        let mut key = [0; 32];
        hex::decode_to_slice(encoded, &mut key).map_err(|_| INVALID_KEY)?;
        let key = UnboundKey::new(&AES_256_GCM, &key).map_err(|_| INVALID_KEY)?;
        Ok(Self(Arc::new(LessSafeKey::new(key))))
    }

    fn seal(&self, user_id: i64, mut value: Vec<u8>) -> Result<Vec<u8>, ServiceError> {
        let mut nonce = [0; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| ServiceError::InformationStorage)?;
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(user_id.to_be_bytes()),
                &mut value,
            )
            .map_err(|_| ServiceError::InformationStorage)?;
        Ok([nonce.as_slice(), &value].concat())
    }

    fn open(&self, user_id: i64, mut encrypted: Vec<u8>) -> Result<String, ServiceError> {
        let (nonce, ciphertext) = encrypted
            .split_at_mut_checked(NONCE_LEN)
            .ok_or(ServiceError::InformationStorage)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce)
            .map_err(|_| ServiceError::InformationStorage)?;
        let value = self
            .0
            .open_in_place(nonce, Aad::from(user_id.to_be_bytes()), ciphertext)
            .map_err(|_| ServiceError::InformationStorage)?;
        String::from_utf8(value.to_vec()).map_err(|_| ServiceError::InformationStorage)
    }
}

pub(crate) struct InformationService {
    dao: Box<dyn InformationDao>,
    cipher: InformationCipher,
    user_id: i64,
}

impl InformationService {
    pub fn new(dao: Box<dyn InformationDao>, user_id: i64, cipher: InformationCipher) -> Self {
        Self {
            dao,
            user_id,
            cipher,
        }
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
        let encrypted = self
            .dao
            .read_value(id)
            .await?
            .ok_or(ServiceError::NotFound("entry"))?;
        Ok(InformationValue {
            value: self.cipher.open(self.user_id, encrypted)?,
        })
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
        let encrypted = self.cipher.seal(self.user_id, input.value.into_bytes())?;
        self.dao
            .save_entry(id, input.folder_id, title, encrypted)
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
