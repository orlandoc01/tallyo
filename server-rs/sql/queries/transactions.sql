-- Used by GraphQL mutation updateTransaction and bulkUpdateTransactions via transactions/db.Store.
-- name: UpdateTransactionFieldsByIDs :execrows
UPDATE transactions
SET merchant_name = CASE WHEN CAST(@set_merchant_name AS BOOLEAN) = 1 THEN sqlc.narg('merchant_name') ELSE merchant_name END,
    notes = CASE WHEN CAST(@set_notes AS BOOLEAN) = 1 THEN sqlc.narg('notes') ELSE notes END,
    is_recurring = CASE WHEN CAST(@set_recurring AS BOOLEAN) = 1 THEN @is_recurring ELSE is_recurring END,
    is_hidden = CASE WHEN CAST(@set_hidden AS BOOLEAN) = 1 THEN @is_hidden ELSE is_hidden END,
    category_id = CASE WHEN CAST(@set_category AS BOOLEAN) = 1 THEN @category_id ELSE category_id END,
    is_reviewed = CASE WHEN CAST(@set_category AS BOOLEAN) = 1 THEN 1 ELSE is_reviewed END,
    staged_for_llm = CASE WHEN CAST(@set_category AS BOOLEAN) = 1 THEN 0 ELSE staged_for_llm END,
    pfc2_categorized = CASE WHEN CAST(@set_category AS BOOLEAN) = 1 THEN 0 ELSE pfc2_categorized END,
    awaiting_split = CASE WHEN CAST(@set_category AS BOOLEAN) = 1 THEN 0 ELSE awaiting_split END,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id IN (sqlc.slice('ids'));

-- Used by GraphQL mutation createTransaction to insert manually sourced
-- transactions, and by the CSV import flow as the first (insert) half of its
-- upsert. A (source, external_id) conflict does nothing and returns no row
-- (sql.ErrNoRows): manual creation reads that as "retry with a new synthetic
-- ID"; import reads it as "fall back to UpdateTransactionBySourceExternalID".
-- name: InsertTransaction :one
INSERT INTO transactions (
  source,
  external_id,
  account_id,
  amount_cents,
  datetime,
  posted_datetime,
  merchant_name,
  original_name,
  category_id,
  is_reviewed,
  is_recurring,
  is_hidden,
  pending,
  notes
)
VALUES (
  @source,
  @external_id,
  @account_id,
  @amount_cents,
  @datetime,
  @posted_datetime,
  @merchant_name,
  @original_name,
  @category_id,
  @is_reviewed,
  @is_recurring,
  @is_hidden,
  0,
  @notes
)
ON CONFLICT(source, external_id) DO NOTHING
RETURNING id;

-- Used by the CSV import flow when InsertTransaction found an existing row
-- for (source, external_id); mirrors the fields InsertTransaction sets on a
-- fresh insert.
-- name: UpdateTransactionBySourceExternalID :one
UPDATE transactions
SET account_id = @account_id,
    amount_cents = @amount_cents,
    datetime = @datetime,
    posted_datetime = @posted_datetime,
    merchant_name = CASE WHEN is_split = 1 THEN merchant_name ELSE @merchant_name END,
    original_name = @original_name,
    category_id = CASE WHEN is_split = 1 THEN category_id ELSE @category_id END,
    is_reviewed = CASE WHEN is_split = 1 THEN is_reviewed ELSE @is_reviewed END,
    is_recurring = CASE WHEN is_split = 1 THEN is_recurring ELSE @is_recurring END,
    is_hidden = CASE WHEN is_split = 1 THEN is_hidden ELSE @is_hidden END,
    notes = CASE WHEN is_split = 1 THEN notes ELSE @notes END,
    staged_for_llm = 0,
    pfc2_categorized = 0,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE source = @source AND external_id = @external_id
RETURNING id, is_split;

