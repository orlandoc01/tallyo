ALTER TABLE transactions ADD COLUMN parent_id INTEGER REFERENCES transactions(id) ON DELETE CASCADE;
ALTER TABLE transactions ADD COLUMN is_split BOOLEAN NOT NULL DEFAULT 0;
ALTER TABLE transactions ADD COLUMN is_split_remainder BOOLEAN NOT NULL DEFAULT 0;
ALTER TABLE transactions ADD COLUMN split_position INTEGER NOT NULL DEFAULT 0;

CREATE INDEX idx_transactions_parent ON transactions(parent_id) WHERE parent_id IS NOT NULL;

DROP INDEX idx_transactions_staged_for_llm;

CREATE INDEX idx_transactions_staged_for_llm_split ON transactions(staged_for_llm, is_split);

DROP TRIGGER transaction_tags_count_delete;

CREATE TRIGGER transaction_tags_count_delete
AFTER DELETE ON transaction_tags
WHEN NOT EXISTS (SELECT 1 FROM transactions WHERE id = OLD.transaction_id AND is_split = 1)
BEGIN
    UPDATE tags SET transaction_count = transaction_count - 1 WHERE id = OLD.tag_id;
END;

DROP TRIGGER transaction_tags_count_insert;

CREATE TRIGGER transaction_tags_count_insert
AFTER INSERT ON transaction_tags
WHEN NOT EXISTS (SELECT 1 FROM transactions WHERE id = NEW.transaction_id AND is_split = 1)
BEGIN
    UPDATE tags SET transaction_count = transaction_count + 1 WHERE id = NEW.tag_id;
END;

CREATE TRIGGER transactions_split_tag_counts
AFTER UPDATE OF is_split ON transactions
WHEN OLD.is_split <> NEW.is_split
BEGIN
    UPDATE tags
    SET transaction_count = transaction_count + CASE WHEN NEW.is_split = 1 THEN -1 ELSE 1 END
    WHERE id IN (SELECT tag_id FROM transaction_tags WHERE transaction_id = NEW.id);
END;

-- The cascade would fire the count trigger after the original row is gone and count its tags again.
CREATE TRIGGER transactions_split_tags_bd
BEFORE DELETE ON transactions
WHEN OLD.is_split = 1
BEGIN
    DELETE FROM transaction_tags WHERE transaction_id = OLD.id;
END;
