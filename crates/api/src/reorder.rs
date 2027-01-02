//! "Order again": puts a past order's products back in the cart.

use distributor_shared::cart::{shortages, Reordered, MAX_QUANTITY};
use serde::Deserialize;
use wasm_bindgen::JsValue;
use worker::{D1Database, Request, Response};

use crate::cart::{load, num, shopper};
use crate::error::{ApiErr, ApiResult};
use crate::handlers::json;
use crate::orders::lines;

#[derive(Deserialize)]
struct Found {
    #[allow(dead_code)]
    id: i64,
}

/// Fills the cart up to the ordered quantities, as far as the stock allows.
///
/// It fills up rather than adds: a product already in the cart keeps the
/// larger of the two quantities. So pressing the button twice, or repeating a
/// request after a lost answer, never doubles the order.
pub async fn reorder(req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    let shopper = shopper(&req, db).await?;
    let id: i64 = id.parse().map_err(|_| ApiErr::NotFound)?;
    db.prepare("SELECT id FROM orders WHERE id = ?1 AND user_id = ?2")
        .bind(&[num(id), num(shopper.id)])?
        .first::<Found>(None)
        .await?
        .ok_or(ApiErr::NotFound)?;
    db.prepare(
        "INSERT INTO cart_items (user_id, item_id, quantity) \
         SELECT ?1, i.id, MIN(o.quantity, i.stock, ?4) FROM order_items o \
         JOIN items i ON i.id = o.item_id AND i.is_active = 1 AND i.stock > 0 \
         JOIN item_prices p ON p.item_id = i.id AND p.tier = ?3 \
         WHERE o.order_id = ?2 \
         ON CONFLICT (user_id, item_id) DO UPDATE SET quantity = excluded.quantity \
         WHERE excluded.quantity > cart_items.quantity",
    )
    .bind(&[num(shopper.id), num(id), JsValue::from_str(shopper.tier.as_str()), num(MAX_QUANTITY)])?
    .run()
    .await?;

    let ordered = lines(db, id).await?;
    let cart = load(db, &shopper).await?;
    let shortages = shortages(&ordered, &cart);
    if shortages.len() == ordered.len() && shortages.iter().all(|s| s.available == 0) {
        return Err(ApiErr::Conflict("None of these products can be bought right now.".into()));
    }
    json(&Reordered { order_id: id, cart, shortages }, 200)
}