-- Used by GraphQL query transactions / MCP (transactions/db.Store.Transactions), the CSV
-- export page (ExportTransactionPage), Transaction-by-id, and the node batch loader.
-- name: TransactionRecords :many
SELECT
  t.id, t.source, t.external_id, t.amount_cents,
  t.datetime, t.posted_datetime, t.merchant_name, t.original_name, t.logo_url,
  t.plaid_category, t.is_recurring, t.is_reviewed, t.is_hidden, t.pending,
  t.notes, t.created_at, t.updated_at, t.is_split_remainder,
  CAST(COALESCE(t.parent_id, t.id) AS INTEGER) AS split_group,
  CAST(COALESCE((SELECT o.external_id FROM transactions o WHERE o.id = t.parent_id), '') AS TEXT) AS split_of,
  sqlc.embed(a),
  o.name AS owner_name,
  sqlc.embed(cr)
FROM transactions t
JOIN accounts a ON a.id = t.account_id
JOIN owners o ON o.id = a.owner_id
JOIN category_rows cr ON cr.cat_id = t.category_id
WHERE -- :switch @cursor none datetime_gt datetime_lt amount_gt amount_lt default=none
  t.staged_for_llm = 0
  AND t.id IN (sqlc.slice('ids')) -- :if @ids
  AND t.is_split = 0 -- :flag @skip_split_originals
  AND t.id IN (SELECT rowid FROM transactions_fts WHERE transactions_fts MATCH @search_match) -- :if @search_match
  AND t.datetime >= @datetime_from -- :if @datetime_from
  AND t.datetime <  @datetime_to -- :if @datetime_to
  AND t.category_id IN (sqlc.slice('category_ids')) -- :if @category_ids
  AND t.id IN (SELECT transaction_id FROM transaction_tags WHERE transaction_tags.tag_id IN (sqlc.slice('tag_ids'))) -- :if @tag_ids
  AND t.id NOT IN (SELECT transaction_id FROM transaction_tags) -- :flag @untagged
  AND t.account_id IN (sqlc.slice('account_ids')) -- :if @account_ids
  AND a.owner_id IN (sqlc.slice('owner_ids')) -- :if @owner_ids
  AND t.is_reviewed = @is_reviewed -- :if @is_reviewed
  AND t.is_recurring = @is_recurring -- :if @is_recurring
  AND t.pending = @is_pending -- :if @is_pending
  AND t.is_hidden = @is_hidden -- :if @is_hidden
  AND instr(lower(coalesce(t.merchant_name, t.original_name, '')), @merchant_prefix) > 0 -- :if @merchant_prefix
  AND instr(lower(coalesce(t.original_name, '')), @original_prefix) > 0 -- :if @original_prefix
  AND t.amount_cents =  @exact_amount -- :if @exact_amount
  AND t.amount_cents >= @amount_min -- :if @amount_min
  AND t.amount_cents <= @amount_max -- :if @amount_max
  AND cr.group_kind != 'TRANSFER' -- :flag @exclude_transfers
  AND cr.group_kind != 'INCOME' -- :flag @exclude_income
  AND TRUE -- :case @none
  AND (t.datetime > @cursor_datetime OR (t.datetime = @cursor_datetime AND (COALESCE(t.parent_id, t.id) > CAST(@cursor_group AS INTEGER) OR (COALESCE(t.parent_id, t.id) = CAST(@cursor_group AS INTEGER) AND t.id > @cursor_id)))) -- :case @datetime_gt
  AND (t.datetime < @cursor_datetime OR (t.datetime = @cursor_datetime AND (COALESCE(t.parent_id, t.id) < CAST(@cursor_group AS INTEGER) OR (COALESCE(t.parent_id, t.id) = CAST(@cursor_group AS INTEGER) AND t.id < @cursor_id)))) -- :case @datetime_lt
  AND (t.amount_cents > @cursor_amount OR (t.amount_cents = @cursor_amount AND t.id > @cursor_id)) -- :case @amount_gt
  AND (t.amount_cents < @cursor_amount OR (t.amount_cents = @cursor_amount AND t.id < @cursor_id)) -- :case @amount_lt
