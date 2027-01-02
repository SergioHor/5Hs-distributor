# Distributor Catalog & Ordering Platform

> A full-stack web application for a wholesale distributor, letting customers browse the product catalog, check real-time stock, and place orders with role-based pricing. Built with **Rust**, **Dioxus**, and **Cloudflare's** serverless platform.

![Status](https://img.shields.io/badge/status-in%20development-yellow)
![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)
![Dioxus](https://img.shields.io/badge/frontend-Dioxus-blue)
![Cloudflare](https://img.shields.io/badge/platform-Cloudflare-F38020?logo=cloudflare)

---

## Table of Contents

- [Overview](#overview)
- [Key Features](#key-features)
- [User Roles & Permissions](#user-roles--permissions)
- [Architecture](#architecture)
- [Order Lifecycle](#order-lifecycle)
- [Data Model](#data-model)
- [Getting Started (Local)](#getting-started-local)
- [Tech Stack](#tech-stack)
- [Roadmap](#roadmap)
- [About](#about)

---

## Overview

This project solves a real business problem from my work at a distribution company: customers had no self-service way to check whether an item was in stock or to see the price that applies to them. Every inquiry went through a phone call or message.

The platform provides:

- A **public, searchable catalog** with live stock levels.
- **Tiered pricing** that shows each customer the prices that apply to their account type.
- A **persistent, server-side shopping cart** that follows the user across devices.
- **Bulk ordering** for corporate clients through spreadsheet upload.
- An **admin dashboard** for managing products, users, pricing tiers, and low-stock alerts.

---

## Key Features

### Catalog & Search
- Full-text search by product name and filtering by category tag.
- Product pages with image (click to enlarge), description, and current stock.

### Shopping Cart
- Add and remove items, available to registered users only.
- Carts are stored server-side, so a user can start an order on one computer and finish it on another.
- Order history: users can view past orders and re-add items that are still in stock to a new order.

### Bulk Ordering (Corporate Accounts)
- Upload an Excel file with product codes and quantities, and the cart is filled in automatically.
- One-click **"Repeat last order"** for recurring purchases.

### Administration
- CRUD management of products, product tags, and user pricing tiers.
- Account provisioning: create users and assign them a role/pricing tier.
- **Low-stock alerts:** items with 5 or fewer units are highlighted in red.

---

## User Roles & Permissions

The platform uses **role-based access control (RBAC)**. A user's role decides what they can do and which price list they see.

| Capability                          | Guest | Retail | Hardware Store | Corporate | Admin |
|-------------------------------------|:-----:|:------:|:--------------:|:---------:|:-----:|
| Browse catalog & view stock         |  ✅   |   ✅   |       ✅       |    ✅     |  ✅   |
| View prices                         |  ❌   | Retail | Trade pricing  | Contract pricing | All |
| Shopping cart & checkout            |  ❌   |   ✅   |       ✅       |    ✅     |  —    |
| Order history & reorder             |  ❌   |   ✅   |       ✅       |    ✅     |  —    |
| Bulk order via Excel upload         |  ❌   |   ❌   |       ❌       |    ✅     |  —    |
| Repeat last order                   |  ❌   |   ❌   |       ❌       |    ✅     |  —    |
| Manage products, tags & users       |  ❌   |   ❌   |       ❌       |    ❌     |  ✅   |
| Low-stock dashboard                 |  ❌   |   ❌   |       ❌       |    ❌     |  ✅   |
| Manage customers' orders            |  ❌   |   ❌   |       ❌       |    ❌     |  ✅   |

**Role descriptions**

- **Guest:** unauthenticated visitor. Can explore the catalog and stock levels but cannot see prices or place orders.
- **Retail:** registered individual customer, sees standard retail prices.
- **Hardware Store:** registered reseller (the distributor's core B2B customer), sees trade prices.
- **Corporate:** business account with negotiated contract prices and bulk-ordering tools.
- **Administrator:** internal staff who manage the catalog, users, pricing tiers and customers' orders.

> A user's pricing tier is an internal attribute that only administrators can see and change.

---

## Architecture

The application runs fully serverless on Cloudflare's edge network, so there are no servers to maintain and response times stay low.

```mermaid
flowchart LR
    U[User's Browser] -->|HTTPS| FE[Frontend<br/>Rust + Dioxus]
    FE -->|REST / JSON API| W[Cloudflare Workers<br/>Business logic & auth]
    W --> DB[(Cloudflare D1<br/>SQL database)]
    W --> R2[(Object storage<br/>Product images)]
```

| Layer       | Responsibility |
|-------------|----------------|
| **Frontend**  | Catalog UI, search, cart, order history, admin dashboard. Written in Rust with Dioxus. |
| **Backend**   | Cloudflare Workers handle authentication, authorization (RBAC), pricing rules, cart persistence, and order processing. |
| **Database**  | Cloudflare D1 (SQLite-compatible SQL) stores users, products, carts, and orders. |

**Design decisions**

- **Server-side carts** keep the cart consistent across devices and sessions.
- **Pricing is resolved on the server**, so no price data reaches users who are not allowed to see it.
- **Passwords are never stored in plain text.** Only salted hashes are stored.

---

## Authentication

- **Sessions, not JWTs.** Signing in creates a random 256-bit token kept in an `HttpOnly`, `SameSite=Strict` (and `Secure` over HTTPS) cookie. The database stores only its SHA-256 hash, so a leaked database cannot be replayed. Sessions last 7 days and are revoked on logout or when an admin disables the account.
- **Passwords** are hashed with salted PBKDF2-SHA256 (100,000 iterations, the Workers maximum) using the runtime's native Web Crypto.
- **Roles are read from the database on every request**, so promoting, demoting or disabling a user takes effect immediately.
- **Brute-force protection:** 5 failed sign-ins for a username lock it for 15 minutes. Unknown users, wrong passwords and disabled accounts all get the same response.
- **CSRF:** `SameSite=Strict` cookies plus an `Origin` check on every state-changing request.
- **Registration:** public sign-up always creates a `retail` account. Other roles are assigned by an administrator, who cannot demote or disable their own account.

| Endpoint | Access | Purpose |
|----------|--------|---------|
| `POST /api/auth/register` | Guest | Create a retail account and sign in |
| `POST /api/auth/login` | Guest | Sign in |
| `POST /api/auth/logout` | Anyone | End the session |
| `GET /api/auth/me` | Signed in | Current user and what they can do (never the role or tier) |
| `PUT /api/auth/me` | Signed in | Change one's own phone and address |
| `GET /api/admin/users` | Admin | List users |
| `POST /api/admin/users` | Admin | Create a user with any role |
| `PATCH /api/admin/users/:id` | Admin | Change role or enable/disable |

Handlers for later features guard themselves with one line, for example `auth::require(&req, &db, Capability::UseCart).await?`. The permission matrix lives in `crates/shared/src/role.rs` and a unit test keeps it equal to the table above.

---

## Catalog API

| Endpoint | Access | Purpose |
|----------|--------|---------|
| `GET /api/catalog/items` | Anyone | List and search products, paginated |
| `GET /api/catalog/items/:id` | Anyone | Product details |
| `GET /api/catalog/categories` | Anyone | Categories for the filter |

`/items` accepts `q` (search text), `category` (category id), `page` and `per_page` (default 24, maximum 100).

- **Search** covers product name and SKU, ignores accents, and matches the start of each word: `cord dri` finds "Cordless Drill". Every word must match.
- **Prices depend on the session.** Guests get no price field, customers get `price_cents` for their own tier, and administrators get `tier_prices` with all three. Prices a caller may not see are never read from the database.
- Hidden items (`is_active = 0`) are never returned.

---

## Shopping Cart

The cart belongs to the account, so it is the same on every computer. It never expires: products stay until the customer removes them, empties the cart or places the order.

| Endpoint | Purpose |
|----------|---------|
| `GET /api/cart` | The whole cart, with current prices and stock |
| `POST /api/cart/items/:id` | Add `{"quantity": n}` more of a product |
| `PUT /api/cart/items/:id` | Set the quantity to `{"quantity": n}` |
| `DELETE /api/cart/items/:id` | Remove a product |
| `DELETE /api/cart` | Empty the cart |

Customers only; administrators have no cart. Every request answers with the whole cart.

- **Stock is checked, not reserved.** Nobody can add more than there is, but a product in a cart can still sell out. It then stays in the cart with a notice and is left out of the total.
- **Reminder:** if the cart sits unchanged for 30 minutes, the site tells the customer they still have products in it, either on the open page or the next time they visit. Browsers do not allow a custom message while a page is closing. Placing the order empties the cart and so ends the reminder.
- **Prices are today's prices** until the order is placed.
- **Two computers at once are safe.** Each change checks the stock and saves in a single statement, and an open page refreshes when the customer returns to it.

---

## Checkout & Orders

"Buy" on the cart page asks for pickup or delivery, then places the order. Online payment is planned; until it is added, customers pay when they receive or collect the order.

| Endpoint | Purpose |
|----------|---------|
| `POST /api/orders` | Buy everything in the cart |
| `GET /api/orders` | The customer's own orders, newest first (up to 100) |
| `GET /api/orders/:id` | One order with its products and status |
| `POST /api/orders/:id/cancel` | Cancel an order |
| `POST /api/orders/:id/reorder` | Put a past order's products back in the cart |

- **All or nothing.** Placing an order records it, takes the products out of stock and empties the cart in one transaction. If anything fails, nothing changes.
- **Customers buy exactly what they saw.** If a product, quantity, price or the stock changed since the cart was shown, the order is refused and the cart shows what is different.
- **No double orders.** Each purchase carries a key, so repeating a request after a lost connection returns the first order.
- **Prices are fixed** in the order. Later price changes do not affect it.
- **Stock drops when the order is placed**, not when it is confirmed, so two customers can never buy the same units.
- **Cancelling:** customers can cancel until packing starts (Pending Confirmation or Forthcoming). The products go back in stock in the same step, once. A cancelled order is final; it is marked by `cancelled_at` and keeps the status it had.
- **Delivery address:** it starts from the one in the account and is copied into the order. If the account has none, the first one used is saved.
- **Phone number:** optional in the account, required to buy. It works like the delivery address: copied into the order, where administrators see it, and saved if the account has none. Customers change both under their name in the header (`/account`).
- **Order again** fills the cart from any past order, at today's prices and as far as the stock allows, and says what is missing. It never places an order. A product already in the cart keeps the larger quantity, so pressing it twice does not double anything.

### Managing orders

Administrators work from **Customer orders** (`/admin/orders`). It lists open orders, longest waiting first, with a filter and a count for every state, and looks for new orders every minute. An order's page shows the customer, their phone number, the address and the products, and moves the order along.

| Endpoint | Purpose |
|----------|---------|
| `GET /api/admin/orders?show=&page=` | Orders, 50 per page. `show` is `open` (default), a state such as `ready`, or `cancelled` |
| `GET /api/admin/orders/:id` | One order with its customer and products |
| `POST /api/admin/orders/:id/status` | Move it, with `{"from": "ready", "to": "pending_payment"}` |
| `POST /api/admin/orders/:id/cancel` | Cancel it and return the stock |

- **One step at a time**, forward, or back to undo a mistake. The request names the state the administrator saw, so two administrators pressing the same button move the order only once.
- **Administrators can cancel** until the products leave (up to Ready). After that the products are no longer on the shelf, so the stock must not go back up.

---

## Website & Photos

The frontend lives in `crates/web` and is served by the same Worker as the API.

- **Catalog** (`/`): search as you type, category filter and paging. All three are kept in the address, so a search can be shared or bookmarked.
- **Product page** (`/items/:id`): details, stock, price and a photo that enlarges on click.
- **Sign in** (`/sign-in`) and **create account** (`/sign-up`): return the visitor to the page they came from, with their own prices.

Photos come from the `distributor-images` R2 bucket at `/images/<key>`, where the key is the product's `image_key`. JPG, PNG, WebP, AVIF and GIF are supported. A product without a photo shows a placeholder. To add one locally:

```bash
npx wrangler r2 object put distributor-images/items/tl-ham-16.jpg --local --file photo.jpg
```

---

## Order Lifecycle

Once a purchase is submitted, the order moves through a defined set of states that both the customer and the administrator can track:

```mermaid
stateDiagram-v2
    direction LR
    [*] --> PendingConfirmation
    PendingConfirmation --> Forthcoming
    Forthcoming --> AlmostReady
    AlmostReady --> Ready
    Ready --> PendingPayment
    PendingPayment --> Paid
    Paid --> [*]
```

| State                    | Meaning |
|--------------------------|---------|
| **Pending Confirmation** | Order received, waiting for the distributor to confirm. |
| **Forthcoming**          | Confirmed and queued for preparation. |
| **Almost Ready**         | Being picked and packed. |
| **Ready**                | Ready for pickup or dispatch. |
| **Pending Payment**      | Delivered or collected, awaiting payment. |
| **Paid**                 | Payment received. Order closed. |

---

## Data Model

The schema lives in [`migrations/`](migrations) and is documented in [`db/README.md`](db/README.md).

```mermaid
erDiagram
    USERS ||--o{ ORDERS : places
    USERS ||--o{ CART_ITEMS : "has in cart"
    ORDERS ||--|{ ORDER_ITEMS : contains
    ITEMS ||--o{ CART_ITEMS : "added as"
    ITEMS ||--o{ ORDER_ITEMS : "ordered as"
    ITEMS ||--|{ ITEM_PRICES : "priced per tier"
    CATEGORIES ||--o{ ITEMS : groups
    SUPPLIERS ||--o{ ITEMS : supplies

    USERS {
        int id PK
        text username UK
        text password_hash
        text first_name
        text last_name
        text address
        text phone
        text birthday
        text role "retail | hardware_store | corporate | admin"
    }
    ITEMS {
        int id PK
        text sku UK "used by Excel bulk upload"
        text name "used by search"
        text description
        text image_key
        int stock
        int category_id FK
        int supplier_id FK
        int is_active "soft delete"
    }
    ITEM_PRICES {
        int item_id PK, FK
        text tier PK "retail | hardware_store | corporate"
        int price_cents
    }
    CART_ITEMS {
        int user_id PK, FK
        int item_id PK, FK
        int quantity
    }
    ORDERS {
        int id PK
        int user_id FK
        text status
        int total_cents
        text created_at
    }
    ORDER_ITEMS {
        int order_id PK, FK
        int item_id PK, FK
        int quantity
        int unit_price_cents "price snapshot"
    }
    CATEGORIES {
        int id PK
        text name UK
    }
    SUPPLIERS {
        int id PK
        text name UK
        text contact
    }
```

---

## Getting Started (Local)

Requirements: [Node.js](https://nodejs.org/) 18+ (for Wrangler) and [Rust](https://rustup.rs/).

```bash
git clone https://github.com/SergioHor/5Hs-distributor.git
cd 5Hs-distributor
npm install          # installs Wrangler, Cloudflare's CLI
npm run db:migrate   # create the local D1 database schema
npm run db:seed      # load sample data
npm run db:query -- "SELECT sku, name, stock FROM items"
cargo test                  # unit tests (roles, validation, password format, cookies)
npm run dev                 # build and run the site on http://localhost:8787
```

Building needs a few tools, installed once:

```bash
rustup target add wasm32-unknown-unknown
cargo install worker-build
cargo install dioxus-cli --version 0.7.10 --locked   # keep in step with `dioxus` in Cargo.lock
```

Seeded accounts (`admin`, `jretail`, `hstore`, `corp-buyer`) all use the password `dev-password-123`; this is for local development only.

No Cloudflare account is needed for local development. See [`db/README.md`](db/README.md) for details.

---

## Tech Stack

| Category        | Technology |
|-----------------|------------|
| Language        | [Rust](https://www.rust-lang.org/) |
| Frontend        | [Dioxus](https://dioxuslabs.com/) |
| Backend / API   | [Cloudflare Workers](https://workers.cloudflare.com/) |
| Database        | [Cloudflare D1](https://developers.cloudflare.com/d1/) (SQL) |
| Hosting         | Cloudflare |

---

## Roadmap

**Done**

- [x] Requirements gathering & role definitions
- [x] Architecture & database design
- [x] Database schema & migrations
- [x] Authentication & role-based access control
  - [x] Sign-in and sign-up pages, and sign-out
  - [x] Role permissions, and an admin API to manage users
  - [x] Phone number and address, which customers can change themselves
- [x] Product catalog & search
  - [x] Search, category filter and prices per role
  - [x] Catalog and product pages, with photos
- [x] Persistent shopping cart
  - [x] Saved in the account and shared between computers
  - [x] Change quantities, remove products, empty the cart
  - [x] Reminder about an unfinished purchase after 30 minutes
- [x] Checkout
  - [x] Buy button, which places the order and empties the cart
  - [x] Order list and order page with its progress
  - [x] Pickup or delivery
  - [x] Customers can cancel, which returns the stock
  - [x] Order again from a past order
- [x] Order lifecycle
  - [x] Admin screen with all customers' orders, filtered by state
  - [x] Confirm orders, move them forward or back, and cancel them

**To do**

- [ ] Import the real product list and photos
- [ ] Online payment
- [ ] Corporate features: Excel bulk upload, repeat last order
- [ ] Admin dashboard & low-stock alerts
- [ ] Password reset
- [ ] Deployment to Cloudflare

---

## About

This is a personal project, built to apply Rust to a real business need from my professional experience in distribution. It shows end-to-end ownership of a product: gathering requirements, designing the system and data model, and implementing a full-stack, serverless application.

Feedback and suggestions are welcome. Feel free to open an issue.
