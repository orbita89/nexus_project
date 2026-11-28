//! Оценки людям каталога (1–10): «как я оцениваю этого режиссёра / актёра». Без рецензии — только
//! число. Средняя попадает в статическую страницу человека (каталог читает её справочником
//! `PersonLikes::ratings`), поэтому после записи страница перерисовывается (ISR), а своя оценка
//! приходит в снимке «моего» (`GET /users/me/state`).

use crate::models::RatingBrief;
use crate::refs;
use axum::extract::State;
use axum::Json;
use serde::Deserialize;
use shared::error::ErrorBody;
use shared::extract::{JsonBody, Path};
use shared::{AppError, AppResult, AppState, AuthUser};
use utoipa::ToSchema;
use uuid::Uuid;

/// Своя оценка человека.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PersonRatingBody {
    /// 1–10.
    #[schema(example = 9)]
    pub rating: i16,
}

/// Сводка оценок человека после записи: средняя и число — уже с учётом своей.
async fn summary(state: &AppState, person_id: Uuid) -> AppResult<RatingBrief> {
    let (average, count): (Option<f64>, i64) = sqlx::query_as(
        "SELECT round(avg(rating), 1)::float8, count(*) FROM person_ratings WHERE person_id = $1",
    )
    .bind(person_id)
    .fetch_one(&state.db)
    .await?;
    Ok(RatingBrief { average, count })
}

/// Перерисовать статическую страницу человека в фоне: в ней лайки и средняя оценка. Ошибка ISR
/// записи не отменяет — страница догонит при следующей правке или пересборке.
pub(crate) fn republish_person(state: &AppState, slug: &str) {
    if !state.isr.is_enabled() {
        return;
    }
    let (state, paths) = (state.clone(), vec![format!("/people/{slug}")]);
    tokio::spawn(async move {
        if let Err(error) = state.isr.revalidate(&paths).await {
            tracing::warn!(%error, ?paths, "person page: ISR revalidate failed");
        }
    });
}

/// Поставить или изменить свою оценку человеку.
#[utoipa::path(
    put, operation_id = "rate_person", path = "/people/{slug}/rating", tag = "people",
    security(("bearer" = [])),
    params(("slug" = String, Path, description = "slug человека", example = "denis-villeneuve")),
    request_body = PersonRatingBody,
    responses(
        (status = 200, description = "Сводка с учётом своей оценки", body = RatingBrief),
        (status = 400, description = "Оценка не 1–10", body = ErrorBody),
        (status = 401, description = "Нет токена", body = ErrorBody),
        (status = 404, description = "Человека нет или он скрыт", body = ErrorBody),
    )
)]
pub async fn put(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
    JsonBody(body): JsonBody<PersonRatingBody>,
) -> AppResult<Json<RatingBrief>> {
    let rating = crate::validate::rating(Some(body.rating))?
        .ok_or_else(|| AppError::BadRequest("rating is required".into()))?;
    let person = refs::person(&state, &slug).await?;
    sqlx::query(
        "INSERT INTO person_ratings (person_id, user_id, rating) VALUES ($1, $2, $3)
         ON CONFLICT (person_id, user_id) DO UPDATE SET rating = EXCLUDED.rating
         WHERE person_ratings.rating IS DISTINCT FROM EXCLUDED.rating",
    )
    .bind(person.id)
    .bind(user.id)
    .bind(rating)
    .execute(&state.db)
    .await
    .map_err(crate::validate::missing_reference)?;
    republish_person(&state, &person.slug);
    Ok(Json(summary(&state, person.id).await?))
}

/// Снять свою оценку → сводка без неё (даже если оценки не было).
#[utoipa::path(
    delete, operation_id = "unrate_person", path = "/people/{slug}/rating", tag = "people",
    security(("bearer" = [])),
    params(("slug" = String, Path, description = "slug человека", example = "denis-villeneuve")),
    responses(
        (status = 200, description = "Сводка без своей оценки", body = RatingBrief),
        (status = 401, description = "Нет токена", body = ErrorBody),
        (status = 404, description = "Человека нет или он скрыт", body = ErrorBody),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
) -> AppResult<Json<RatingBrief>> {
    let person = refs::person(&state, &slug).await?;
    let deleted = sqlx::query("DELETE FROM person_ratings WHERE person_id = $1 AND user_id = $2")
        .bind(person.id)
        .bind(user.id)
        .execute(&state.db)
        .await?;
    if deleted.rows_affected() > 0 {
        republish_person(&state, &person.slug);
    }
    Ok(Json(summary(&state, person.id).await?))
}
