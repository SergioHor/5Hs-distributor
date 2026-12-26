//! Calls to the Worker API.

use distributor_shared::catalog::{CatalogItem, Category, ItemPage};
use distributor_shared::dto::{ApiError, LoginRequest, RegisterRequest, SessionView};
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

/// Sends a form. The error is a message for the person who filled it in.
async fn submit<B: serde::Serialize>(url: &str, body: &B) -> Result<SessionView, String> {
    let request = Request::post(url).json(body).map_err(|_| OFFLINE.to_owned())?;
    let response = request.send().await.map_err(|_| OFFLINE.to_owned())?;
    if response.ok() {
        return response.json().await.map_err(|_| OFFLINE.to_owned());
    }
    Err(match response.json::<ApiError>().await {
        Ok(e) if response.status() < 500 => e.error,
        _ => "Something went wrong on our side. Try again in a moment.".to_owned(),
    })
}

pub async fn sign_in(body: &LoginRequest) -> Result<SessionView, String> {
    submit("/api/auth/login", body).await
}

pub async fn sign_up(body: &RegisterRequest) -> Result<SessionView, String> {
    submit("/api/auth/register", body).await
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