ORDER BY -- :switch @order amount_asc amount_desc datetime_asc datetime_desc id_asc id_desc default=id_asc
  t.amount_cents ASC, t.id ASC,   -- :case @amount_asc
  t.amount_cents DESC, t.id DESC, -- :case @amount_desc
  t.datetime ASC, COALESCE(t.parent_id, t.id) ASC, t.id ASC, -- :case @datetime_asc
  t.datetime DESC, COALESCE(t.parent_id, t.id) DESC, t.id DESC, -- :case @datetime_desc
  t.id ASC,                       -- :case @id_asc
  t.id DESC                       -- :case @id_desc
LIMIT @row_limit;

-- Used by transactions/db.Store.Transactions for the total count of a filtered list.
-- name: CountTransactionRecords :one
SELECT COUNT(t.id) AS total_count
FROM transactions t
JOIN accounts a ON a.id = t.account_id -- :if @owner_ids
JOIN category_rows cr ON cr.cat_id = t.category_id -- :if @excluded_kinds
WHERE
  t.staged_for_llm = 0
  AND t.id IN (sqlc.slice('ids')) -- :if @ids
  AND t.is_split = 0 -- :flag @skip_split_originals
  AND t.id IN (SELECT rowid FROM transactions_fts WHERE transactions_fts MATCH @search_match) -- :if @search_match
  AND t.datetime >= @datetime_from -- :if @datetime_from
  AND t.datetime <  @datetime_to -- :if @datetime_to
  AND t.category_id IN (sqlc.slice('category_ids')) -- :if @category_ids
  AND t.id IN (SELECT transaction_id FROM transaction_tags WHERE transaction_tags.tag_id IN (sqlc.slice('tag_ids'))) -- :if @tag_ids
  AND t.id NOT IN (SELECT transaction_id FROM transaction_tags) -- :flag @untagged
  AND t.account_id IN (sqlc.slice('account_ids')) -- :if @account_ids
  AND a.owner_id IN (sqlc.slice('owner_ids')) -- :if @owner_ids
  AND t.is_reviewed = @is_reviewed -- :if @is_reviewed
  AND t.is_recurring = @is_recurring -- :if @is_recurring
  AND t.pending = @is_pending -- :if @is_pending
  AND t.is_hidden = @is_hidden -- :if @is_hidden
  AND instr(lower(coalesce(t.merchant_name, t.original_name, '')), @merchant_prefix) > 0 -- :if @merchant_prefix
  AND instr(lower(coalesce(t.original_name, '')), @original_prefix) > 0 -- :if @original_prefix
  AND t.amount_cents =  @exact_amount -- :if @exact_amount
  AND t.amount_cents >= @amount_min -- :if @amount_min
  AND t.amount_cents <= @amount_max -- :if @amount_max
  -- :if @excluded_kinds
  AND cr.group_kind NOT IN (sqlc.slice('excluded_kinds'))
;

-- Used by GraphQL query transactionsSummary (transactions/db.Store.TransactionsSummary).
-- name: TransactionRecordsSummary :one
SELECT
  COUNT(t.id) AS total_count,
  CAST(COALESCE(SUM(t.amount_cents), 0) AS INTEGER) AS total_amount_cents,
  AVG(t.amount_cents) AS average_amount,
  CAST(COALESCE(MAX(t.amount_cents), 0) AS INTEGER) AS largest_amount_cents,
  CAST(COALESCE(MIN(substr(t.datetime, 1, 10)), '') AS TEXT) AS first_date,
  CAST(COALESCE(MAX(substr(t.datetime, 1, 10)), '') AS TEXT) AS last_date
