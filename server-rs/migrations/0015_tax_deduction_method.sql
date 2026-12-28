ALTER TABLE tax_profiles ADD COLUMN deduction_method TEXT NOT NULL DEFAULT 'STANDARD';

CREATE TABLE tax_deductions (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES tax_profiles(id) ON DELETE CASCADE,
    deduction_group TEXT NOT NULL,
    name TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    updated_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
);

CREATE INDEX idx_tax_deductions_profile ON tax_deductions(profile_id);
