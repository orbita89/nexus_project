//! Справочники: явный интерфейс, через который модуль читает чужие данные.
//!
//! Модуль не ходит SQL'ем в чужие таблицы (см. «Правила границ» в `documents/architecture.md`).
//! Если `social` нужно название сущности или имя автора, он вызывает трейт отсюда, а реализует
//! трейт модуль-владелец данных: [`EntityDirectory`], [`PersonDirectory`], [`TagDirectory`] и
//! [`EntityRatings`] — `catalog`,
//! [`UserDirectory`] — `auth`, [`InterestDirectory`] — `social` (интересы и «сущность нужна
//! пользователям»).
//! Реализации собирает `app` и кладёт в [`AppState`](crate::AppState); в тестах их можно
//! подменить: `state.entities = Arc::new(Fake)`.
//!
//! Методы пакетные (`by_ids`): список из 20 рецензий — один запрос за авторами, а не 20.

use crate::{AppResult, AppState};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use utoipa::ToSchema;
use uuid::Uuid;

pub use async_trait::async_trait;

/// Сущность каталога в чужих ответах: ровно столько, сколько нужно для ссылки на карточку.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, ToSchema)]
pub struct EntityRef {
    pub id: Uuid,
    /// `movie`, `series`, `book`, `game`.
    #[schema(example = "movie")]
    pub kind: String,
    #[schema(example = "dune-2021")]
    pub slug: String,
    #[schema(example = "Дюна")]
    pub title: String,
    pub cover_url: Option<String>,
    /// Дата выхода: по году фронтенд различает «Дюна (1984)» и «Дюна (2021)». `null` — неизвестна.
    #[schema(example = "2021-10-22")]
    pub release_date: Option<chrono::NaiveDate>,
}

/// Человек каталога (автор, режиссёр, актёр) в чужих ответах: ссылка на его страницу.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, ToSchema)]
pub struct PersonRef {
    pub id: Uuid,
    #[schema(example = "denis-villeneuve")]
    pub slug: String,
    #[schema(example = "Дени Вильнёв")]
    pub full_name: String,
    pub photo_url: Option<String>,
}

/// Студия каталога в чужих ответах: ссылка на её страницу.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, ToSchema)]
pub struct StudioRef {
    pub id: Uuid,
    #[schema(example = "legendary-pictures")]
    pub slug: String,
    #[schema(example = "Legendary Pictures")]
    pub name: String,
    pub logo_url: Option<String>,
}

/// Тег или жанр каталога в чужих ответах.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, ToSchema)]
pub struct TagRef {
    pub id: Uuid,
    #[schema(example = "sci-fi")]
    pub slug: String,
    #[schema(example = "Научная фантастика")]
    pub name: String,
    /// `genre` или `tag`.
    #[schema(example = "genre")]
    pub kind: String,
}

