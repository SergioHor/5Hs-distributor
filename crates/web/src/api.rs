//! Calls to the Worker API.

use distributor_shared::cart::{CartQuantity, CartView, Reordered};
use distributor_shared::catalog::{CatalogItem, Category, ItemPage};
use distributor_shared::dto::{ApiError, LoginRequest, RegisterRequest, SessionView, UpdateDetailsRequest};
use distributor_shared::order::{
    AdminOrderPage, AdminOrderView, ChangeStatus, OrderFilter, OrderSummary, OrderView, PlaceOrder,
};
use gloo_net::http::Request;

use crate::query::ListQuery;

#[derive(Debug, Clone, PartialEq)]
pub enum LoadError {
    NotFound,
    Failed,
}

async fn get<T: serde::de::DeserializeOwned>(url: &str) -> Result<T, LoadError> {
    let response = Request::get(url).send().await.map_err(|_| LoadError::Failed)?;
    match response.status() {
        200 => response.json().await.map_err(|_| LoadError::Failed),
        404 => Err(LoadError::NotFound),
        _ => Err(LoadError::Failed),
    }
}

pub async fn items(query: &ListQuery) -> Result<ItemPage, LoadError> {
    get(&format!("/api/catalog/items?{query}")).await
}

pub async fn item(id: i64) -> Result<CatalogItem, LoadError> {
    get(&format!("/api/catalog/items/{id}")).await
}

pub async fn categories() -> Result<Vec<Category>, LoadError> {
    get("/api/catalog/categories").await
}

pub async fn me() -> Result<SessionView, LoadError> {
    get("/api/auth/me").await
}

const OFFLINE: &str = "We could not reach the server. Check your connection and try again.";

/// A refused or failed change, with a message for the person who made it.
pub struct Failure {
    status: Option<u16>,
    pub message: String,
}

impl Failure {
    fn offline() -> Self {
        Self { status: None, message: OFFLINE.to_owned() }
    }

    /// The server answered and refused, so nothing was saved. Without an
    /// answer, or after a server error, it may or may not have been.
    pub fn refused(&self) -> bool {
        self.status.is_some_and(|s| s < 500)
    }

    /// The session has ended, for example after 7 days.
    pub fn signed_out(&self) -> bool {
        self.status == Some(401)
    }
}

async fn send<T: serde::de::DeserializeOwned>(request: Result<Request, gloo_net::Error>) -> Result<T, Failure> {
    let response = request
        .map_err(|_| Failure::offline())?
        .send()
        .await
        .map_err(|_| Failure::offline())?;
    if response.ok() {
        return response.json().await.map_err(|_| Failure::offline());
    }
    let status = response.status();
    let message = match response.json::<ApiError>().await {
        Ok(e) if status < 500 => e.error,
        _ => "Something went wrong on our side. Try again in a moment.".to_owned(),
    };
    Err(Failure { status: Some(status), message })
}

pub async fn sign_in(body: &LoginRequest) -> Result<SessionView, String> {
    send(Request::post("/api/auth/login").json(body)).await.map_err(|e| e.message)
}

pub async fn sign_up(body: &RegisterRequest) -> Result<SessionView, String> {
    send(Request::post("/api/auth/register").json(body)).await.map_err(|e| e.message)
}

pub async fn update_details(body: &UpdateDetailsRequest) -> Result<SessionView, Failure> {
    send(Request::put("/api/auth/me").json(body)).await
}

/// Item ids and quantities.
pub enum CartAction {
    Load,
    Add(i64, i64),
    Set(i64, i64),
    Remove(i64),
    Clear,
}

/// Every action answers with the cart as it is afterwards.
pub async fn cart(action: CartAction) -> Result<CartView, Failure> {
    let line = |id: i64| format!("/api/cart/items/{id}");
    let mut result = send(match action {
        CartAction::Load => Request::get("/api/cart").build(),
        CartAction::Add(id, quantity) => Request::post(&line(id)).json(&CartQuantity { quantity }),
        CartAction::Set(id, quantity) => Request::put(&line(id)).json(&CartQuantity { quantity }),
        CartAction::Remove(id) => Request::delete(&line(id)).build(),
        CartAction::Clear => Request::delete("/api/cart").build(),
    })
    .await;
    if let Err(e) = &mut result {
        match e.status {
            Some(401) => e.message = "Your session has ended. Sign in again to continue.".to_owned(),
            Some(404) => e.message = "This product is no longer sold.".to_owned(),
            _ => {}
        }
    }
    result
}

pub async fn place_order(body: &PlaceOrder) -> Result<OrderView, Failure> {
    send(Request::post("/api/orders").json(body)).await
}

pub async fn cancel_order(id: i64) -> Result<OrderView, Failure> {
    send(Request::post(&format!("/api/orders/{id}/cancel")).build()).await
}

pub async fn reorder(id: i64) -> Result<Reordered, Failure> {
    send(Request::post(&format!("/api/orders/{id}/reorder")).build()).await
}

pub async fn orders() -> Result<Vec<OrderSummary>, LoadError> {
    get("/api/orders").await
}

pub async fn order(id: i64) -> Result<OrderView, LoadError> {
    get(&format!("/api/orders/{id}")).await
}

pub async fn admin_orders(show: OrderFilter, page: u32) -> Result<AdminOrderPage, LoadError> {
    get(&format!("/api/admin/orders?show={show}&page={page}")).await
}

pub async fn admin_order(id: i64) -> Result<AdminOrderView, LoadError> {
    get(&format!("/api/admin/orders/{id}")).await
}

pub async fn change_status(id: i64, change: &ChangeStatus) -> Result<AdminOrderView, Failure> {
    send(Request::post(&format!("/api/admin/orders/{id}/status")).json(change)).await
}

pub async fn admin_cancel_order(id: i64) -> Result<AdminOrderView, Failure> {
    send(Request::post(&format!("/api/admin/orders/{id}/cancel")).build()).await
}

pub async fn sign_out() -> Result<(), LoadError> {
    match Request::post("/api/auth/logout").send().await {
        Ok(response) if response.ok() => Ok(()),
        _ => Err(LoadError::Failed),
    }
}

/// Address of a product photo from its storage key.
pub fn image_url(key: &str) -> String {
    let mut url = url::Url::parse("http://host/images").expect("static url");
    url.path_segments_mut().expect("http url").extend(key.split('/'));
    url.path().to_owned()
}

#[cfg(test)]
mod tests {
    use super::image_url;

    #[test]
    fn image_urls_are_escaped() {
        assert_eq!(image_url("items/a.jpg"), "/images/items/a.jpg");
        assert_eq!(image_url("items/50% off #1?.jpg"), "/images/items/50%25%20off%20%231%3F.jpg");
    }
}
