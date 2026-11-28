-- Голос за подборку (`collection_likes`) тоже лежит в снимке «моего» (GET /users/me/state):
-- поднимаем версию и при нём, иначе 304 отдал бы старый голос. Отдельной миграцией —
-- 20261220100000 уже применена.
CREATE TRIGGER collection_likes_bump_state
    AFTER INSERT OR DELETE OR UPDATE OF value ON collection_likes
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
