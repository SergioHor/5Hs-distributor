# Distributor Catalog & Ordering Platform

> A full-stack web application for a wholesale distributor, letting customers browse the product catalog, check real-time stock, and place orders with role-based pricing. Built with **Rust**, **Dioxus**, and **Cloudflare's** serverless platform.

![Status](https://img.shields.io/badge/status-in%20design-yellow)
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

**Role descriptions**

- **Guest:** unauthenticated visitor. Can explore the catalog and stock levels but cannot see prices or place orders.
- **Retail:** registered individual customer, sees standard retail prices.
- **Hardware Store:** registered reseller (the distributor's core B2B customer), sees trade prices.
- **Corporate:** business account with negotiated contract prices and bulk-ordering tools.
- **Administrator:** internal staff who manage the catalog, users, and pricing tiers.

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

```mermaid
erDiagram
    USER ||--o{ ORDER : places
    USER ||--o| CART : owns
    CART ||--o{ CART_ITEM : contains
    ORDER ||--o{ ORDER_ITEM : contains
    ITEM ||--o{ CART_ITEM : "added as"
    ITEM ||--o{ ORDER_ITEM : "ordered as"

    USER {
        int id PK
        string username
        string password_hash
        string first_name
        string last_name
        string address
        date birthday
        string role "admin-only visibility"
    }
    ITEM {
        int id PK
        string name "used by search"
        string description
        string image_url
        decimal price
        int stock
        string tag "category"
        int distributor_id
    }
    ORDER {
        int id PK
        int user_id FK
        string status
        datetime created_at
    }
```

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

- [x] Requirements gathering & role definitions
- [x] Architecture & database design
- [ ] Database schema & migrations
- [ ] Authentication & role-based access control
- [ ] Product catalog & search
- [ ] Persistent shopping cart
- [ ] Checkout & order lifecycle tracking
- [ ] Order history & reorder
- [ ] Corporate features: Excel bulk upload, repeat last order
- [ ] Admin dashboard & low-stock alerts
- [ ] Deployment to Cloudflare

---

## About

This is a personal project, built to apply Rust to a real business need from my professional experience in distribution. It shows end-to-end ownership of a product: gathering requirements, designing the system and data model, and implementing a full-stack, serverless application.

Feedback and suggestions are welcome. Feel free to open an issue.
