//! Public catalog: browsing, search and product details.
//!
//! Prices are resolved here, on the server: guests get none, customers get
//! only their own, administrators get every tier.

use distributor_shared::catalog::{
    fts_expression, CatalogItem, Category, ItemPage, ItemQuery, TierPrices,
};
use distributor_shared::{Role, Tier};
use serde::Deserialize;
use wasm_bindgen::JsValue;
use worker::{D1Database, Request, Response, Url};

use crate::auth;
use crate::error::{ApiErr, ApiResult};
use crate::handlers::json;

/// Which prices the caller may see.
#[derive(Clone, Copy)]
enum Prices {
    Hidden,
    Own(Tier),
    All,
}

impl Prices {
    async fn for_caller(req: &Request, db: &D1Database) -> ApiResult<Self> {
        let role = auth::current_user(req, db).await?.map(|u| u.role);
        Ok(match role {
            None => Prices::Hidden,
            Some(Role::Admin) => Prices::All,
            Some(role) => role.price_tier().map_or(Prices::Hidden, Prices::Own),
        })
    }

    /// SQL columns to select. Prices the caller may not see are never read.
    fn columns(self) -> String {
        let price = |tier: Tier, name: &str| {
            format!(
                ", (SELECT price_cents FROM item_prices WHERE item_id = i.id AND tier = '{}') AS {name}",
                tier.as_str()
            )
        };
        match self {
            Prices::Hidden => String::new(),
            Prices::Own(tier) => price(tier, "price_cents"),
            Prices::All => [
                price(Tier::Retail, "retail"),
                price(Tier::HardwareStore, "hardware_store"),
                price(Tier::Corporate, "corporate"),
            ]
            .concat(),
        }
    }
}

#[derive(Deserialize)]
struct ItemRow {
    id: i64,
    sku: String,
    name: String,
    description: Option<String>,
    image_key: Option<String>,
    stock: i64,
    category_id: Option<i64>,
    category_name: Option<String>,
    #[serde(default)]
    price_cents: Option<i64>,
    #[serde(default)]
    retail: Option<i64>,
    #[serde(default)]
    hardware_store: Option<i64>,
    #[serde(default)]
    corporate: Option<i64>,
}

impl ItemRow {
    fn into_item(self, prices: Prices) -> CatalogItem {
        CatalogItem {
            id: self.id,
            sku: self.sku,
            name: self.name,
            description: self.description,
            image_key: self.image_key,
            stock: self.stock,
            category: self
                .category_id
                .zip(self.category_name)
                .map(|(id, name)| Category { id, name }),
            price_cents: self.price_cents,
            tier_prices: matches!(prices, Prices::All).then_some(TierPrices {
                retail: self.retail,
                hardware_store: self.hardware_store,
                corporate: self.corporate,
            }),
        }
    }
}

#[derive(Deserialize)]
struct Total {
    n: i64,
}

const ITEM_COLUMNS: &str = "i.id, i.sku, i.name, i.description, i.image_key, i.stock, \
                            i.category_id, c.name AS category_name";

pub async fn list_items(req: Request, db: &D1Database, url: &Url) -> ApiResult<Response> {
    let query = ItemQuery::parse(url.query_pairs()).map_err(|m| ApiErr::BadRequest(m.into()))?;
    let prices = Prices::for_caller(&req, db).await?;

    let mut from = String::from("FROM items i LEFT JOIN categories c ON c.id = i.category_id");
    let mut filter = String::from(" WHERE i.is_active = 1");
    let mut order = " ORDER BY i.name COLLATE NOCASE, i.id";
    let mut args: Vec<JsValue> = Vec::new();

    if let Some(q) = &query.q {
        let Some(expr) = fts_expression(q) else {
            // Only punctuation was typed: nothing can match.
            return json(&ItemPage { items: vec![], page: query.page, per_page: query.per_page, total: 0 }, 200);
        };
        args.push(JsValue::from_str(&expr));
        from.push_str(" JOIN items_fts ON items_fts.rowid = i.id");
        filter.push_str(" AND items_fts MATCH ?1");
        order = " ORDER BY items_fts.rank, i.name COLLATE NOCASE, i.id";
    }
    if let Some(category) = query.category_id {
        args.push(JsValue::from_f64(category as f64));
        filter.push_str(&format!(" AND i.category_id = ?{}", args.len()));
    }

    let count = db.prepare(format!("SELECT COUNT(*) AS n {from}{filter}")).bind(&args)?;
    let limit = args.len() + 1;
    args.push(JsValue::from_f64(f64::from(query.per_page)));
    args.push(JsValue::from_f64(query.offset() as f64));
    let select = db
        .prepare(format!(
            "SELECT {ITEM_COLUMNS}{} {from}{filter}{order} LIMIT ?{limit} OFFSET ?{}",
            prices.columns(),
            limit + 1
        ))
        .bind(&args)?;

    let results = db.batch(vec![count, select]).await?;
    let [count, rows] = results.as_slice() else {
        return Err(ApiErr::Internal("unexpected batch result".into()));
    };
    let total = count.results::<Total>()?.first().map_or(0, |t| t.n);
    let items = rows
        .results::<ItemRow>()?
        .into_iter()
        .map(|r| r.into_item(prices))
        .collect();
    json(&ItemPage { items, page: query.page, per_page: query.per_page, total }, 200)
}

pub async fn get_item(req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    let id: i64 = id.parse().map_err(|_| ApiErr::NotFound)?;
    let prices = Prices::for_caller(&req, db).await?;
    let row = db
        .prepare(format!(
            "SELECT {ITEM_COLUMNS}{} FROM items i LEFT JOIN categories c ON c.id = i.category_id \
             WHERE i.id = ?1 AND i.is_active = 1",
            prices.columns()
        ))
        .bind(&[JsValue::from_f64(id as f64)])?
        .first::<ItemRow>(None)
        .await?
        .ok_or(ApiErr::NotFound)?;
    json(&row.into_item(prices), 200)
}

pub async fn list_categories(db: &D1Database) -> ApiResult<Response> {
    let categories = db
        .prepare("SELECT id, name FROM categories ORDER BY name")
        .all()
        .await?
        .results::<Category>()?;
    json(&categories, 200)
}
