//! Shopping cart endpoints. Every change answers with the whole cart, so the
//! browser never has to guess its state.

use distributor_shared::cart::{self, CartLine, CartQuantity, CartView};
use distributor_shared::dto::UserView;
use distributor_shared::{Capability, Tier};
use serde::Deserialize;
use wasm_bindgen::JsValue;
use worker::{D1Database, Request, Response};

use crate::auth;
use crate::error::{ApiErr, ApiResult};
use crate::handlers::{json, parse_json};

#[derive(Clone, Copy)]
pub enum Change {
    /// Put this many more in the cart.
    Add,
    /// Make it exactly this many.
    Set,
}

pub(crate) struct Shopper {
    pub id: i64,
    pub tier: Tier,
}

pub(crate) async fn shopper(req: &Request, db: &D1Database) -> ApiResult<Shopper> {
    let user: UserView = auth::require(req, db, Capability::UseCart).await?;
    let tier = user.role.price_tier().ok_or(ApiErr::Forbidden)?;
    Ok(Shopper { id: user.id, tier })
}

pub(crate) fn num(n: i64) -> JsValue {
    JsValue::from_f64(n as f64)
}

#[derive(Deserialize)]
struct LineRow {
    item_id: i64,
    sku: String,
    name: String,
    image_key: Option<String>,
    stock: i64,
    is_active: i64,
    quantity: i64,
    price_cents: Option<i64>,
}

#[derive(Deserialize)]
struct Idle {
    secs: i64,
}

pub(crate) async fn load(db: &D1Database, shopper: &Shopper) -> ApiResult<CartView> {
    let lines = db
        .prepare(
            "SELECT i.id AS item_id, i.sku, i.name, i.image_key, i.stock, i.is_active, c.quantity, p.price_cents \
             FROM cart_items c JOIN items i ON i.id = c.item_id \
             LEFT JOIN item_prices p ON p.item_id = i.id AND p.tier = ?2 \
             WHERE c.user_id = ?1 ORDER BY c.added_at, i.id",
        )
        .bind(&[num(shopper.id), JsValue::from_str(shopper.tier.as_str())])?;
    // Measured by the database, so a wrong clock on the computer has no effect.
    let idle = db
        .prepare("SELECT unixepoch('now') - unixepoch(changed_at) AS secs FROM carts WHERE user_id = ?1")
        .bind(&[num(shopper.id)])?;
    let results = db.batch(vec![lines, idle]).await?;
    let [lines, idle] = results.as_slice() else {
        return Err(ApiErr::Internal("unexpected batch result".into()));
    };
    let idle_secs = idle.results::<Idle>()?.first().map_or(0, |i| i.secs);
    let lines = lines
        .results::<LineRow>()?
        .into_iter()
        .map(|r| CartLine {
            problem: CartLine::find_problem(r.is_active != 0, r.stock, r.quantity, r.price_cents),
            item_id: r.item_id,
            sku: r.sku,
            name: r.name,
            image_key: r.image_key,
            stock: r.stock,
            quantity: r.quantity,
            price_cents: r.price_cents,
        })
        .collect();
    Ok(CartView::new(lines, idle_secs))
}

pub async fn get(req: Request, db: &D1Database) -> ApiResult<Response> {
    let shopper = shopper(&req, db).await?;
    json(&load(db, &shopper).await?, 200)
}

#[derive(Deserialize)]
struct Saved {
    #[allow(dead_code)]
    quantity: i64,
}

pub async fn change(mut req: Request, db: &D1Database, id: &str, change: Change) -> ApiResult<Response> {
    let shopper = shopper(&req, db).await?;
    let item_id: i64 = id.parse().map_err(|_| ApiErr::NotFound)?;
    let CartQuantity { quantity } = parse_json(&mut req).await?;
    cart::quantity(quantity).map_err(|m| ApiErr::BadRequest(m.into()))?;

    // One statement checks the stock and saves, so two computers adding at the
    // same moment cannot lose an update or pass the limit together.
    let new_quantity = match change {
        Change::Add => {
            "?3 + COALESCE((SELECT quantity FROM cart_items WHERE user_id = ?1 AND item_id = ?2), 0)"
        }
        Change::Set => "?3",
    };
    let saved = db
        .prepare(format!(
            "INSERT INTO cart_items (user_id, item_id, quantity) \
             SELECT ?1, i.id, {new_quantity} FROM items i \
             JOIN item_prices p ON p.item_id = i.id AND p.tier = ?4 \
             WHERE i.id = ?2 AND i.is_active = 1 AND {new_quantity} <= MIN(i.stock, ?5) \
             ON CONFLICT (user_id, item_id) DO UPDATE SET quantity = excluded.quantity \
             RETURNING quantity"
        ))
        .bind(&[
            num(shopper.id),
            num(item_id),
            num(quantity),
            JsValue::from_str(shopper.tier.as_str()),
            num(cart::MAX_QUANTITY),
        ])?
        .first::<Saved>(None)
        .await?;
    if saved.is_none() {
        return Err(refusal(db, &shopper, item_id).await?);
    }
    json(&load(db, &shopper).await?, 200)
}

#[derive(Deserialize)]
struct Availability {
    stock: i64,
    price_cents: Option<i64>,
    in_cart: i64,
}

/// Explains why a change was not saved.
async fn refusal(db: &D1Database, shopper: &Shopper, item_id: i64) -> ApiResult<ApiErr> {
    let found = db
        .prepare(
            "SELECT i.stock, p.price_cents, \
             COALESCE((SELECT quantity FROM cart_items WHERE user_id = ?1 AND item_id = i.id), 0) AS in_cart \
             FROM items i LEFT JOIN item_prices p ON p.item_id = i.id AND p.tier = ?3 \
             WHERE i.id = ?2 AND i.is_active = 1",
        )
        .bind(&[num(shopper.id), num(item_id), JsValue::from_str(shopper.tier.as_str())])?
        .first::<Availability>(None)
        .await?;
    Ok(match found {
        None => ApiErr::NotFound,
        Some(a) if a.stock <= 0 => ApiErr::Conflict("This product is out of stock".into()),
        Some(a) if a.price_cents.is_none() => {
            ApiErr::Conflict("This product has no price yet. Ask us for one.".into())
        }
        Some(a) => {
            let limit = a.stock.min(cart::MAX_QUANTITY);
            let have = match a.in_cart {
                0 => String::new(),
                n => format!(" You have {n} in your cart."),
            };
            ApiErr::Conflict(format!("You can order up to {limit} of this product.{have}"))
        }
    })
}

/// Removing something that is already gone is fine: another computer may have
/// done it first.
pub async fn remove(req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    let shopper = shopper(&req, db).await?;
    let item_id: i64 = id.parse().map_err(|_| ApiErr::NotFound)?;
    db.prepare("DELETE FROM cart_items WHERE user_id = ?1 AND item_id = ?2")
        .bind(&[num(shopper.id), num(item_id)])?
        .run()
        .await?;
    json(&load(db, &shopper).await?, 200)
}

pub async fn clear(req: Request, db: &D1Database) -> ApiResult<Response> {
    let shopper = shopper(&req, db).await?;
    db.prepare("DELETE FROM cart_items WHERE user_id = ?1")
        .bind(&[num(shopper.id)])?
        .run()
        .await?;
    json(&CartView::default(), 200)
}
