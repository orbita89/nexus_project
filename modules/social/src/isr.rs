//! Перерисовка статических страниц фронтенда (ISR) после правок в social: человек каталога
//! (лайки, оценки, реакции — `/people/{slug}`) и подборки редакции (особые коллекции —
//! `/collections/{slug}`, их список `/collections` и главная, где они тоже показаны).
//!
//! Сигнал уходит в фоне: ошибка ISR правку не отменяет — страница догонит при следующей правке
//! или пересборке из админки. Коллекции пользователей (`/collections/{uuid}`) живые — их не
//! трогаем; их лента `/collections/all` перерисовывается таймером фронтенда (раз в 15 минут).

use shared::{AppResult, AppState};
use uuid::Uuid;

/// Перерисовать адреса в фоне. ISR выключен — ничего.
pub(crate) fn republish(state: &AppState, paths: Vec<String>) {
    if paths.is_empty() || !state.isr.is_enabled() {
        return;
    }
    let state = state.clone();
    tokio::spawn(async move {
        if let Err(error) = state.isr.revalidate(&paths).await {
            tracing::warn!(%error, ?paths, "ISR revalidate failed");
        }
    });
}

/// slug коллекции, если она особая (подборка редакции); обычная или удалённая — `None`.
pub(crate) async fn featured_slug(state: &AppState, id: Uuid) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        "SELECT slug FROM collections WHERE id = $1 AND featured_position IS NOT NULL",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .flatten())
}

/// Адреса подборки редакции до и после правки: страницы со старым и новым slug и их «Похожие» (старые перерисуются в редирект и уйдут с диска), список подборок `/collections` и главная.
pub(crate) fn collection_paths(before: Option<String>, after: Option<String>) -> Vec<String> {
    if before.is_none() && after.is_none() {
        return Vec::new();
    }
    let mut slugs: Vec<String> = before.into_iter().chain(after).collect();
    slugs.dedup();
    // «Похожие» — тоже статика (связи). Обсуждение живое: от подборки там только заголовок.
    let mut paths: Vec<String> = slugs
        .iter()
        .flat_map(|slug| ["", "/similar"].map(|sub| format!("/collections/{slug}{sub}")))
        .collect();
    paths.extend(["/collections".to_owned(), "/".to_owned()]);
    paths
}

/// Перерисовать подборку редакции, если она была или стала особой.
pub(crate) fn republish_collection(
    state: &AppState,
    before: Option<String>,
    after: Option<String>,
) {
    republish(state, collection_paths(before, after));
}

#[cfg(test)]
mod tests {
    use super::collection_paths;

    #[test]
    fn ordinary_collection_has_no_static_pages() {
        assert!(collection_paths(None, None).is_empty());
    }

    #[test]
    fn slug_change_republishes_old_and_new() {
        let page = |slug: &str| ["", "/similar"].map(|sub| format!("/collections/{slug}{sub}"));
        let mut both: Vec<String> = page("top-10").into_iter().chain(page("best-10")).collect();
        both.extend(["/collections".into(), "/".into()]);
        assert_eq!(
            collection_paths(Some("top-10".into()), Some("best-10".into())),
            both
        );
        let mut same: Vec<String> = page("top-10").into();
        same.extend(["/collections".into(), "/".into()]);
        assert_eq!(
            collection_paths(Some("top-10".into()), Some("top-10".into())),
            same
        );
    }
}
