//! Снимок «моего»: всё личное пользователя одним ответом — отметки, лайки, свои оценки, реакции,
//! заметки, интересы, голоса за подборки. Страницы сайта — статика, нарисованная как для гостя;
//! личное браузер берёт отсюда один раз (хранит у себя) и не спрашивает каждую кнопку отдельно.
//!
//! Версия (`user_state.version`) поднимается триггером при любой записи в личные таблицы
//! (миграция `20261220100000_social_person_ratings_user_state.sql`). `ETag` = версия: повторный
//! запрос с `If-None-Match` — одна строка по PK и `304` без сборки снимка.

use crate::refs;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use shared::error::ErrorBody;
use shared::{AppResult, AppState, AuthUser};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use uuid::Uuid;

/// Моё о произведении. Пустые поля не отдаются.
#[derive(Debug, Default, Serialize, ToSchema)]
pub struct EntityState {
    /// `later` / `done`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub liked: bool,
    /// Своя оценка 1–10 (из рецензии).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<i16>,
    /// Своя рецензия есть (с оценкой, текстом или обоими): нет — карточке незачем спрашивать
    /// `GET /entities/{slug}/review` (он ответил бы 404).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub review: bool,
    /// Своя заметка.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Есть свои пометки в книге (закладки, выделения): нет — страница книги их не спрашивает.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub annotations: bool,
    /// В интересах («Следить»).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub watching: bool,
    /// Свои реакции-эмодзи.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<String>,
}

/// Моё о человеке каталога. Пустые поля не отдаются.
#[derive(Debug, Default, Serialize, ToSchema)]
pub struct PersonState {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub liked: bool,
    /// Своя оценка 1–10.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub watching: bool,
    /// Свои реакции-эмодзи.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<String>,
}

/// Снимок «моего».
#[derive(Debug, Serialize, ToSchema)]
pub struct MyState {
    /// Версия снимка, она же `ETag`.
    #[schema(example = 42)]
    pub version: i64,
    /// По slug произведения.
    pub entities: BTreeMap<String, EntityState>,
    /// По slug человека.
    pub people: BTreeMap<String, PersonState>,
    /// slug тегов в интересах.
    pub tags: Vec<String>,
    /// Свой голос за подборку по её id: `1` / `-1`.
    pub collections: BTreeMap<Uuid, i16>,
}

fn etag(version: i64) -> String {
    format!("\"s{version}\"")
}

/// Версия снимка; строки ещё нет — создаётся (триггеры её только обновляют).
async fn version(state: &AppState, user_id: Uuid) -> AppResult<i64> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT version FROM user_state WHERE user_id = $1")
            .bind(user_id)
            .fetch_optional(&state.db)
            .await?;
    if let Some(version) = found {
        return Ok(version);
    }
    sqlx::query("INSERT INTO user_state (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .execute(&state.db)
        .await?;
    Ok(
        sqlx::query_scalar("SELECT version FROM user_state WHERE user_id = $1")
            .bind(user_id)
            .fetch_one(&state.db)
            .await?,
    )
}

/// Всё моё одним ответом. С `If-None-Match` и той же версией — `304` без тела.
#[utoipa::path(
    get, operation_id = "get_my_state", path = "/users/me/state", tag = "users",
    security(("bearer" = [])),
    params(("If-None-Match" = Option<String>, Header, description = "ETag прошлого ответа")),
    responses(
        (status = 200, description = "Снимок; ETag — версия", body = MyState),
        (status = 304, description = "Не изменился с версии из If-None-Match"),
        (status = 401, description = "Нет токена", body = ErrorBody),
    )
)]
pub async fn get(
    State(state): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
) -> AppResult<Response> {
    let version = version(&state, user.id).await?;
    let tag = etag(version);
    let cache = [
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-cache"),
        ),
        (
            header::ETAG,
            HeaderValue::from_str(&tag).expect("etag is ascii"),
        ),
    ];
    let unchanged = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|t| t.trim() == tag));
    if unchanged {
        return Ok((StatusCode::NOT_MODIFIED, cache).into_response());
    }
    let body = snapshot(&state, user.id, version).await?;
    Ok((cache, Json(body)).into_response())
}

