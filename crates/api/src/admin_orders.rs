//! Administrators: every customer's orders, and moving them along.

use distributor_shared::order::{
    AdminOrderPage, AdminOrderSummary, AdminOrderView, ChangeStatus, Customer, FilterCount, OrderFilter, OrderStatus,
    OrderSummary, ADMIN_PAGE_SIZE,
};
use distributor_shared::{Capability, Role};
use serde::Deserialize;
use wasm_bindgen::JsValue;
use worker::{D1Database, Request, Response, Url};

use crate::auth;
use crate::cart::num;
use crate::error::{ApiErr, ApiResult};
use crate::handlers::{json, parse_json};
use crate::orders::lines;

const SELECT: &str = "SELECT o.id, o.status, o.total_cents, o.created_at, o.fulfilment, o.delivery_address, o.contact_phone, \
     o.cancelled_at, u.id AS user_id, u.username, u.first_name, u.last_name, u.phone, u.role \
     FROM orders o JOIN users u ON u.id = o.user_id";

#[derive(Deserialize)]
struct Row {
    #[serde(flatten)]
    summary: OrderSummary,
    user_id: i64,
    username: String,
    first_name: String,
    last_name: String,
    phone: Option<String>,
    role: Role,
}

impl From<Row> for AdminOrderSummary {
    fn from(r: Row) -> Self {
        AdminOrderSummary {
            summary: r.summary,
            customer: Customer {
                id: r.user_id,
                username: r.username,
                first_name: r.first_name,
                last_name: r.last_name,
                phone: r.phone,
                role: r.role,
            },
        }
    }
}

#[derive(Deserialize)]
struct Group {
    status: OrderStatus,
    cancelled: i64,
    orders: i64,
}

/// Fixed SQL only: nothing here comes from the request as text.
fn condition(filter: OrderFilter) -> String {
    match filter {
        OrderFilter::Open => "o.cancelled_at IS NULL AND o.status <> 'paid'".into(),
        OrderFilter::Cancelled => "o.cancelled_at IS NOT NULL".into(),
        OrderFilter::Status(s) => format!("o.cancelled_at IS NULL AND o.status = '{}'", s.as_str()),
    }
}

/// `GET /api/admin/orders?show=<filter>&page=<n>`
pub async fn list(req: Request, db: &D1Database, url: &Url) -> ApiResult<Response> {
    auth::require(&req, db, Capability::ManageOrders).await?;
    let mut filter = OrderFilter::default();
    let mut page: u32 = 1;
    for (name, value) in url.query_pairs() {
        match &*name {
            "show" => filter = value.parse().map_err(|_| ApiErr::BadRequest("Unknown order filter".into()))?,
            "page" => {
                page = value
                    .parse()
                    .ok()
                    .filter(|n| (1..=10_000).contains(n))
                    .ok_or_else(|| ApiErr::BadRequest("Invalid page".into()))?;
            }
            _ => {}
        }
    }

    // Work still to do: who has waited longest comes first. Closed orders:
    // the latest first.
    let direction = if filter.is_closed() { "DESC" } else { "ASC" };
    let results = db
        .batch(vec![
            db.prepare(format!(
                "{SELECT} WHERE {} ORDER BY o.created_at {direction}, o.id {direction} LIMIT ?1 OFFSET ?2",
                condition(filter)
            ))
            .bind(&[num(ADMIN_PAGE_SIZE), num(i64::from(page - 1) * ADMIN_PAGE_SIZE)])?,
            db.prepare(
                "SELECT status, cancelled_at IS NOT NULL AS cancelled, COUNT(*) AS orders \
                 FROM orders GROUP BY status, cancelled_at IS NOT NULL",
            ),
        ])
        .await?;
    let orders = results[0].results::<Row>()?.into_iter().map(Into::into).collect();
    let groups = results[1].results::<Group>()?;
    let counts = OrderFilter::ALL
        .into_iter()
        .map(|show| FilterCount {
            show,
            orders: groups.iter().filter(|g| show.includes(g.status, g.cancelled != 0)).map(|g| g.orders).sum(),
        })
        .collect();
    json(&AdminOrderPage { orders, counts }, 200)
}

async fn find(db: &D1Database, id: i64) -> ApiResult<AdminOrderView> {
    let order: AdminOrderSummary = db
        .prepare(format!("{SELECT} WHERE o.id = ?1"))
        .bind(&[num(id)])?
        .first::<Row>(None)
        .await?
        .ok_or(ApiErr::NotFound)?
        .into();
    Ok(AdminOrderView { order, lines: lines(db, id).await? })
}

fn order_id(id: &str) -> ApiResult<i64> {
    id.parse().map_err(|_| ApiErr::NotFound)
}

pub async fn get(req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    auth::require(&req, db, Capability::ManageOrders).await?;
    json(&find(db, order_id(id)?).await?, 200)
}

/// Moves an order one step forward, or one step back to undo a mistake.
///
/// The request says which status the administrator was looking at, and the
/// update only happens if that is still true. So two administrators pressing
/// the same button move the order once, not twice.
pub async fn change_status(mut req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    auth::require(&req, db, Capability::ManageOrders).await?;
    let id = order_id(id)?;
    let change: ChangeStatus = parse_json(&mut req).await?;
    if !change.is_one_step() {
        return Err(ApiErr::BadRequest("An order moves one step at a time".into()));
    }
    db.prepare("UPDATE orders SET status = ?3 WHERE id = ?1 AND status = ?2 AND cancelled_at IS NULL")
        .bind(&[num(id), JsValue::from_str(change.from.as_str()), JsValue::from_str(change.to.as_str())])?
        .run()
        .await?;
    let view = find(db, id).await?;
    let now = &view.order.summary;
    if now.cancelled_at.is_some() {
        return Err(ApiErr::Conflict("This order was cancelled, so it can no longer change.".into()));
    }
    if now.status != change.to {
        return Err(ApiErr::Conflict(format!(
            "Someone else changed this order. It is now: {}.",
            now.status.label()
        )));
    }
    json(&view, 200)
}

/// Cancels any order whose products have not left yet. A database trigger
/// returns the stock in the same step.
pub async fn cancel(req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    auth::require(&req, db, Capability::ManageOrders).await?;
    let id = order_id(id)?;
    let allowed: Vec<String> = OrderStatus::ALL
        .into_iter()
        .filter(|s| s.admin_can_cancel())
        .map(|s| format!("'{}'", s.as_str()))
        .collect();
    db.prepare(format!(
        "UPDATE orders SET cancelled_at = datetime('now') \
         WHERE id = ?1 AND cancelled_at IS NULL AND status IN ({})",
        allowed.join(", ")
    ))
    .bind(&[num(id)])?
    .run()
    .await?;
    let view = find(db, id).await?;
    if view.order.summary.cancelled_at.is_none() {
        return Err(ApiErr::Conflict(
            "The products already left, so this order can no longer be cancelled.".into(),
        ));
    }
    json(&view, 200)
}
