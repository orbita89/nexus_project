-- Жанр «Аниме» у фильмов и сериалов: японская анимация и явная стилизация под неё.
-- До сих пор аниме попадало только в общий «Анимация». Привязки ставит
-- scripts/catalog-import/tags_llm.py (apply, по признаку is_anime ответа модели), не миграция.
INSERT INTO tags (slug, name, kind) VALUES ('anime', 'Аниме', 'genre')
ON CONFLICT (slug) DO NOTHING;
