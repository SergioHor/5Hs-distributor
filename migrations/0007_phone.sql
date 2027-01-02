-- Migration number: 0007
-- Phone numbers, so the distributor can reach a customer about an order.

-- Optional: older accounts have none, and it is only needed to buy.
ALTER TABLE users ADD COLUMN phone TEXT;

-- Copied into the order, like the delivery address. NULL only for orders
-- placed before phone numbers existed.
ALTER TABLE orders ADD COLUMN contact_phone TEXT;
