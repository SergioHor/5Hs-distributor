-- Migration number: 0005
-- One key per purchase attempt, created by the browser. If the answer to a
-- purchase is lost and the browser tries again, the same key finds the order
-- that was already placed instead of placing a second one.

ALTER TABLE orders ADD COLUMN checkout_key TEXT;

-- Orders without a key (older ones) do not conflict with each other.
CREATE UNIQUE INDEX idx_orders_checkout_key ON orders (user_id, checkout_key);
