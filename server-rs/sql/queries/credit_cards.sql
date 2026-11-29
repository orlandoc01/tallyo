-- Used by GraphQL query creditCardStats: every CREDIT account with its institution and the stat-bearing card columns.
-- name: ListCreditCards :many
SELECT
  sqlc.embed(a),
  o.name AS owner_name,
  c.name AS connection_name,
  d.credit_limit_cents,
  d.annual_fee_date
FROM accounts a
JOIN owners o ON o.id = a.owner_id
LEFT JOIN connections c ON c.id = a.connection_id
LEFT JOIN credit_card_details d ON d.account_id = a.id
WHERE a.type = 'CREDIT'
  AND a.owner_id IN (sqlc.slice('owner_ids')) -- :if @owner_ids
ORDER BY o.name, a.name;