/// Пользователь в чужих ответах (автор рецензии, владелец коллекции, подписчик).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, ToSchema)]
pub struct UserRef {
    pub id: Uuid,
    #[schema(example = "user")]
    pub username: String,
    #[schema(example = "Обычный пользователь")]
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

/// То, что показывает только страница профиля: в [`UserRef`] этому не место — он стоит рядом с
/// каждой рецензией и каждым сообщением.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, ToSchema)]
pub struct UserDetails {
    /// «О себе», до 1000 символов.
    pub bio: Option<String>,
    /// Открыл ли владелец свою аналитику всем.
    pub stats_public: bool,
    /// Когда зарегистрировался.
    pub created_at: chrono::DateTime<chrono::Utc>,
}

/// Сущности каталога. Реализует `catalog`.
#[async_trait]
pub trait EntityDirectory: Send + Sync {
    /// Сущность по slug, `None` — нет такой.
    async fn by_slug(&self, slug: &str) -> AppResult<Option<EntityRef>>;
    /// Сущности по id. Несуществующих id в ответе нет.
    async fn by_ids(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, EntityRef>>;
    /// Сущности по slug'ам (ключ — slug). Несуществующих в ответе нет.
    async fn by_slugs(&self, slugs: &[String]) -> AppResult<HashMap<String, EntityRef>>;
    /// Краткие описания по id: без HTML, до 1000 символов (по границе предложения или слова).
    /// Нет описания — нет ключа. По умолчанию пусто (подменные справочники в тестах).
    /// Сколько сущностей каждого типа (`movie`, `series`, `book`, `game`) среди переданных.
    /// Нужен аналитике профиля: «оценено 30 фильмов и 12 книг» — один запрос вместо выборки
    /// всех `EntityRef` ради одного поля.
    async fn kind_counts(&self, ids: &[Uuid]) -> AppResult<HashMap<String, i64>>;

    async fn overviews(&self, _ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        Ok(HashMap::new())
    }
}

/// Пользователи. Реализует `auth`.
#[async_trait]
pub trait UserDirectory: Send + Sync {
    /// Активный пользователь по username (без учёта регистра). Заблокированный — `None`.
    async fn by_username(&self, username: &str) -> AppResult<Option<UserRef>>;
    /// Пользователи по id, включая заблокированных: их рецензии и коллекции остаются видны.
    async fn by_ids(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, UserRef>>;
    /// Активные пользователи по username (без учёта регистра), ключ — username в нижнем
    /// регистре. Для `@упоминаний` в чате: один запрос на сообщение, не по запросу на имя.
    async fn by_usernames(&self, usernames: &[String]) -> AppResult<HashMap<String, UserRef>>;
    /// Активные пользователи по подстроке username или имени, до `limit` штук: автодополнение
    /// «@» в чате и поиск людей. Порядок — по близости к запросу. `exclude` — кого не отдавать
    /// (блокировки живут в `social`, оно их и передаёт).
    async fn search(&self, q: &str, limit: i64, exclude: &[Uuid]) -> AppResult<Vec<UserRef>>;
    /// Подтверждён ли email: без этого нельзя начать переписку (защита от рассылок).
    async fn is_verified(&self, id: Uuid) -> AppResult<bool>;

    /// Поля для страницы профиля: «о себе», видимость аналитики, дата регистрации.
    /// `None` — нет такого пользователя или он заблокирован.
    async fn details(&self, id: Uuid) -> AppResult<Option<UserDetails>>;
    /// Сколько активных пользователей всего. Нужно `social`: участник системной комнаты чата —
    /// каждый, строк в `chat_room_members` для неё нет, а `members_count` отдавать надо.
    async fn count(&self) -> AppResult<i64>;
}

/// Люди каталога. Реализует `catalog`. По slug — только публичные (есть работы в видимых
/// сущностях или работ нет вовсе), по id — все.
#[async_trait]
pub trait PersonDirectory: Send + Sync {
    async fn by_slug(&self, slug: &str) -> AppResult<Option<PersonRef>>;
    async fn by_ids(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, PersonRef>>;
}

/// Теги и жанры каталога. Реализует `catalog`.
#[async_trait]
pub trait TagDirectory: Send + Sync {
    async fn by_slug(&self, slug: &str) -> AppResult<Option<TagRef>>;
    async fn by_ids(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, TagRef>>;
}

/// Премия или её церемония для чата и реалтайма: `slug` — адрес раздела (`oscar`,
/// `oscar-2024`), `year` заполнен у церемонии.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::FromRow, ToSchema)]
pub struct AwardRoomRef {
    pub id: Uuid,
    #[schema(example = "oscar-2024")]
    pub slug: String,
    #[schema(example = "Оскар")]
    pub title: String,
    /// Год церемонии; `null` — комната премии целиком.
    #[schema(example = 2024)]
    pub year: Option<i32>,
    pub logo_url: Option<String>,
}

/// Премии каталога и их церемонии. Реализует `catalog`; `social` держит на них комнаты чата,
/// `realtime` — каналы.
#[async_trait]
pub trait AwardDirectory: Send + Sync {
    /// По адресу раздела: `oscar` — премия, `oscar-2024` — её церемония. Нет такой — `None`.
    async fn by_slug(&self, slug: &str) -> AppResult<Option<AwardRoomRef>>;
    /// По id премий и церемоний разом: в одном списке приходят и те, и другие.
    async fn by_ids(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, AwardRoomRef>>;
}

/// Интересы пользователей. Реализует `social`, пользуется `realtime` (автоподписка).
#[async_trait]
pub trait InterestDirectory: Send + Sync {
    /// Сущности, которые пользователь добавил в интересы.
    async fn entity_ids(&self, user_id: Uuid) -> AppResult<Vec<Uuid>>;
    /// Люди в интересах пользователя.
    async fn person_ids(&self, user_id: Uuid) -> AppResult<Vec<Uuid>>;
    /// Теги в интересах пользователя.
    async fn tag_ids(&self, user_id: Uuid) -> AppResult<Vec<Uuid>>;
    /// Свои комнаты чата, в которые пользователь вступил (комнат премий здесь нет).
    async fn room_ids(&self, user_id: Uuid) -> AppResult<Vec<Uuid>>;
    /// Премии и церемонии, в чат которых пользователь вступил: id из `awards` и
    /// `award_editions`, как их принимает [`AwardDirectory::by_ids`].
    async fn award_ids(&self, user_id: Uuid) -> AppResult<Vec<Uuid>>;
    /// Какие из `person_ids` нужны пользователям (в интересах, есть чат). `catalog` не удаляет
    /// таких, даже когда у человека не осталось работ (перенос в архив).
    async fn people_in_use(&self, person_ids: &[Uuid]) -> AppResult<HashSet<Uuid>>;
    /// Какие из `entity_ids` нужны пользователям: в интересах, рецензиях, коллекциях, отметках,
    /// реакциях или темах форума. `catalog` не переносит такие сущности в холодный архив —
    /// удаление строки стёрло бы каскадом пользовательские данные.
    async fn entities_in_use(&self, entity_ids: &[Uuid]) -> AppResult<HashSet<Uuid>>;
}

/// Сводка оценок сущности: средняя (без округления) и сколько оценок.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatingStats {
    /// `None` — оценок нет.
    pub average: Option<f64>,
    pub count: i64,
}

/// Оценки сущностей для каталога: `social` (владелец рецензий) сообщает сводки, `catalog` хранит
/// их у себя для сортировок списка (`popular`, `rating`). Реализует `catalog`.
///
/// Значения абсолютные, не приращения: повтор и пропущенный вызов исправляет следующий.
#[async_trait]
pub trait EntityRatings: Send + Sync {
    /// Заменить сводки этих сущностей. Удалённые сущности пропускаются.
    async fn set(&self, stats: &[(Uuid, RatingStats)]) -> AppResult<()>;
    /// Заменить все сводки: у сущностей, которых нет в `stats`, оценок нет.
    async fn replace_all(&self, stats: &[(Uuid, RatingStats)]) -> AppResult<()>;
}

/// Комната чата: сущность, человек или тег каталога (по их id) или своя комната админа (по id
/// комнаты).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatRoom {
    Entity(Uuid),
    Person(Uuid),
    Tag(Uuid),
    /// Премия целиком (`award:oscar`); id — строки `awards`.
    Award(Uuid),
    /// Церемония премии (`award:oscar-2024`); id — строки `award_editions`. Снаружи это тот же
    /// вид комнаты `award`, разделены они только внутри: у каждой своя колонка и свой FK.
    AwardEdition(Uuid),
    Room(Uuid),
    /// Личная переписка 1:1 (`dm:<id>`); id — сама комната, как у [`ChatRoom::Room`].
    Dm(Uuid),
}

/// Чат для `realtime`: сообщения, пришедшие по WebSocket (`chat.send`, `chat.read`), пишет
/// владелец таблиц чата. Реализует `social`. Событие (`chat.message.created`, `chat.read`)
/// реализация публикует сама. Исключение из «publish после commit»: сообщения и «прочитано»
/// пишутся в БД пачкой (`social::chat_batcher`), событие уходит сразу — до записи.
#[async_trait]
pub trait Chat: Send + Sync {
    /// Отправить сообщение от `user_id` (ответ на `reply_to` той же комнаты, с картинкой
    /// `attachment_id` из `POST /chat/attachments` — тогда текст необязателен). Возвращает
    /// сообщение в виде для клиента. Ошибки: 400 — текст или `reply_to`, 404 — нет сущности,
    /// 429 — лимит частоты.
    async fn send(
        &self,
        state: &AppState,
        user_id: Uuid,
        room: ChatRoom,
        body: &str,
        reply_to: Option<Uuid>,
        attachment_id: Option<Uuid>,
    ) -> AppResult<Value>;
    /// Прочитано до `message_id` включительно (назад не двигается). 404 — нет такого сообщения
    /// в комнате.
    async fn read(
        &self,
        state: &AppState,
        user_id: Uuid,
        room: ChatRoom,
        message_id: Uuid,
    ) -> AppResult<()>;
    /// Своя комната по slug (`room:<slug>`): id и slug. Нет — `None`.
    async fn room_by_slug(&self, state: &AppState, slug: &str)
        -> AppResult<Option<(Uuid, String)>>;
    /// slug своих комнат по id (удалённые пропускаются).
    async fn room_slugs(&self, state: &AppState, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>>;
    /// id личных переписок пользователя: `realtime` подписывает каналы `dm:<id>` сам.
    /// Имя канала — сам id, читать ничего не нужно.
    async fn dm_room_ids(&self, state: &AppState, user_id: Uuid) -> AppResult<Vec<Uuid>>;
    /// Участник ли пользователь этой переписки: доступ к истории и к панели.
    async fn dm_member(&self, state: &AppState, dm_id: Uuid, user_id: Uuid) -> AppResult<bool>;
    /// Дописать в БД всё, что ждёт пакетной записи, и дождаться. Перед чтением чата по REST
    /// (свои только что отправленные сообщения видны сразу) и при остановке сервера.
    /// Пустая очередь — сразу.
    async fn flush(&self) {}
}

/// Студии каталога. Реализует `catalog`. Нужен `social`: комментарии к странице студии.
#[async_trait]
pub trait StudioDirectory: Send + Sync {
    async fn by_slug(&self, slug: &str) -> AppResult<Option<StudioRef>>;
    async fn by_ids(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, StudioRef>>;
}

/// Лайки и оценки людей каталога. Реализует `social` (таблица его), читает `catalog`: кнопка
/// «Нравится» на странице человека рисуется из самой страницы, без второго запроса.
#[async_trait]
pub trait PersonLikes: Send + Sync {
    /// Сколько лайков у каждого из переданных людей; людей без лайков в ответе нет.
    async fn counts(&self, person_ids: &[Uuid]) -> AppResult<HashMap<Uuid, i64>>;
    /// Кого из переданных лайкнул этот пользователь.
    async fn mine(&self, user_id: Uuid, person_ids: &[Uuid]) -> AppResult<HashSet<Uuid>>;
    /// Средняя оценка людей (`person_ratings`, 1–10); людей без оценок в ответе нет. Каталог
    /// кладёт её в страницу человека — она статическая, отдельного запроса за сводкой нет.
    async fn ratings(&self, person_ids: &[Uuid]) -> AppResult<HashMap<Uuid, RatingStats>>;
    /// Реакции-эмодзи на людей (`person_reactions`): по убыванию числа, при равенстве — какая
    /// появилась раньше. Людей без реакций в ответе нет. Тоже для статической страницы.
    async fn reactions(&self, person_ids: &[Uuid]) -> AppResult<HashMap<Uuid, Vec<(String, i64)>>>;
}

/// Свои оценки пользователя. Реализует `social` (рецензии его), читает `catalog`: на таблетке
/// сезона в шапке сериала стоит и средняя оценка, и своя — без второго запроса к `social`.
///
/// Сводки по сущностям каталог держит у себя (`entity_ratings`, их присылает
/// [`EntityRatings`]); здесь — только «что поставил этот пользователь».
#[async_trait]
pub trait UserRatings: Send + Sync {
    /// Оценки пользователя для этих сущностей, 1–10. Сущностей без его оценки в ответе нет.
    async fn mine(&self, user_id: Uuid, entity_ids: &[Uuid]) -> AppResult<HashMap<Uuid, i16>>;
}

/// Все справочники разом: аргумент [`AppState::new`](crate::AppState::new).
#[derive(Clone)]
pub struct Directories {
    pub entities: Arc<dyn EntityDirectory>,
    pub users: Arc<dyn UserDirectory>,
    pub interests: Arc<dyn InterestDirectory>,
    pub ratings: Arc<dyn EntityRatings>,
    pub chat: Arc<dyn Chat>,
    pub people: Arc<dyn PersonDirectory>,
    pub tags: Arc<dyn TagDirectory>,
    pub awards: Arc<dyn AwardDirectory>,
    pub studios: Arc<dyn StudioDirectory>,
    pub person_likes: Arc<dyn PersonLikes>,
    pub user_ratings: Arc<dyn UserRatings>,
}
