//! Calls to the Worker API.

use distributor_shared::catalog::{CatalogItem, Category, ItemPage};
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
