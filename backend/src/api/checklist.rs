use super::Workspace;
use crate::{
    domain::{Checklist, ChecklistInput, ReminderChecklist},
    service::ServiceError,
};
use axum::{Extension, Json, extract::Path, http::StatusCode};
use serde::Deserialize;

pub async fn list(
    Extension(w): Extension<Workspace>,
) -> Result<Json<Vec<Checklist>>, ServiceError> {
    Ok(Json(w.checklists.list().await?))
}

pub async fn create(
    Extension(w): Extension<Workspace>,
    Json(input): Json<ChecklistInput>,
) -> Result<(StatusCode, Json<Checklist>), ServiceError> {
    Ok((
        StatusCode::CREATED,
        Json(w.checklists.save(None, input).await?),
    ))
}

pub async fn update(
    Extension(w): Extension<Workspace>,
    Path(id): Path<i64>,
    Json(input): Json<ChecklistInput>,
) -> Result<Json<Checklist>, ServiceError> {
    Ok(Json(w.checklists.save(Some(id), input).await?))
}

pub async fn delete(
    Extension(w): Extension<Workspace>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ServiceError> {
    w.checklists.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attach {
    checklist_id: i64,
}

pub async fn attach(
    Extension(w): Extension<Workspace>,
    Path(id): Path<i64>,
    Json(input): Json<Attach>,
) -> Result<Json<ReminderChecklist>, ServiceError> {
    Ok(Json(w.checklists.attach(id, input.checklist_id).await?))
}

pub async fn detach(
    Extension(w): Extension<Workspace>,
    Path((id, attachment_id)): Path<(i64, i64)>,
) -> Result<StatusCode, ServiceError> {
    w.checklists.detach(id, attachment_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    checked: bool,
}

pub async fn check(
    Extension(w): Extension<Workspace>,
    Path((id, attachment_id, index)): Path<(i64, i64, i32)>,
    Json(input): Json<Check>,
) -> Result<Json<ReminderChecklist>, ServiceError> {
    Ok(Json(
        w.checklists
            .check(id, attachment_id, index, input.checked)
            .await?,
    ))
}
