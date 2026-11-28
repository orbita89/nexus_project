-- Реакции-эмодзи на человека каталога — как entity_reactions у произведения: любое эмодзи,
-- несколько разных от одного пользователя. Счётчики каталог кладёт в статическую страницу
-- человека (справочник PersonLikes::reactions), свои — в снимке «моего» (user_state).
CREATE TABLE person_reactions (
    person_id  uuid        NOT NULL REFERENCES people (id) ON DELETE CASCADE,
    user_id    uuid        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    emoji      text        NOT NULL CHECK (octet_length(emoji) BETWEEN 1 AND 64),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (person_id, user_id, emoji)
);
CREATE INDEX person_reactions_user_idx ON person_reactions (user_id);

CREATE TRIGGER person_reactions_bump_state AFTER INSERT OR DELETE ON person_reactions
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
