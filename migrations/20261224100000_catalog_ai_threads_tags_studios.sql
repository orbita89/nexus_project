-- Обсуждение с ИИ — ещё и тега/жанра и студии: у обсуждения по-прежнему ровно одна цель.
ALTER TABLE ai_threads
    ADD COLUMN tag_id uuid REFERENCES tags (id) ON DELETE CASCADE,
    ADD COLUMN studio_id uuid REFERENCES studios (id) ON DELETE CASCADE,
    DROP CONSTRAINT ai_threads_one_target,
    ADD CONSTRAINT ai_threads_one_target
        CHECK (num_nonnulls(entity_id, person_id, tag_id, studio_id) = 1);
CREATE INDEX ai_threads_tag_idx ON ai_threads (user_id, tag_id, updated_at DESC)
    WHERE tag_id IS NOT NULL;
CREATE INDEX ai_threads_studio_idx ON ai_threads (user_id, studio_id, updated_at DESC)
    WHERE studio_id IS NOT NULL;
