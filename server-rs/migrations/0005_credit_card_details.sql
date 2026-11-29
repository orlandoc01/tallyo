ALTER TABLE accounts ADD COLUMN opened_at TEXT;
ALTER TABLE accounts ADD COLUMN closed_at TEXT;

CREATE TABLE credit_card_details (
    account_id INTEGER PRIMARY KEY REFERENCES accounts(id) ON DELETE CASCADE,
    annual_fee_cents INTEGER,
    annual_fee_date TEXT,
    created_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    credit_limit_cents INTEGER,
    is_business BOOLEAN NOT NULL DEFAULT 0,
    updated_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
);
