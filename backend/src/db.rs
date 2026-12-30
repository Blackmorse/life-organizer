use sqlx::{PgPool, migrate::Migrator, postgres::PgPoolOptions};

mod legacy_information;
pub use legacy_information::migrate_legacy_information;

pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Both application startup and integration tests use this bootstrap path.
pub async fn connect_and_migrate(database_url: &str) -> Result<PgPool, Box<dyn std::error::Error>> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await?;
    MIGRATOR.run(&pool).await?;
    let previous_key = std::env::var("IMPORTANT_INFO_KEY").ok();
    migrate_legacy_information(&pool, previous_key.as_deref())
        .await
        .map_err(|error| error.to_string())?;
    Ok(pool)
}
