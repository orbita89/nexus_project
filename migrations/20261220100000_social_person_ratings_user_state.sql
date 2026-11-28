-- 1. Оценки людям каталога (1–10), как оценка произведения, но без рецензии: «как я оцениваю этого
--    режиссёра / актёра». Одна оценка на пару, повторная — правка.
-- 2. Версия личного состояния пользователя (`user_state`): снимок «моего» (интересы, отметки,
--    лайки, заметки, свои оценки, реакции) отдаётся одним запросом GET /users/me/state с ETag по
--    версии. Любая запись в личные таблицы поднимает версию триггером, поэтому повторный запрос
--    с If-None-Match — одна строка по PK и 304, без сборки снимка.
-- FK на `people` допустим: колонка-ссылка своя, а данные человека social читает справочником.

CREATE TABLE person_ratings (
    person_id  uuid        NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    rating     smallint    NOT NULL CHECK (rating BETWEEN 1 AND 10),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (person_id, user_id)
);

-- PK (person_id, …) — сводка человека; свои оценки — по пользователю.
CREATE INDEX person_ratings_user_idx ON person_ratings (user_id, created_at DESC);

CREATE TRIGGER person_ratings_set_updated_at
    BEFORE UPDATE ON person_ratings
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Строку создаёт GET /users/me/state (лениво), триггеры её только обновляют: вставка из триггера
-- при удалении пользователя (каскад по его строкам) нарушила бы FK.
CREATE TABLE user_state (
    user_id    uuid        PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    version    bigint      NOT NULL DEFAULT 1,
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE FUNCTION social_bump_user_state() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    UPDATE user_state SET version = version + 1, updated_at = now()
     WHERE user_id = CASE WHEN TG_OP = 'DELETE' THEN OLD.user_id ELSE NEW.user_id END;
    RETURN NULL;
END
$$;

-- Вставка и удаление — во всех личных таблицах. Правка — только там, где меняется то, что лежит
-- в снимке: у рецензии это оценка (голоса и комментарии меняют счётчики строки — не версия
-- автора), у отметки — вид, у заметки — текст, у оценки человека — значение.
CREATE TRIGGER user_interests_bump_state AFTER INSERT OR DELETE ON user_interests
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER user_person_interests_bump_state AFTER INSERT OR DELETE ON user_person_interests
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER user_tag_interests_bump_state AFTER INSERT OR DELETE ON user_tag_interests
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER entity_marks_bump_state AFTER INSERT OR DELETE OR UPDATE OF kind ON entity_marks
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER entity_likes_bump_state AFTER INSERT OR DELETE ON entity_likes
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER person_likes_bump_state AFTER INSERT OR DELETE ON person_likes
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER entity_reactions_bump_state AFTER INSERT OR DELETE ON entity_reactions
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER entity_notes_bump_state AFTER INSERT OR DELETE OR UPDATE OF body ON entity_notes
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER person_notes_bump_state AFTER INSERT OR DELETE OR UPDATE OF body ON person_notes
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER reviews_bump_state AFTER INSERT OR DELETE OR UPDATE OF rating ON reviews
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
CREATE TRIGGER person_ratings_bump_state AFTER INSERT OR DELETE OR UPDATE OF rating ON person_ratings
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
