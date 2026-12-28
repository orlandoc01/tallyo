-- Used by GraphQL mutation setTaxProfile: one profile per owner and year.
-- name: UpsertTaxProfile :one
INSERT INTO tax_profiles (owner_id, year, filing_status, resident_state, partner_owner_id)
VALUES (@owner_id, @year, @filing_status, @resident_state, @partner_owner_id)
ON CONFLICT(owner_id, year) DO UPDATE SET
  filing_status = excluded.filing_status,
  resident_state = excluded.resident_state,
  partner_owner_id = excluded.partner_owner_id,
  updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
RETURNING id;

-- name: TaxProfileByID :one
SELECT sqlc.embed(p), o.name AS owner_name, partner.name AS partner_name
FROM tax_profiles p
JOIN owners o ON o.id = p.owner_id
LEFT JOIN owners partner ON partner.id = p.partner_owner_id
WHERE p.id = @id;

-- name: TaxProfileByOwnerYear :one
SELECT sqlc.embed(p), o.name AS owner_name, partner.name AS partner_name
FROM tax_profiles p
JOIN owners o ON o.id = p.owner_id
LEFT JOIN owners partner ON partner.id = p.partner_owner_id
WHERE p.owner_id = @owner_id AND p.year = @year;

-- Used by GraphQL query taxProfiles: newest year first.
-- name: ListTaxProfiles :many
SELECT sqlc.embed(p), o.name AS owner_name, partner.name AS partner_name
FROM tax_profiles p
JOIN owners o ON o.id = p.owner_id
LEFT JOIN owners partner ON partner.id = p.partner_owner_id
WHERE p.owner_id IN (sqlc.slice('owner_ids')) -- :if @owner_ids
ORDER BY p.year DESC, o.name, p.id;

-- Used by GraphQL mutations setTaxDeductionMethod and setTaxProfile.
-- name: SetTaxProfileDeductionMethod :exec
UPDATE tax_profiles
SET deduction_method = @deduction_method,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- name: DeleteTaxProfile :execrows
DELETE FROM tax_profiles WHERE id = @id;

-- Profiles filing with the owner, or with the owner's new partner, revert to SINGLE with no
-- partner; residentState is kept. The pair itself is left alone. A null year covers all years.
-- name: UnpairTaxProfiles :many
UPDATE tax_profiles
SET partner_owner_id = NULL,
    filing_status = 'SINGLE',
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE (partner_owner_id = @owner_id OR partner_owner_id = sqlc.narg('new_partner_owner_id'))
  AND owner_id <> @owner_id
  AND (owner_id <> sqlc.narg('new_partner_owner_id') OR sqlc.narg('new_partner_owner_id') IS NULL)
  AND (year = sqlc.narg('year') OR sqlc.narg('year') IS NULL)
RETURNING id;

-- name: CreateTaxPayStub :one
INSERT INTO tax_pay_stubs (
  profile_id, employer, medicare_wages_cents, k401_deferrals_cents, other_pre_tax_cents,
  social_security_wages_cents, federal_withheld_cents, social_security_withheld_cents,
  medicare_withheld_cents, state_withheld_cents, sdi_withheld_cents, hsa_contributions_cents
)
VALUES (
  @profile_id, @employer, @medicare_wages_cents, @k401_deferrals_cents, @other_pre_tax_cents,
  @social_security_wages_cents, @federal_withheld_cents, @social_security_withheld_cents,
  @medicare_withheld_cents, @state_withheld_cents, @sdi_withheld_cents, @hsa_contributions_cents
)
RETURNING id;

-- name: UpdateTaxPayStub :exec
UPDATE tax_pay_stubs
SET employer = @employer,
    medicare_wages_cents = @medicare_wages_cents,
    k401_deferrals_cents = @k401_deferrals_cents,
    other_pre_tax_cents = @other_pre_tax_cents,
    social_security_wages_cents = @social_security_wages_cents,
    federal_withheld_cents = @federal_withheld_cents,
    social_security_withheld_cents = @social_security_withheld_cents,
    medicare_withheld_cents = @medicare_withheld_cents,
    state_withheld_cents = @state_withheld_cents,
    sdi_withheld_cents = @sdi_withheld_cents,
    hsa_contributions_cents = @hsa_contributions_cents,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- Joins the profile so the node resolver can compute taxableWages without a second lookup.
