mod auth;
mod category;
mod checklist;
mod daily;
mod error;
mod information;
mod reminder;
mod scheduled;
mod task;

use axum::{Extension, Json, Router, middleware, routing::get};
use sqlx::PgPool;
use std::sync::Arc;

use crate::{
    auth::TelegramAuth,
    domain::User,
    service::{
        CategoryService, ChecklistService, DailyService, MessageSender, ReminderService,
        ScheduledService, TaskService,
    },
};

#[derive(Clone)]
pub struct AppState {
    pub notifications: Arc<dyn MessageSender>,
    pub pool: PgPool,
    pub auth: TelegramAuth,
}

/// Services are constructed only after verification, with immutable user-scoped DAOs.
#[derive(Clone)]
pub(super) struct Workspace {
    pub daily_work: crate::service::DailyWorkService,
    pub reminders: ReminderService,
    pub checklists: ChecklistService,
    pub scheduled: ScheduledService,
    pub daily: DailyService,
    pub tomorrow: DailyService,
    pub categories: CategoryService,
    pub tasks: TaskService,
}

pub fn router(state: AppState) -> Router {
    router_with_information(state, None)
}

pub fn router_with_information(
    state: AppState,
    cipher: Option<crate::service::information::InformationCipher>,
) -> Router {
    Router::new()
        .route(
            "/me",
            get(|Extension(user): Extension<User>| async { Json(user) }),
        )
        .route("/categories", get(category::list).post(category::create))
        .route(
            "/categories/{id}",
            get(category::get)
                .put(category::update)
                .delete(category::delete),
        )
        .route("/tasks", get(task::list).post(task::create))
        .route("/checklists", get(checklist::list).post(checklist::create))
        .route(
            "/checklists/{id}",
            axum::routing::put(checklist::update).delete(checklist::delete),
        )
        .route(
            "/reminder-tasks/{id}/checklist",
            axum::routing::put(checklist::attach),
        )
        .route(
            "/reminder-tasks/{id}/checklist/{attachment_id}",
            axum::routing::delete(checklist::detach),
        )
        .route(
            "/reminder-tasks/{id}/checklist/{attachment_id}/items/{index}",
            axum::routing::put(checklist::check),
        )
        .route(
            "/reminder-tasks",
            get(reminder::list).post(reminder::create),
        )
        .route(
            "/reminder-tasks/{id}",
            axum::routing::put(reminder::update).delete(reminder::delete),
        )
        .route(
            "/reminder-tasks/{id}/completion",
            axum::routing::put(reminder::complete),
        )
        .route(
            "/reminder-tasks/{id}/daily",
            axum::routing::delete(reminder::dismiss).post(reminder::select_today),
        )
        .route(
            "/scheduled-tasks",
            get(scheduled::list).post(scheduled::create),
        )
        .route(
            "/scheduled-tasks/{id}",
            axum::routing::put(scheduled::update).delete(scheduled::delete),
        )
        .route("/scheduled-tasks/daily", get(scheduled::daily))
        .route(
            "/scheduled-tasks/{id}/daily",
            axum::routing::post(scheduled::select_today),
        )
        .route(
            "/scheduled-tasks/daily/{id}",
            axum::routing::delete(scheduled::dismiss),
        )
        .route(
            "/scheduled-tasks/daily/{id}/completion",
            axum::routing::put(scheduled::complete),
        )
        .route(
            "/scheduled-tasks/daily/{id}/subtasks",
            axum::routing::put(scheduled::subtasks),
        )
        .route(
            "/daily-tasks",
            get(daily::list).post(daily::select).delete(daily::remove),
        )
        .route(
            "/tomorrow-tasks",
            get(daily::list_tomorrow)
                .post(daily::select_tomorrow)
                .delete(daily::remove_tomorrow),
        )
        .route(
            "/daily-tasks/finalize",
            axum::routing::post(daily::finalize),
        )
        .route(
            "/daily-tasks/move",
            axum::routing::post(daily::move_to_date),
        )
        .route(
            "/tasks/{id}/completion",
            axum::routing::put(task::set_completed),
        )
        .route(
            "/tasks/{id}/subtasks",
            axum::routing::put(task::replace_subtasks),
        )
        .route(
            "/tasks/{id}",
            get(task::get).put(task::update).delete(task::delete),
        )
        .merge(information::routes(cipher))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::authenticate,
        ))
        .with_state(state)
}
