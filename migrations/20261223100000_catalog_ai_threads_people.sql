-- Обсуждение с ИИ — не только книги, но и человека каталога: у обсуждения ровно одна цель.
ALTER TABLE ai_threads
    ALTER COLUMN entity_id DROP NOT NULL,
    ADD COLUMN person_id uuid REFERENCES people (id) ON DELETE CASCADE,
    ADD CONSTRAINT ai_threads_one_target CHECK (num_nonnulls(entity_id, person_id) = 1);
CREATE INDEX ai_threads_person_idx ON ai_threads (user_id, person_id, updated_at DESC)
    WHERE person_id IS NOT NULL;
