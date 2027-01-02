-- Development seed data. LOCAL USE ONLY: never run this against production.
-- Every account below shares a publicly known development password.
-- Run with: npm run db:seed

-- Categories ---------------------------------------------------------------
INSERT INTO categories (id, name) VALUES
    (1, 'Tools'),
    (2, 'Fasteners'),
    (3, 'Electrical'),
    (4, 'Plumbing'),
    (5, 'Paint');

-- Suppliers ----------------------------------------------------------------
INSERT INTO suppliers (id, name, contact) VALUES
    (1, 'Acme Hardware Supply', 'sales@acme.example'),
    (2, 'Northwind Industrial', 'orders@northwind.example'),
    (3, 'Contoso Electric',     'info@contoso.example');

-- Items (several with stock <= 5 to exercise the low-stock alert) -----------
INSERT INTO items (id, sku, name, description, image_key, stock, category_id, supplier_id) VALUES
    (1,  'TL-HAM-16',  'Claw Hammer 16 oz',          'Steel claw hammer with fiberglass handle.',   'items/tl-ham-16.jpg',  42, 1, 1),
    (2,  'TL-SCR-6PC', 'Screwdriver Set 6 pcs',      'Phillips and flat-head screwdrivers.',        'items/tl-scr-6pc.jpg', 3,  1, 1),
    (3,  'TL-DRL-18V', 'Cordless Drill 18V',         '18V drill with two batteries and charger.',   'items/tl-drl-18v.jpg', 5,  1, 2),
    (4,  'FS-WS-100',  'Wood Screws 4x40mm (100)',   'Box of 100 zinc-plated wood screws.',         'items/fs-ws-100.jpg',  250, 2, 2),
    (5,  'FS-AN-50',   'Wall Anchors 8mm (50)',      'Nylon wall plugs, pack of 50.',               'items/fs-an-50.jpg',   120, 2, 2),
    (6,  'EL-CBL-25',  'Electrical Cable 2.5mm 100m','Copper cable roll, 2.5mm, 100 m.',            'items/el-cbl-25.jpg',  12, 3, 3),
    (7,  'EL-SW-1G',   'Light Switch Single',        'Single-gang light switch, white.',            'items/el-sw-1g.jpg',   0,  3, 3),
    (8,  'PL-PVC-40',  'PVC Pipe 40mm x 3m',         'PVC drainage pipe, 40 mm diameter.',          'items/pl-pvc-40.jpg',  30, 4, 2),
    (9,  'PL-TAP-KIT', 'Kitchen Tap',                'Single-lever kitchen mixer tap.',             'items/pl-tap-kit.jpg', 4,  4, 1),
    (10, 'PT-WHT-4L',  'Interior Paint White 4L',    'Matte interior latex paint, white.',          'items/pt-wht-4l.jpg',  60, 5, 1);

-- An inactive (hidden) item: kept for order history, not shown in the catalog.
INSERT INTO items (id, sku, name, description, stock, category_id, supplier_id, is_active) VALUES
    (11, 'TL-OLD-01', 'Discontinued Saw', 'No longer sold.', 0, 1, 1, 0);

-- Prices: one row per item per tier (retail > hardware_store > corporate) ---
INSERT INTO item_prices (item_id, tier, price_cents) VALUES
    (1,  'retail', 1999),  (1,  'hardware_store', 1499),  (1,  'corporate', 1399),
    (2,  'retail', 2499),  (2,  'hardware_store', 1899),  (2,  'corporate', 1749),
    (3,  'retail', 8999),  (3,  'hardware_store', 6999),  (3,  'corporate', 6499),
    (4,  'retail',  899),  (4,  'hardware_store',  649),  (4,  'corporate',  599),
    (5,  'retail',  599),  (5,  'hardware_store',  429),  (5,  'corporate',  389),
    (6,  'retail', 7499),  (6,  'hardware_store', 5799),  (6,  'corporate', 5399),
    (7,  'retail',  349),  (7,  'hardware_store',  249),  (7,  'corporate',  229),
    (8,  'retail', 1299),  (8,  'hardware_store',  949),  (8,  'corporate',  899),
    (9,  'retail', 4599),  (9,  'hardware_store', 3499),  (9,  'corporate', 3199),
    (10, 'retail', 3299),  (10, 'hardware_store', 2499),  (10, 'corporate', 2299),
    (11, 'retail', 1599),  (11, 'hardware_store', 1199),  (11, 'corporate', 1099);

-- Users: one per role. Local development only: every account has the password
-- 'dev-password-123'. Never load this file into a remote database. ----------
INSERT INTO users (id, username, password_hash, first_name, last_name, address, birthday, role, phone) VALUES
    (1, 'admin',      'pbkdf2-sha256$100000$ab0fb1239659b38638a50a99a50c7516$a290e4afb30c3c6ed1e9515fa97c6a4f7484c34e18d6cc6643beb8327b083f17', 'Ada',    'Admin',     '1 Warehouse Rd',   '1985-04-12', 'admin', '555 0100'),
    (2, 'jretail',    'pbkdf2-sha256$100000$71f37502e5535e7b16b543a82f512e07$7b88fd3afd580f11136fb4b306766c6b894aefc612c32614d60feb5ac84a6381', 'Jamie',  'Retail',    '22 Elm St',        '1992-09-30', 'retail', '555 0101'),
    (3, 'hstore',     'pbkdf2-sha256$100000$9cc18ca501ecef403f94d1a13f0b254c$8fd0a45bb44bf9a98c9d64a9220538058da5d0a1a37c0127d2e9b217c701f1b1', 'Hector', 'Hardware',  '5 Main Ave',       '1978-01-05', 'hardware_store', '555 0102'),
    (4, 'corp-buyer', 'pbkdf2-sha256$100000$0aef3ff953545e6cbc9a8758e7449124$7249421dcf87b9bcc19650c469f6f353b1e44306daffc1aa63247f2c841ea5a7', 'Carla',  'Corporate', '100 Business Park', '1988-06-18', 'corporate', '555 0103');

-- Carts ---------------------------------------------------------------------
INSERT INTO cart_items (user_id, item_id, quantity) VALUES
    (2, 1, 1),
    (2, 4, 2),
    (3, 6, 3),
    (4, 5, 20);

-- Orders in several lifecycle states, with price snapshots -------------------
INSERT INTO orders (id, user_id, status, total_cents, created_at) VALUES
    (1, 3, 'paid',                 6*5799 + 10*649, '2026-11-02 10:15:00'),
    (2, 3, 'ready',                2*6999,          '2026-11-20 14:30:00'),
    (3, 4, 'pending_payment',      50*389 + 20*599, '2026-11-25 09:00:00'),
    (4, 4, 'pending_confirmation', 5*2299,          '2026-12-01 16:45:00'),
    (5, 2, 'forthcoming',          1999 + 1599,     '2026-10-10 11:00:00');

INSERT INTO order_items (order_id, item_id, quantity, unit_price_cents) VALUES
    (1, 6, 6,  5799),
    (1, 4, 10, 649),
    (2, 3, 2,  6999),
    (3, 5, 50, 389),
    (3, 4, 20, 599),
    (4, 10, 5, 2299),
    (5, 1, 1,  1999),
    (5, 11, 1, 1599);
