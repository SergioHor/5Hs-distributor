-- Migration number: 0001
-- Initial schema for the 5H's Distributor catalog and ordering platform.
--
-- Conventions
--   * Money is stored as INTEGER cents to avoid floating-point rounding errors.
--   * Timestamps are ISO-8601 UTC text, e.g. '2026-12-03 21:58:00'.
--   * Enumerations (roles, tiers, order states) are enforced with CHECK constraints.
--   * Foreign keys are enforced by D1 by default.

-- ---------------------------------------------------------------------------
-- Users
-- ---------------------------------------------------------------------------
-- `role` decides permissions and which price tier the user sees.
-- It is only visible to and editable by administrators.
CREATE TABLE users (
    id            INTEGER PRIMARY KEY,
    username      TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT    NOT NULL,
    first_name    TEXT    NOT NULL,
    last_name     TEXT    NOT NULL,
    address       TEXT,
    birthday      TEXT,   -- 'YYYY-MM-DD'
    role          TEXT    NOT NULL DEFAULT 'retail'
                  CHECK (role IN ('retail', 'hardware_store', 'corporate', 'admin')),
    created_at    TEXT    NOT NULL DEFAULT (datetime('now')),
    updated_at    TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- ---------------------------------------------------------------------------
-- Catalog
-- ---------------------------------------------------------------------------
CREATE TABLE categories (
    id   INTEGER PRIMARY KEY,
    name TEXT    NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE suppliers (
    id      INTEGER PRIMARY KEY,
    name    TEXT    NOT NULL UNIQUE,
    contact TEXT
);

-- Items are soft-hidden with `is_active = 0` instead of deleted,
-- so past orders keep pointing to a valid item.
CREATE TABLE items (
    id          INTEGER PRIMARY KEY,
    sku         TEXT    NOT NULL UNIQUE COLLATE NOCASE,  -- product code, used by the Excel bulk upload
    name        TEXT    NOT NULL,
    description TEXT,
    image_key   TEXT,   -- object-storage key of the product image
    stock       INTEGER NOT NULL DEFAULT 0 CHECK (stock >= 0),
    category_id INTEGER REFERENCES categories (id) ON DELETE SET NULL,
    supplier_id INTEGER REFERENCES suppliers (id) ON DELETE SET NULL,
    is_active   INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    updated_at  TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_items_name     ON items (name COLLATE NOCASE);
CREATE INDEX idx_items_category ON items (category_id);
CREATE INDEX idx_items_supplier ON items (supplier_id);
CREATE INDEX idx_items_stock    ON items (stock);  -- admin low-stock view (stock <= 5)

-- One price per item per customer tier. Guests have no tier and see no price.
-- Administrators can read every tier's price.
CREATE TABLE item_prices (
    item_id     INTEGER NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    tier        TEXT    NOT NULL CHECK (tier IN ('retail', 'hardware_store', 'corporate')),
    price_cents INTEGER NOT NULL CHECK (price_cents >= 0),
    PRIMARY KEY (item_id, tier)
) WITHOUT ROWID;

-- ---------------------------------------------------------------------------
-- Shopping cart (server-side, one per user, shared across devices)
-- ---------------------------------------------------------------------------
CREATE TABLE cart_items (
    user_id  INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    item_id  INTEGER NOT NULL REFERENCES items (id) ON DELETE CASCADE,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    added_at TEXT    NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (user_id, item_id)
) WITHOUT ROWID;

CREATE INDEX idx_cart_items_item ON cart_items (item_id);

-- ---------------------------------------------------------------------------
-- Orders
-- ---------------------------------------------------------------------------
CREATE TABLE orders (
    id          INTEGER PRIMARY KEY,
    user_id     INTEGER NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    status      TEXT    NOT NULL DEFAULT 'pending_confirmation'
                CHECK (status IN (
                    'pending_confirmation',
                    'forthcoming',
                    'almost_ready',
                    'ready',
                    'pending_payment',
                    'paid'
                )),
    total_cents INTEGER NOT NULL DEFAULT 0 CHECK (total_cents >= 0),
    created_at  TEXT    NOT NULL DEFAULT (datetime('now')),
    updated_at  TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- Order history and "repeat last order".
CREATE INDEX idx_orders_user_created ON orders (user_id, created_at DESC);
-- Admin view of orders by state.
CREATE INDEX idx_orders_status ON orders (status);

-- `unit_price_cents` is a snapshot of the price at purchase time,
-- so later price changes never rewrite order history.
CREATE TABLE order_items (
    order_id         INTEGER NOT NULL REFERENCES orders (id) ON DELETE CASCADE,
    item_id          INTEGER NOT NULL REFERENCES items (id) ON DELETE RESTRICT,
    quantity         INTEGER NOT NULL CHECK (quantity > 0),
    unit_price_cents INTEGER NOT NULL CHECK (unit_price_cents >= 0),
    PRIMARY KEY (order_id, item_id)
) WITHOUT ROWID;

CREATE INDEX idx_order_items_item ON order_items (item_id);

-- ---------------------------------------------------------------------------
-- Keep updated_at current
-- ---------------------------------------------------------------------------
CREATE TRIGGER trg_users_updated_at AFTER UPDATE ON users
FOR EACH ROW WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE users SET updated_at = datetime('now') WHERE id = NEW.id;
END;

CREATE TRIGGER trg_items_updated_at AFTER UPDATE ON items
FOR EACH ROW WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE items SET updated_at = datetime('now') WHERE id = NEW.id;
END;

CREATE TRIGGER trg_orders_updated_at AFTER UPDATE ON orders
FOR EACH ROW WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE orders SET updated_at = datetime('now') WHERE id = NEW.id;
END;
