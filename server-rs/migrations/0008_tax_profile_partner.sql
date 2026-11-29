ALTER TABLE tax_profiles ADD COLUMN partner_owner_id INTEGER REFERENCES owners(id) ON DELETE SET NULL;
