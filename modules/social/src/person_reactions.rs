//! Реакции-эмодзи на человека каталога — как у произведения (`reactions.rs`): любое эмодзи,
//! несколько разных от одного пользователя, у человека не больше `MAX_ENTITY_EMOJI` разных.
//! Счётчики каталог кладёт в статическую страницу (`PersonLikes::reactions`), поэтому после
//! записи она перерисовывается (ISR); свои — в снимке «моего» (`GET /users/me/state`).

use crate::models::{DeleteReaction, EmojiReaction, ReactionItem};
use crate::person_ratings::republish_person;
use crate::{refs, validate};
use axum::extract::State;
use axum::Json;
use serde::Serialize;
use shared::error::ErrorBody;
use shared::extract::{JsonBody, Path};
use shared::{AppError, AppResult, AppState, AuthUser};
use utoipa::ToSchema;
use uuid::Uuid;

/// Реакции человека после записи — уже с учётом своей.
#[derive(Debug, Serialize, ToSchema)]
pub struct PersonReactions {
    pub items: Vec<ReactionItem>,
}

async fn items(state: &AppState, person_id: Uuid, viewer: Uuid) -> AppResult<PersonReactions> {
    let items = sqlx::query_as(
        "SELECT emoji, count(*) AS count, bool_or(user_id = $2) IS TRUE AS mine
           FROM person_reactions WHERE person_id = $1
          GROUP BY emoji
          ORDER BY count(*) DESC, min(created_at), emoji",
    )
    .bind(person_id)
    .bind(viewer)
    .fetch_all(&state.db)
    .await?;
    Ok(PersonReactions { items })
}

/// Поставить реакцию человеку. Повторная та же ничего не меняет.
#[utoipa::path(
    put, operation_id = "put_person_reaction", path = "/people/{slug}/reaction", tag = "people",
    security(("bearer" = [])),
    params(("slug" = String, Path, description = "slug человека", example = "denis-villeneuve")),
    request_body = EmojiReaction,
    responses(
        (status = 200, description = "Реакции с учётом своей", body = PersonReactions),
        (status = 400, description = "Не эмодзи (`code`: `bad_emoji`)", body = ErrorBody),
        (status = 401, description = "Нет токена", body = ErrorBody),
        (status = 404, description = "Человека нет или он скрыт", body = ErrorBody),
        (status = 409, description = "У человека уже 30 разных эмодзи (`reaction_limit`)", body = ErrorBody),
    )
)]
pub async fn put(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
    JsonBody(req): JsonBody<EmojiReaction>,
) -> AppResult<Json<PersonReactions>> {
    let person = refs::person(&state, &slug).await?;
    let emoji = validate::emoji(&req.emoji)?;

    let mut tx = state.db.begin().await?;
    // Предел разных эмодзи — в той же транзакции, как у произведения.
    let known: Option<bool> = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM person_reactions WHERE person_id = $1 AND emoji = $2)
          WHERE (SELECT count(DISTINCT emoji) FROM person_reactions WHERE person_id = $1) >= $3",
    )
    .bind(person.id)
    .bind(&emoji)
    .bind(validate::MAX_ENTITY_EMOJI)
    .fetch_optional(&mut *tx)
    .await?;
    if known == Some(false) {
        return Err(AppError::Conflict(format!(
            "person already has {} different emoji",
            validate::MAX_ENTITY_EMOJI
        ))
        .with_code("reaction_limit"));
    }
    let added = sqlx::query(
        "INSERT INTO person_reactions (person_id, user_id, emoji) VALUES ($1, $2, $3)
         ON CONFLICT DO NOTHING",
    )
    .bind(person.id)
    .bind(user.id)
    .bind(&emoji)
    .execute(&mut *tx)
    .await
    .map_err(validate::missing_reference)?
    .rows_affected()
        > 0;
    tx.commit().await?;

    if added {
        republish_person(&state, &person.slug);
    }
    Ok(Json(items(&state, person.id, user.id).await?))
}

/// Снять свою реакцию (с телом — эту, без тела — все свои) → реакции без неё.
#[utoipa::path(
    delete, operation_id = "delete_person_reaction", path = "/people/{slug}/reaction", tag = "people",
    security(("bearer" = [])),
    params(("slug" = String, Path, description = "slug человека", example = "denis-villeneuve")),
    request_body(content = DeleteReaction, description = "Какую снять; без тела — все свои"),
    responses(
        (status = 200, description = "Реакции без снятой", body = PersonReactions),
        (status = 400, description = "Не эмодзи (`code`: `bad_emoji`)", body = ErrorBody),
        (status = 401, description = "Нет токена", body = ErrorBody),
        (status = 404, description = "Человека нет или он скрыт", body = ErrorBody),
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
    body: Option<JsonBody<DeleteReaction>>,
) -> AppResult<Json<PersonReactions>> {
    let person = refs::person(&state, &slug).await?;
    let emoji = match body.map(|JsonBody(req)| req).unwrap_or_default().emoji {
        Some(emoji) => Some(validate::emoji(&emoji)?),
        None => None,
    };
    let removed = sqlx::query(
        "DELETE FROM person_reactions
          WHERE person_id = $1 AND user_id = $2 AND ($3::text IS NULL OR emoji = $3)",
    )
    .bind(person.id)
    .bind(user.id)
    .bind(&emoji)
    .execute(&state.db)
    .await?
    .rows_affected()
        > 0;
    if removed {
        republish_person(&state, &person.slug);
    }
    Ok(Json(items(&state, person.id, user.id).await?))
}
