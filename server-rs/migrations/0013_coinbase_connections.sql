CREATE TABLE coinbase_connections (
    created_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    id INTEGER PRIMARY KEY,
    key_name TEXT NOT NULL,
    last_synced_at DATETIME,
    next_balance_sync_at DATETIME,
    org_id TEXT NOT NULL,
    private_key TEXT NOT NULL,
    sync_error TEXT,
    updated_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
);

CREATE UNIQUE INDEX idx_coinbase_connections_org_id ON coinbase_connections(org_id);

INSERT INTO balance_sync_schedules (id, balance_sync_cron)
VALUES ('coinbase', '30 16 * * *')
ON CONFLICT (id) DO NOTHING;
