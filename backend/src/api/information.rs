use axum::{
    Extension, Json, Router,
    extract::{FromRequestParts, Path, rejection::JsonRejection},
    http::{StatusCode, request::Parts},
    routing::{get, post, put},
};

use super::AppState;
use crate::{
    dao::information::PgInformationDao,
    domain::{User, information::*},
    service::{
        ServiceError,
        information::{InformationCipher, InformationService},
    },
};

pub(super) fn routes(cipher: Option<InformationCipher>) -> Router<AppState> {
    Router::new()
        .route("/important-info", get(list))
        .route("/important-info/folders", post(create_folder))
        .route(
            "/important-info/folders/{id}",
            put(rename_folder).delete(delete_folder),
        )
        .route("/important-info/entries", post(create_entry))
        .route(
            "/important-info/entries/{id}",
            get(read_value).put(update_entry).delete(delete_entry),
        )
        .layer(Extension(cipher))
}

impl FromRequestParts<AppState> for InformationService {
    type Rejection = ServiceError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = parts
            .extensions
            .get::<User>()
            .ok_or(ServiceError::InformationStorage)?;
        let cipher = parts
            .extensions
            .get::<Option<InformationCipher>>()
            .and_then(Clone::clone)
            .ok_or(ServiceError::InformationUnavailable)?;
        Ok(Self::new(
            Box::new(PgInformationDao::new(state.pool.clone(), user.id)),
            user.id,
            cipher,
        ))
    }
}

fn input<T>(body: Result<Json<T>, JsonRejection>) -> Result<T, ServiceError> {
    body.map(|Json(input)| input)
        .map_err(|_| ServiceError::InvalidInput("invalid important info request"))
}

async fn list(service: InformationService) -> Result<Json<InformationLibrary>, ServiceError> {
    Ok(Json(service.list().await?))
}

async fn create_folder(
    service: InformationService,
    body: Result<Json<NewInformationFolder>, JsonRejection>,
) -> Result<(StatusCode, Json<InformationFolder>), ServiceError> {
    let input = input(body)?;
    let folder = service.create_folder(input.parent_id, &input.name).await?;
    Ok((StatusCode::CREATED, Json(folder)))
}

async fn rename_folder(
    service: InformationService,
    Path(id): Path<i64>,
    body: Result<Json<RenameInformationFolder>, JsonRejection>,
) -> Result<Json<InformationFolder>, ServiceError> {
    Ok(Json(service.rename_folder(id, &input(body)?.name).await?))
}

async fn delete_folder(
    service: InformationService,
    Path(id): Path<i64>,
) -> Result<StatusCode, ServiceError> {
    service.delete_folder(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn read_value(
    service: InformationService,
    Path(id): Path<i64>,
) -> Result<Json<InformationValue>, ServiceError> {
    Ok(Json(service.read_value(id).await?))
}

async fn create_entry(
    service: InformationService,
    body: Result<Json<InformationEntryInput>, JsonRejection>,
) -> Result<(StatusCode, Json<InformationEntry>), ServiceError> {
    Ok((
        StatusCode::CREATED,
        Json(service.save_entry(None, input(body)?).await?),
    ))
}

async fn update_entry(
    service: InformationService,
    Path(id): Path<i64>,
    body: Result<Json<InformationEntryInput>, JsonRejection>,
) -> Result<Json<InformationEntry>, ServiceError> {
    Ok(Json(service.save_entry(Some(id), input(body)?).await?))
}

async fn delete_entry(
    service: InformationService,
    Path(id): Path<i64>,
) -> Result<StatusCode, ServiceError> {
    service.delete_entry(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
