//! Placing orders and reading one's own.

use distributor_shared::order::{checkout_key, OrderLine, OrderSummary, OrderView, PlaceOrder};
use distributor_shared::Capability;
use wasm_bindgen::JsValue;
use worker::{D1Database, Request, Response};

use crate::auth;
use crate::cart::{load, num, shopper};
use crate::error::{ApiErr, ApiResult};
use crate::handlers::{json, parse_json};

const LIST_LIMIT: i64 = 100;
const ORDER_COLUMNS: &str =
    "id, status, total_cents, created_at, fulfilment, delivery_address, contact_phone, cancelled_at";

/// Turns the whole cart into an order.
///
/// The statements run as one transaction. The first compares the cart, its
/// prices and the stock with what the customer agreed to; on any difference it
/// writes a total of -1, which the table's check constraint rejects, and
/// everything is undone. So the later statements only ever run for the order
/// that this request created.
pub async fn place(mut req: Request, db: &D1Database) -> ApiResult<Response> {
    let shopper = shopper(&req, db).await?;
    let body: PlaceOrder = parse_json(&mut req).await?;
    checkout_key(&body.checkout_key).map_err(|m| ApiErr::BadRequest(m.into()))?;

    let address = body.address().map_err(|m| ApiErr::BadRequest(m.into()))?.map_or(JsValue::NULL, JsValue::from_str);
    let phone = JsValue::from_str(body.phone().map_err(|m| ApiErr::BadRequest(m.into()))?);

    let user = num(shopper.id);
    let key = JsValue::from_str(&body.checkout_key);
    let tier = JsValue::from_str(shopper.tier.as_str());
    const THIS_ORDER: &str = "(SELECT id FROM orders WHERE user_id = ?1 AND checkout_key = ?2)";

    let result = db
        .batch(vec![
            // The text built here must equal `CartView::fingerprint`.
            db.prepare(
                "INSERT INTO orders (user_id, checkout_key, fulfilment, delivery_address, contact_phone, total_cents) \
                 SELECT ?1, ?2, ?5, ?6, ?7, CASE WHEN group_concat(line, ',') = ?4 THEN SUM(cents) ELSE -1 END \
                 FROM (SELECT c.item_id || ':' || c.quantity || ':' || p.price_cents AS line, \
                              c.quantity * p.price_cents AS cents \
                       FROM cart_items c \
                       JOIN items i ON i.id = c.item_id AND i.is_active = 1 AND i.stock >= c.quantity \
                       JOIN item_prices p ON p.item_id = i.id AND p.tier = ?3 \
                       WHERE c.user_id = ?1 ORDER BY c.item_id)",
            )
            .bind(&[user.clone(), key.clone(), tier.clone(), JsValue::from_str(&body.cart), JsValue::from_str(body.fulfilment.as_str()), address.clone(), phone.clone()])?,
            db.prepare(format!(
                "INSERT INTO order_items (order_id, item_id, quantity, unit_price_cents) \
                 SELECT {THIS_ORDER}, c.item_id, c.quantity, p.price_cents \
                 FROM cart_items c JOIN item_prices p ON p.item_id = c.item_id AND p.tier = ?3 \
                 WHERE c.user_id = ?1"
            ))
            .bind(&[user.clone(), key.clone(), tier])?,
            db.prepare(format!(
                "UPDATE items SET stock = stock - \
                 (SELECT quantity FROM order_items WHERE order_id = {THIS_ORDER} AND item_id = items.id) \
                 WHERE id IN (SELECT item_id FROM order_items WHERE order_id = {THIS_ORDER})"
            ))
            .bind(&[user.clone(), key.clone()])?,
            db.prepare("DELETE FROM cart_items WHERE user_id = ?1").bind(&[user.clone()])?,
            // Remember the first delivery address and phone for next time.
            db.prepare(
                "UPDATE users SET address = ?2 \
                 WHERE id = ?1 AND ?2 IS NOT NULL AND TRIM(COALESCE(address, '')) = ''",
            )
            .bind(&[user.clone(), address])?,
            db.prepare("UPDATE users SET phone = ?2 WHERE id = ?1 AND TRIM(COALESCE(phone, '')) = ''")
                .bind(&[user, phone])?,
        ])
        .await;

    // Either placed just now, or by an earlier try with the same key.
    if let Some(order) = find(db, shopper.id, "checkout_key", key).await? {
        return json(&order, if result.is_ok() { 201 } else { 200 });
    }
    let Err(error) = result else {
        return Err(ApiErr::Internal("order was placed but not found".into()));
    };
    if !error.to_string().contains("CHECK constraint failed") {
        return Err(error.into());
    }
    let cart = load(db, &shopper).await?;
    Err(ApiErr::Conflict(
        if cart.lines.is_empty() {
            "Your cart is empty. Check your orders: it may have been bought on another computer."
        } else if cart.lines.iter().any(|l| l.problem.is_some()) {
            "Some products can no longer be bought as they are. Nothing was ordered. Check the notices in your cart."
        } else {
            "Your cart or its prices changed. Nothing was ordered. Check the new total and buy again."
        }
        .into(),
    ))
}

