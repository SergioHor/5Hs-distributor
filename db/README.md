# Database

The application uses **Cloudflare D1**, a serverless SQL database built on SQLite. The schema is versioned as SQL migrations in [`/migrations`](../migrations) and applied with Wrangler, Cloudflare's CLI.

## Local development

Local development runs against a SQLite file under `.wrangler/` and needs **no Cloudflare account**.

```bash
npm install          # installs Wrangler (project-local)
npm run db:migrate   # apply all pending migrations
npm run db:seed      # load sample data (local only)
npm run db:reset     # wipe the local database, then migrate and seed again
npm run db:query -- "SELECT sku, stock FROM items WHERE stock <= 5"
npm run db:migrations:list
```

## Schema

| Table          | Purpose |
|----------------|---------|
| `users`        | Accounts, PBKDF2 password hash (`pbkdf2-sha256$iterations$salt$key`), `is_active` flag, and `role` (`retail`, `hardware_store`, `corporate`, `admin`). The role decides permissions and price tier. |
| `categories`   | Product categories used for filtering and search. |
| `suppliers`    | Suppliers that items are sourced from. |
| `items`        | Catalog: SKU, name, description, image key, stock. Soft-hidden with `is_active = 0` so old orders stay valid. |
| `items_fts`    | Full-text search index (FTS5) over item name and SKU, kept current by triggers. |
| `item_prices`  | One price per item per tier. Guests have no tier and never receive prices. |
| `carts`        | When each customer's cart last changed, kept current by triggers. Used for the unfinished purchase reminder. |
| `cart_items`   | Server-side shopping cart: one per user, shared across devices. |
| `sessions`     | Server-side login sessions. Stores the SHA-256 hash of the cookie token, never the token. |
| `login_failures` | Recent failed sign-ins, used to lock a username for 15 minutes after 5 failures. |
| `orders`       | Orders and their lifecycle status. |
| `order_items`  | Order lines with a **price snapshot** taken at purchase time. |

### Design decisions

- **Money is stored as integer cents**, which avoids floating-point rounding errors.
- **Enumerations use `CHECK` constraints** for roles, tiers and order states, so invalid values are rejected by the database itself.
- **Prices are snapshotted on order lines.** Changing a price never rewrites order history.
- **Soft deletes for items** keep foreign keys from past orders intact.
- **Indexes match the main queries:** search by name, filter by category, low-stock view, and order history per user.
- **`updated_at` is kept current by triggers** on `users`, `items` and `orders`.

## Adding a migration

Never edit a migration that has already been applied. Create a new one instead:

```bash
npx wrangler d1 migrations create distributor-db describe_the_change
# edit migrations/000N_describe_the_change.sql
npm run db:migrate
```

## Creating the remote database (when ready to deploy)

```bash
npx wrangler login
npx wrangler d1 create distributor-db              # prints a database_id
# paste the database_id into wrangler.toml
npx wrangler r2 bucket create distributor-images   # product photos
npx wrangler d1 migrations apply distributor-db --remote
```

Do **not** run `db/seed.sql` against the remote database. It contains placeholder accounts.

## Free-tier budget

The project is designed to run on Cloudflare's free plan:

| Resource             | Free allowance (approx.)       |
|----------------------|--------------------------------|
| D1 storage           | 500 MB per database, 5 GB total |
| D1 rows read         | 5 million / day                |
| D1 rows written      | 100,000 / day                  |
| Workers requests     | 100,000 / day                  |

Indexed lookups keep rows read per request low. Limits change over time, so check Cloudflare's pricing page before relying on these numbers.
