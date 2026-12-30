use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use sqlx::PgPool;

#[derive(Debug, thiserror::Error)]
pub enum LegacyInformationError {
    #[error(
        "existing Important info entries need the previous IMPORTANT_INFO_KEY for one-time conversion"
    )]
    MissingKey,
    #[error("the previous IMPORTANT_INFO_KEY must be a 64-character hex key")]
    InvalidKey,
    #[error(
        "could not decrypt existing Important info entries with the previous IMPORTANT_INFO_KEY"
    )]
    Decryption,
    #[error("database error during Important info conversion")]
    Database,
}

impl From<sqlx::Error> for LegacyInformationError {
    fn from(_: sqlx::Error) -> Self {
        Self::Database
    }
}

/// Converts upgrades from migration 0022 before serving requests. Empty or
/// already converted databases do not need the previous key.
pub async fn migrate_legacy_information(
    pool: &PgPool,
    previous_key: Option<&str>,
) -> Result<(), LegacyInformationError> {
    let mut tx = pool.begin().await?;
    // Serialize bootstraps and keep conversion all-or-nothing.
    sqlx::query("LOCK TABLE information_entries IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    let entries: Vec<(i64, i64, Vec<u8>)> =
        sqlx::query_as("SELECT id, user_id, value FROM information_entries WHERE needs_decryption")
            .fetch_all(&mut *tx)
            .await?;
    if !entries.is_empty() {
        let mut key = [0; 32];
        let previous_key = previous_key.ok_or(LegacyInformationError::MissingKey)?;
        hex::decode_to_slice(previous_key, &mut key)
            .map_err(|_| LegacyInformationError::InvalidKey)?;
        let key =
            UnboundKey::new(&AES_256_GCM, &key).map_err(|_| LegacyInformationError::InvalidKey)?;
        let key = LessSafeKey::new(key);
        for (id, user_id, mut encrypted) in entries {
            let (nonce, ciphertext) = encrypted
                .split_at_mut_checked(NONCE_LEN)
                .ok_or(LegacyInformationError::Decryption)?;
            let nonce = Nonce::try_assume_unique_for_key(nonce)
                .map_err(|_| LegacyInformationError::Decryption)?;
            let value = key
                .open_in_place(nonce, Aad::from(user_id.to_be_bytes()), ciphertext)
                .map_err(|_| LegacyInformationError::Decryption)?;
            sqlx::query(
                "UPDATE information_entries SET value = $2, needs_decryption = FALSE WHERE id = $1",
            )
            .bind(id)
            .bind(value as &[u8])
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
