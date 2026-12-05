DROP INDEX idx_transactions_datetime_id;

CREATE INDEX idx_transactions_datetime_group_id
ON transactions(datetime DESC, COALESCE(parent_id, id) DESC, id DESC);
