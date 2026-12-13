-- Used by the Coinbase link flow to create the key row.
-- name: InsertCoinbaseConnection :one
INSERT INTO coinbase_connections (key_name, org_id, private_key)
VALUES (@key_name, @org_id, @private_key)
RETURNING id;

-- Used by the Coinbase connection dataloader and updateCoinbaseKey. Never selects the private key.
-- name: CoinbaseConnections :many
SELECT c.id AS connection_id, cb.key_name, cb.last_synced_at, cb.sync_error
FROM coinbase_connections cb
JOIN connections c ON c.source_table = 'coinbase_connections' AND c.source_id = cb.id
WHERE c.id IN (sqlc.slice('connection_ids'))
ORDER BY c.id;

-- Used by the Coinbase balance sync to load the keys to sign with.
-- name: CoinbaseKeySecrets :many
SELECT cb.id, cb.key_name, cb.private_key
FROM coinbase_connections cb
JOIN connections c ON c.source_table = 'coinbase_connections' AND c.source_id = cb.id
WHERE
  c.id = @connection_id -- :if @connection_id
  AND c.is_active = 1 -- :flag @due_only
  AND (cb.next_balance_sync_at IS NULL OR cb.next_balance_sync_at <= @now) -- :flag @due_only
  AND EXISTS (SELECT 1 FROM accounts a WHERE a.connection_id = c.id AND a.manual = 0 AND a.type = 'CRYPTO_WALLET' AND a.is_closed = 0) -- :flag @due_only
ORDER BY cb.created_at, c.id;

-- Used by GraphQL mutation updateCoinbaseKey to replace a rotated or expired key in place and make the connection due.
-- name: UpdateCoinbaseKey :execrows
UPDATE coinbase_connections
SET key_name = @key_name,
    org_id = @org_id,
    private_key = @private_key,
    sync_error = NULL,
    next_balance_sync_at = NULL,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = (
    SELECT source_id
    FROM connections
    WHERE connections.id = @connection_id
      AND connections.source_table = 'coinbase_connections'
  );

-- Used by the Coinbase balance sync to record a completed sync and schedule the next one.
-- name: SetCoinbaseBalanceSynced :exec
UPDATE coinbase_connections
SET last_synced_at = @last_synced_at,
    next_balance_sync_at = @next_balance_sync_at,
    sync_error = NULL,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- Used by the Coinbase balance sync to record why the last sync failed. A rejected key also moves to the next schedule slot.
-- name: SetCoinbaseSyncError :exec
UPDATE coinbase_connections
SET sync_error = @sync_error,
    next_balance_sync_at = COALESCE(sqlc.narg('next_balance_sync_at'), next_balance_sync_at),
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- Used by the Coinbase balance sync to find the one account that holds every Coinbase balance.
-- name: CoinbaseAccountID :one
SELECT a.id
FROM accounts a
JOIN connections c ON c.id = a.connection_id
WHERE c.source_table = 'coinbase_connections'
  AND c.source_id = @coinbase_id
  AND a.manual = 0
  AND a.type = 'CRYPTO_WALLET';

-- Used by deleteConnection to remove the underlying coinbase_connections row.
-- name: DeleteCoinbaseConnection :exec
DELETE FROM coinbase_connections
WHERE id = @id;
