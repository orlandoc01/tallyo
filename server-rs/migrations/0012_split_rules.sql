CREATE TABLE rule_split_lines (
    id INTEGER PRIMARY KEY,
    rule_id INTEGER NOT NULL REFERENCES rules(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    allocation TEXT NOT NULL CHECK (allocation IN ('FIXED', 'PERCENT', 'REMAINDER')),
    amount_cents INTEGER,
    percent_bp INTEGER,
    category_id INTEGER NOT NULL REFERENCES categories(id),
    merchant_name TEXT,
    notes TEXT,
    is_hidden BOOLEAN NOT NULL DEFAULT 0,
    UNIQUE (rule_id, position),
    CHECK ((allocation = 'FIXED') = (amount_cents IS NOT NULL)),
    CHECK ((allocation = 'PERCENT') = (percent_bp IS NOT NULL))
);

CREATE INDEX idx_rule_split_lines_category ON rule_split_lines(category_id);

CREATE TABLE rule_split_line_tags (
    line_id INTEGER NOT NULL REFERENCES rule_split_lines(id) ON DELETE CASCADE,
    tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (line_id, tag_id)
);

CREATE INDEX idx_rule_split_line_tags_tag ON rule_split_line_tags(tag_id);

CREATE TRIGGER categories_split_rules_bd
BEFORE DELETE ON categories
BEGIN
    DELETE FROM rules WHERE id IN (SELECT rule_id FROM rule_split_lines WHERE category_id = OLD.id);
END;

-- Set at sync when a split rule matched the row without splitting it.
ALTER TABLE transactions ADD COLUMN awaiting_split BOOLEAN NOT NULL DEFAULT 0;

-- Set when the user removes this transaction's split; a split rule never splits it again.
ALTER TABLE transactions ADD COLUMN unsplit_by_user BOOLEAN NOT NULL DEFAULT 0;