-- name: TaxPayStubByID :one
SELECT sqlc.embed(s), p.year, p.filing_status, p.owner_id, o.name AS owner_name
FROM tax_pay_stubs s
JOIN tax_profiles p ON p.id = s.profile_id
JOIN owners o ON o.id = p.owner_id
WHERE s.id = @id;

-- name: ListTaxPayStubs :many
SELECT sqlc.embed(s)
FROM tax_pay_stubs s
WHERE s.profile_id = @profile_id
ORDER BY s.id;

-- name: DeleteTaxPayStub :execrows
DELETE FROM tax_pay_stubs WHERE id = @id;

-- name: CreateTaxDividend :one
INSERT INTO tax_dividends (profile_id, fund, institution, gross_cents, qualified_cents, us_government_cents, foreign_tax_paid_cents)
VALUES (@profile_id, @fund, @institution, @gross_cents, @qualified_cents, @us_government_cents, @foreign_tax_paid_cents)
RETURNING id;

-- name: UpdateTaxDividend :exec
UPDATE tax_dividends
SET fund = @fund,
    institution = @institution,
    gross_cents = @gross_cents,
    qualified_cents = @qualified_cents,
    us_government_cents = @us_government_cents,
    foreign_tax_paid_cents = @foreign_tax_paid_cents,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- name: TaxDividendByID :one
SELECT sqlc.embed(d), p.owner_id, o.name AS owner_name
FROM tax_dividends d
JOIN tax_profiles p ON p.id = d.profile_id
JOIN owners o ON o.id = p.owner_id
WHERE d.id = @id;

-- name: ListTaxDividends :many
SELECT sqlc.embed(d)
FROM tax_dividends d
WHERE d.profile_id = @profile_id
ORDER BY d.id;

-- name: DeleteTaxDividend :execrows
DELETE FROM tax_dividends WHERE id = @id;

-- name: CreateTaxItem :one
INSERT INTO tax_items (profile_id, item_group, name, amount_cents)
VALUES (@profile_id, @item_group, @name, @amount_cents)
RETURNING id;

-- name: UpdateTaxItem :exec
UPDATE tax_items
SET item_group = @item_group,
    name = @name,
    amount_cents = @amount_cents,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- name: TaxItemByID :one
SELECT sqlc.embed(i), p.owner_id, o.name AS owner_name
FROM tax_items i
JOIN tax_profiles p ON p.id = i.profile_id
JOIN owners o ON o.id = p.owner_id
WHERE i.id = @id;

-- name: ListTaxItems :many
SELECT sqlc.embed(i)
FROM tax_items i
WHERE i.profile_id = @profile_id
ORDER BY i.id;

-- name: DeleteTaxItem :execrows
DELETE FROM tax_items WHERE id = @id;

-- name: CreateTaxDeduction :one
INSERT INTO tax_deductions (profile_id, deduction_group, name, amount_cents)
VALUES (@profile_id, @deduction_group, @name, @amount_cents)
RETURNING id;

-- name: UpdateTaxDeduction :exec
UPDATE tax_deductions
SET deduction_group = @deduction_group,
    name = @name,
    amount_cents = @amount_cents,
    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
WHERE id = @id;

-- name: TaxDeductionByID :one
SELECT sqlc.embed(d), p.owner_id, o.name AS owner_name
FROM tax_deductions d
JOIN tax_profiles p ON p.id = d.profile_id
JOIN owners o ON o.id = p.owner_id
WHERE d.id = @id;

-- name: ListTaxDeductions :many
SELECT sqlc.embed(d)
FROM tax_deductions d
WHERE d.profile_id = @profile_id
ORDER BY d.id;

-- name: DeleteTaxDeduction :execrows
DELETE FROM tax_deductions WHERE id = @id;
