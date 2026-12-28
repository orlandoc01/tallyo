-- A stored amount with the same sign as the raw Plaid amount has not been negated yet.
-- CASE keeps json_extract away from invalid JSON, which would abort the statement.
UPDATE transactions
SET amount_cents = -amount_cents
WHERE COALESCE(parent_id, id) IN (
  SELECT id
  FROM transactions
  WHERE source = 'plaid'
    AND CASE WHEN json_valid(raw_provider_json) THEN
      json_extract(raw_provider_json, '$.investment_transaction_id') IS NOT NULL
      AND (json_extract(raw_provider_json, '$.type'), json_extract(raw_provider_json, '$.subtype'))
        IN (VALUES ('buy', 'contribution'), ('sell', 'distribution'))
      AND amount_cents * json_extract(raw_provider_json, '$.amount') > 0
    END
);
