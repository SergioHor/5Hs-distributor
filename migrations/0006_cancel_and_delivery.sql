-- Migration number: 0006
-- Pickup or delivery, and cancelling an order.

-- NULL only for orders placed before this choice existed.
ALTER TABLE orders ADD COLUMN fulfilment TEXT CHECK (fulfilment IN ('pickup', 'delivery'));

-- Copied into the order, so changing the account's address later does not
-- redirect an order that was already placed.
ALTER TABLE orders ADD COLUMN delivery_address TEXT;

-- NULL while the order stands. Kept apart from `status`, which then still
-- tells how far the order had got when it was cancelled.
ALTER TABLE orders ADD COLUMN cancelled_at TEXT;

-- Cancelling puts the products back in stock. As a trigger it is part of the
-- same step as the cancellation, and cannot run twice for one order.
CREATE TRIGGER trg_orders_cancel_restock AFTER UPDATE OF cancelled_at ON orders
WHEN OLD.cancelled_at IS NULL AND NEW.cancelled_at IS NOT NULL
BEGIN
    UPDATE items
    SET stock = stock + (SELECT quantity FROM order_items WHERE order_id = NEW.id AND item_id = items.id)
    WHERE id IN (SELECT item_id FROM order_items WHERE order_id = NEW.id);
END;

-- A cancelled order is final: its stock may already be sold to someone else.
CREATE TRIGGER trg_orders_cancelled_is_final BEFORE UPDATE OF status, cancelled_at ON orders
WHEN OLD.cancelled_at IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'order is cancelled');
END;
