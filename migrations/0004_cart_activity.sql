-- Migration number: 0004
-- When each customer's cart last changed, for the "you still have products in
-- your cart" reminder.

CREATE TABLE carts (
    user_id    INTEGER PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    changed_at TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- Carts that already have products.
INSERT INTO carts (user_id, changed_at)
SELECT user_id, MAX(added_at) FROM cart_items GROUP BY user_id;

-- Adding, removing and changing a quantity all count as a change. Triggers
-- cover every way of changing a cart, including the future checkout.
CREATE TRIGGER trg_cart_items_insert AFTER INSERT ON cart_items
BEGIN
    INSERT INTO carts (user_id, changed_at) VALUES (NEW.user_id, datetime('now'))
    ON CONFLICT (user_id) DO UPDATE SET changed_at = excluded.changed_at;
END;

CREATE TRIGGER trg_cart_items_update AFTER UPDATE OF quantity ON cart_items
WHEN NEW.quantity <> OLD.quantity
BEGIN
    INSERT INTO carts (user_id, changed_at) VALUES (NEW.user_id, datetime('now'))
    ON CONFLICT (user_id) DO UPDATE SET changed_at = excluded.changed_at;
END;

-- An UPDATE, not an insert: when a user is deleted their cart lines go too,
-- and there must be no new row for a user who no longer exists.
CREATE TRIGGER trg_cart_items_delete AFTER DELETE ON cart_items
BEGIN
    UPDATE carts SET changed_at = datetime('now') WHERE user_id = OLD.user_id;
END;
