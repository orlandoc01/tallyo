-- Used by the split mutations, the update/delete guards and the split resolvers.
-- name: SplitStates :many
SELECT id, parent_id, is_split, pending, amount_cents
FROM transactions
WHERE id IN (sqlc.slice('ids'));

-- Used by the splitParts loader, the split mutations and the sync remainder line.
-- name: SplitPartStates :many
SELECT id, CAST(parent_id AS INTEGER) AS original_id, amount_cents, is_split_remainder, split_position
FROM transactions
WHERE parent_id IN (sqlc.slice('original_ids'))
ORDER BY parent_id, split_position, id;

-- Used by splitTransaction for a new part and by sync for the remainder line.
-- name: InsertSplitPart :one
INSERT INTO transactions (
  source, external_id, parent_id, split_position, is_split_remainder,
  account_id, amount_cents, datetime, posted_datetime, merchant_name, original_name,
  logo_url, plaid_category, category_id, is_reviewed, is_recurring, is_hidden, pending, notes
)
SELECT
  'split', 'split-' || lower(hex(randomblob(12))), o.id,
  CAST(@split_position AS INTEGER), CAST(@is_split_remainder AS BOOLEAN),
  o.account_id, CAST(@amount_cents AS INTEGER), o.datetime, o.posted_datetime,
  CASE WHEN CAST(@set_merchant_name AS BOOLEAN) = 1 THEN CAST(sqlc.narg('merchant_name') AS TEXT) ELSE o.merchant_name END,
  o.original_name, o.logo_url, o.plaid_category,
  CAST(@category_id AS INTEGER), CAST(@is_reviewed AS BOOLEAN), o.is_recurring,
  COALESCE(CAST(sqlc.narg('is_hidden') AS BOOLEAN), o.is_hidden), 0, CAST(sqlc.narg('notes') AS TEXT)
FROM transactions o
WHERE o.id = @original_id
RETURNING id;

-- Used by splitTransaction for a part sent with its id.
-- name: UpdateSplitPart :exec
UPDATE transactions
SET amount_cents = @amount_cents,
    category_id = @category_id,
    split_position = @split_position,
    is_reviewed = 1,
    merchant_name = CASE WHEN CAST(@set_merchant_name AS BOOLEAN) = 1 THEN sqlc.narg('merchant_name') ELSE merchant_name END,
    notes = CASE WHEN CAST(@set_notes AS BOOLEAN) = 1 THEN sqlc.narg('notes') ELSE notes END,
    is_hidden = COALESCE(sqlc.narg('is_hidden'), is_hidden),
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id
  AND parent_id = @original_id;

-- Used by splitTransaction when a new part sends no tags.
-- name: CopyOriginalTagsToSplitPart :exec
INSERT OR IGNORE INTO transaction_tags (transaction_id, tag_id)
SELECT p.id, tt.tag_id
FROM transactions p
JOIN transaction_tags tt ON tt.transaction_id = p.parent_id
WHERE p.id = @part_id;

-- name: MarkTransactionSplit :exec
UPDATE transactions
SET is_split = 1,
    staged_for_llm = 0,
    awaiting_split = 0,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- name: RestoreUnsplitTransaction :exec
UPDATE transactions
SET is_split = 0,
    is_reviewed = 0,
    unsplit_by_user = 1,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- name: DeleteSplitParts :exec
DELETE FROM transactions
WHERE parent_id = @original_id;

-- Used after a sync or import rewrites a split original.
-- name: CopyOriginalFieldsToSplitParts :exec
UPDATE transactions
SET account_id = @account_id,
    datetime = @datetime,
    posted_datetime = @posted_datetime,
    original_name = sqlc.narg('original_name')
WHERE parent_id = @original_id;

-- name: ResizeSplitRemainder :exec
UPDATE transactions
SET amount_cents = @amount_cents,
    is_reviewed = 0,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- Used by CSV import to find the part a split_of row names.
-- name: SplitPartForImport :one
SELECT p.id, p.amount_cents, p.category_id
FROM transactions p
JOIN transactions o ON o.id = p.parent_id
WHERE p.source = 'split'
  AND p.external_id = @external_id
  AND o.external_id = @split_of;

-- Used by CSV import to record whether a split rule matched the row.
-- name: SetAwaitingSplit :exec
UPDATE transactions
SET awaiting_split = @awaiting_split
WHERE id = @id;
