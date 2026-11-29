-- Пометки в книгах (закладки, выделения) — в снимке «моего» признаком `annotations` у книги:
-- страница книги не спрашивает их, если их нет. Появилась первая или удалена последняя — новая
-- версия снимка (правка текста пометки признак не меняет).
CREATE TRIGGER book_annotations_bump_state AFTER INSERT OR DELETE ON book_annotations
    FOR EACH ROW EXECUTE FUNCTION social_bump_user_state();
