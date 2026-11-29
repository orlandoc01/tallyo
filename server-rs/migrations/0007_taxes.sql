CREATE TABLE tax_profiles (
    id INTEGER PRIMARY KEY,
    owner_id INTEGER NOT NULL REFERENCES owners(id) ON DELETE CASCADE,
    year INTEGER NOT NULL,
    filing_status TEXT NOT NULL,
    resident_state TEXT NOT NULL,
    created_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    updated_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    UNIQUE (owner_id, year)
);

CREATE TABLE tax_pay_stubs (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES tax_profiles(id) ON DELETE CASCADE,
    employer TEXT NOT NULL,
    medicare_wages_cents INTEGER NOT NULL,
    k401_deferrals_cents INTEGER NOT NULL,
    other_pre_tax_cents INTEGER NOT NULL,
    social_security_wages_cents INTEGER NOT NULL,
    federal_withheld_cents INTEGER NOT NULL,
    social_security_withheld_cents INTEGER NOT NULL,
    medicare_withheld_cents INTEGER NOT NULL,
    state_withheld_cents INTEGER NOT NULL,
    sdi_withheld_cents INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    updated_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
);

CREATE TABLE tax_dividends (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES tax_profiles(id) ON DELETE CASCADE,
    fund TEXT NOT NULL,
    institution TEXT,
    gross_cents INTEGER NOT NULL,
    qualified_cents INTEGER NOT NULL,
    us_government_cents INTEGER NOT NULL,
    foreign_tax_paid_cents INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    updated_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
);

CREATE TABLE tax_items (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES tax_profiles(id) ON DELETE CASCADE,
    item_group TEXT NOT NULL,
    name TEXT NOT NULL,
    amount_cents INTEGER NOT NULL,
    created_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now')),
    updated_at DATETIME NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ','now'))
);

CREATE INDEX idx_tax_pay_stubs_profile ON tax_pay_stubs(profile_id);
CREATE INDEX idx_tax_dividends_profile ON tax_dividends(profile_id);
CREATE INDEX idx_tax_items_profile ON tax_items(profile_id);