FROM transactions t
JOIN accounts a ON a.id = t.account_id -- :if @owner_ids
JOIN category_rows cr ON cr.cat_id = t.category_id -- :if @excluded_kinds
WHERE
  t.id IN (sqlc.slice('ids')) -- :if @ids
  AND t.is_split = 0 -- :flag @skip_split_originals
  AND t.id IN (SELECT rowid FROM transactions_fts WHERE transactions_fts MATCH @search_match) -- :if @search_match
  AND t.datetime >= @datetime_from -- :if @datetime_from
  AND t.datetime <  @datetime_to -- :if @datetime_to
  AND t.category_id IN (sqlc.slice('category_ids')) -- :if @category_ids
  AND t.id IN (SELECT transaction_id FROM transaction_tags WHERE transaction_tags.tag_id IN (sqlc.slice('tag_ids'))) -- :if @tag_ids
  AND t.id NOT IN (SELECT transaction_id FROM transaction_tags) -- :flag @untagged
  AND t.account_id IN (sqlc.slice('account_ids')) -- :if @account_ids
  AND a.owner_id IN (sqlc.slice('owner_ids')) -- :if @owner_ids
  AND t.is_reviewed = @is_reviewed -- :if @is_reviewed
  AND t.is_recurring = @is_recurring -- :if @is_recurring
  AND t.pending = @is_pending -- :if @is_pending
  AND t.is_hidden = @is_hidden -- :if @is_hidden
  AND instr(lower(coalesce(t.merchant_name, t.original_name, '')), @merchant_prefix) > 0 -- :if @merchant_prefix
  AND instr(lower(coalesce(t.original_name, '')), @original_prefix) > 0 -- :if @original_prefix
  AND t.amount_cents =  @exact_amount -- :if @exact_amount
  AND t.amount_cents >= @amount_min -- :if @amount_min
  AND t.amount_cents <= @amount_max -- :if @amount_max
  AND cr.group_kind NOT IN (sqlc.slice('excluded_kinds')) -- :if @excluded_kinds
  AND t.staged_for_llm = 0;

-- Used by transactions/db.Store bulk update/delete to resolve target ids from a filter.
-- name: TransactionIDsByFilter :many
SELECT t.id
FROM transactions t
JOIN accounts a ON a.id = t.account_id
JOIN category_rows cr ON cr.cat_id = t.category_id
WHERE
  t.staged_for_llm = 0
  AND t.id IN (sqlc.slice('ids')) -- :if @ids
  AND t.is_split = 0 -- :flag @skip_split_originals
  AND t.id IN (SELECT rowid FROM transactions_fts WHERE transactions_fts MATCH @search_match) -- :if @search_match
  AND t.datetime >= @datetime_from -- :if @datetime_from
  AND t.datetime <  @datetime_to -- :if @datetime_to
  AND t.category_id IN (sqlc.slice('category_ids')) -- :if @category_ids
  AND t.id IN (SELECT transaction_id FROM transaction_tags WHERE transaction_tags.tag_id IN (sqlc.slice('tag_ids'))) -- :if @tag_ids
  AND t.id NOT IN (SELECT transaction_id FROM transaction_tags) -- :flag @untagged
  AND t.account_id IN (sqlc.slice('account_ids')) -- :if @account_ids
  AND a.owner_id IN (sqlc.slice('owner_ids')) -- :if @owner_ids
  AND t.is_reviewed = @is_reviewed -- :if @is_reviewed
  AND t.is_recurring = @is_recurring -- :if @is_recurring
  AND t.pending = @is_pending -- :if @is_pending
  AND t.is_hidden = @is_hidden -- :if @is_hidden
  AND instr(lower(coalesce(t.merchant_name, t.original_name, '')), @merchant_prefix) > 0 -- :if @merchant_prefix
  AND instr(lower(coalesce(t.original_name, '')), @original_prefix) > 0 -- :if @original_prefix
  AND t.amount_cents =  @exact_amount -- :if @exact_amount
  AND t.amount_cents >= @amount_min -- :if @amount_min
  AND t.amount_cents <= @amount_max -- :if @amount_max
  AND cr.group_kind != 'TRANSFER' -- :flag @exclude_transfers
  -- :flag @exclude_income
  AND cr.group_kind != 'INCOME'
;