/// One of this user's orders. `column` is a trusted name, never user input.
async fn find(db: &D1Database, user_id: i64, column: &str, value: JsValue) -> ApiResult<Option<OrderView>> {
    let summary = db
        .prepare(format!(
            "SELECT {ORDER_COLUMNS} FROM orders WHERE user_id = ?1 AND {column} = ?2"
        ))
        .bind(&[num(user_id), value])?
        .first::<OrderSummary>(None)
        .await?;
    let Some(summary) = summary else { return Ok(None) };
    let lines = lines(db, summary.id).await?;
    Ok(Some(OrderView { summary, lines }))
}

pub(crate) async fn lines(db: &D1Database, order_id: i64) -> ApiResult<Vec<OrderLine>> {
    Ok(db
        .prepare(
            "SELECT o.item_id, i.sku, i.name, o.quantity, o.unit_price_cents \
             FROM order_items o JOIN items i ON i.id = o.item_id WHERE o.order_id = ?1 ORDER BY i.name",
        )
        .bind(&[num(order_id)])?
        .all()
        .await?
        .results::<OrderLine>()?)
}

pub async fn get(req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    let user = auth::require(&req, db, Capability::ViewOrderHistory).await?;
    let id: i64 = id.parse().map_err(|_| ApiErr::NotFound)?;
    // Someone else's order answers the same as one that does not exist.
    json(&find(db, user.id, "id", num(id)).await?.ok_or(ApiErr::NotFound)?, 200)
}

/// Cancels the customer's own order. A database trigger returns the stock in
/// the same step. Cancelling twice is fine and changes nothing.
pub async fn cancel(req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    let user = auth::require(&req, db, Capability::ViewOrderHistory).await?;
    let id: i64 = id.parse().map_err(|_| ApiErr::NotFound)?;
    // The condition is part of the update, so an order cannot start being
    // packed between a check and the cancellation. Keep in step with
    // `OrderStatus::can_cancel`.
    db.prepare(
        "UPDATE orders SET cancelled_at = datetime('now') \
         WHERE id = ?1 AND user_id = ?2 AND cancelled_at IS NULL \
         AND status IN ('pending_confirmation', 'forthcoming')",
    )
    .bind(&[num(id), num(user.id)])?
    .run()
    .await?;
    let order = find(db, user.id, "id", num(id)).await?.ok_or(ApiErr::NotFound)?;
    if order.summary.cancelled_at.is_none() {
        return Err(ApiErr::Conflict(
            "We are already preparing this order, so it can no longer be cancelled here. Please contact us.".into(),
        ));
    }
    json(&order, 200)
}

pub async fn list(req: Request, db: &D1Database) -> ApiResult<Response> {
    let user = auth::require(&req, db, Capability::ViewOrderHistory).await?;
    let orders = db
        .prepare(format!(
            "SELECT {ORDER_COLUMNS} FROM orders WHERE user_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2"
        ))
        .bind(&[num(user.id), num(LIST_LIMIT)])?
        .all()
        .await?
        .results::<OrderSummary>()?;
    json(&orders, 200)
}
