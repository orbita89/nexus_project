-- Жанр «Аниме» всем фильмам и сериалам с жанром «Анимация» и страной Япония (metadata.countries
-- содержит "JP"). Без нейросети: так размечается весь каталог, а не только топ, который прошёл
-- через tags_llm.py. Повтор безопасен (ON CONFLICT); у получивших жанр сдвигается updated_at
-- (правило Flat First: любая правка каталога — новая версия карточки).
WITH added AS (
    INSERT INTO entity_tags (entity_id, tag_id)
    SELECT e.id, anime.id
    FROM entities e
    JOIN entity_tags et ON et.entity_id = e.id
    JOIN tags animation ON animation.id = et.tag_id AND animation.slug = 'animation'
    CROSS JOIN (SELECT id FROM tags WHERE slug = 'anime') anime
    WHERE e.kind IN ('movie', 'series')
      AND e.metadata -> 'countries' ? 'JP'
    ON CONFLICT DO NOTHING
    RETURNING entity_id
)
UPDATE entities SET updated_at = now() WHERE id IN (SELECT entity_id FROM added);
