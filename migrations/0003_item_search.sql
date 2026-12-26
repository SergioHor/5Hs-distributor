-- Migration number: 0003
-- Full-text search over product name and SKU.

-- External-content FTS5 index: the text stays in `items`, only the index lives
-- here. Accents are ignored, so 'lampara' finds 'Lámpara'.
CREATE VIRTUAL TABLE items_fts USING fts5 (
    name,
    sku,
    content = 'items',
    content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

-- Index the items that already exist.
INSERT INTO items_fts (items_fts) VALUES ('rebuild');

-- Keep the index current. Stock and price changes do not touch it.
CREATE TRIGGER trg_items_fts_insert AFTER INSERT ON items
BEGIN
    INSERT INTO items_fts (rowid, name, sku) VALUES (NEW.id, NEW.name, NEW.sku);
END;

CREATE TRIGGER trg_items_fts_delete AFTER DELETE ON items
BEGIN
    INSERT INTO items_fts (items_fts, rowid, name, sku) VALUES ('delete', OLD.id, OLD.name, OLD.sku);
END;

CREATE TRIGGER trg_items_fts_update AFTER UPDATE OF name, sku ON items
BEGIN
    INSERT INTO items_fts (items_fts, rowid, name, sku) VALUES ('delete', OLD.id, OLD.name, OLD.sku);
    INSERT INTO items_fts (rowid, name, sku) VALUES (NEW.id, NEW.name, NEW.sku);
END;