async fn snapshot(state: &AppState, user: Uuid, version: i64) -> AppResult<MyState> {
    let db = &state.db;
    // Все запросы — по индексам (user_id, …) своих таблиц, без JOIN к чужим.
    let marks: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT entity_id, kind FROM entity_marks WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let entity_likes: Vec<Uuid> =
        sqlx::query_scalar("SELECT entity_id FROM entity_likes WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let ratings: Vec<(Uuid, Option<i16>)> =
        sqlx::query_as("SELECT entity_id, rating FROM reviews WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let reactions: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT entity_id, emoji FROM entity_reactions WHERE user_id = $1 ORDER BY created_at",
    )
    .bind(user)
    .fetch_all(db)
    .await?;
    let entity_notes: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT entity_id, body FROM entity_notes WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let annotated: Vec<Uuid> =
        sqlx::query_scalar("SELECT DISTINCT entity_id FROM book_annotations WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let entity_watch: Vec<Uuid> =
        sqlx::query_scalar("SELECT entity_id FROM user_interests WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let person_likes: Vec<Uuid> =
        sqlx::query_scalar("SELECT person_id FROM person_likes WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let person_ratings: Vec<(Uuid, i16)> =
        sqlx::query_as("SELECT person_id, rating FROM person_ratings WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let person_notes: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT person_id, body FROM person_notes WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let person_watch: Vec<Uuid> =
        sqlx::query_scalar("SELECT person_id FROM user_person_interests WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let person_reactions: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT person_id, emoji FROM person_reactions WHERE user_id = $1 ORDER BY created_at",
    )
    .bind(user)
    .fetch_all(db)
    .await?;
    let tag_watch: Vec<Uuid> =
        sqlx::query_scalar("SELECT tag_id FROM user_tag_interests WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;
    let collections: Vec<(Uuid, i16)> =
        sqlx::query_as("SELECT collection_id, value FROM collection_likes WHERE user_id = $1")
            .bind(user)
            .fetch_all(db)
            .await?;

    // id → slug справочниками, по одному запросу на вид.
    let entity_ids: Vec<Uuid> = marks
        .iter()
        .map(|(id, _)| *id)
        .chain(entity_likes.iter().copied())
        .chain(ratings.iter().map(|(id, _)| *id))
        .chain(reactions.iter().map(|(id, _)| *id))
        .chain(entity_notes.iter().map(|(id, _)| *id))
        .chain(entity_watch.iter().copied())
        .chain(annotated.iter().copied())
        .collect();
    let person_ids: Vec<Uuid> = person_likes
        .iter()
        .copied()
        .chain(person_ratings.iter().map(|(id, _)| *id))
        .chain(person_notes.iter().map(|(id, _)| *id))
        .chain(person_watch.iter().copied())
        .chain(person_reactions.iter().map(|(id, _)| *id))
        .collect();
    let entity_refs = refs::entities(state, entity_ids).await?;
    let person_refs = refs::people(state, person_ids).await?;
    let tag_refs = refs::tags(state, tag_watch.clone()).await?;

    // Скрытые и удалённые цели справочник не вернёт — их и нет в снимке.
    let mut entities: BTreeMap<String, EntityState> = BTreeMap::new();
    let slug_of = |id: &Uuid| entity_refs.get(id).map(|e| e.slug.clone());
    for (id, kind) in marks {
        if let Some(slug) = slug_of(&id) {
            entities.entry(slug).or_default().mark = Some(kind);
        }
    }
    for id in entity_likes {
        if let Some(slug) = slug_of(&id) {
            entities.entry(slug).or_default().liked = true;
        }
    }
    for (id, rating) in ratings {
        if let Some(slug) = slug_of(&id) {
            let state = entities.entry(slug).or_default();
            state.review = true;
            state.rating = rating;
        }
    }
    for (id, emoji) in reactions {
        if let Some(slug) = slug_of(&id) {
            entities.entry(slug).or_default().reactions.push(emoji);
        }
    }
    for (id, body) in entity_notes {
        if let Some(slug) = slug_of(&id) {
            entities.entry(slug).or_default().note = Some(body);
        }
    }
    for id in entity_watch {
        if let Some(slug) = slug_of(&id) {
            entities.entry(slug).or_default().watching = true;
        }
    }
    for id in annotated {
        if let Some(slug) = slug_of(&id) {
            entities.entry(slug).or_default().annotations = true;
        }
    }

    let mut people: BTreeMap<String, PersonState> = BTreeMap::new();
    let person_slug = |id: &Uuid| person_refs.get(id).map(|p| p.slug.clone());
    for id in person_likes {
        if let Some(slug) = person_slug(&id) {
            people.entry(slug).or_default().liked = true;
        }
    }
    for (id, rating) in person_ratings {
        if let Some(slug) = person_slug(&id) {
            people.entry(slug).or_default().rating = Some(rating);
        }
    }
    for (id, body) in person_notes {
        if let Some(slug) = person_slug(&id) {
            people.entry(slug).or_default().note = Some(body);
        }
    }
    for id in person_watch {
        if let Some(slug) = person_slug(&id) {
            people.entry(slug).or_default().watching = true;
        }
    }
    for (id, emoji) in person_reactions {
        if let Some(slug) = person_slug(&id) {
            people.entry(slug).or_default().reactions.push(emoji);
        }
    }

    let mut tags: Vec<String> = tag_watch
        .iter()
        .filter_map(|id| tag_refs.get(id).map(|t| t.slug.clone()))
        .collect();
    tags.sort();

    Ok(MyState {
        version,
        entities,
        people,
        tags,
        collections: collections.into_iter().collect(),
    })
}
