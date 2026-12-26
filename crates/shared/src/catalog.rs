//! Catalog responses and search parameters.

use serde::{Deserialize, Serialize};

pub const DEFAULT_PER_PAGE: u32 = 24;
pub const MAX_PER_PAGE: u32 = 100;
pub const MAX_PAGE: u32 = 10_000;
pub const MAX_QUERY_CHARS: usize = 100;
const MAX_TERMS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
}

/// Every tier's price. Only administrators receive this.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct TierPrices {
    pub retail: Option<i64>,
    pub hardware_store: Option<i64>,
    pub corporate: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct CatalogItem {
    pub id: i64,
    pub sku: String,
    pub name: String,
    pub description: Option<String>,
    pub image_key: Option<String>,
    pub stock: i64,
    pub category: Option<Category>,
    /// The caller's own price. Absent for guests and administrators.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_cents: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier_prices: Option<TierPrices>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ItemPage {
    pub items: Vec<CatalogItem>,
    pub page: u32,
    pub per_page: u32,
    pub total: i64,
}

/// Parsed query string of `GET /api/catalog/items`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemQuery {
    /// Search text; `None` when absent or blank.
    pub q: Option<String>,
    pub category_id: Option<i64>,
    pub page: u32,
    pub per_page: u32,
}

impl ItemQuery {
    /// Unknown parameters are ignored; invalid values are an error. A blank
    /// value counts as absent, which is what an empty form field sends.
    pub fn parse<K: AsRef<str>, V: AsRef<str>>(
        pairs: impl IntoIterator<Item = (K, V)>,
    ) -> Result<Self, &'static str> {
        let mut out = Self { q: None, category_id: None, page: 1, per_page: DEFAULT_PER_PAGE };
        for (key, value) in pairs {
            let value = value.as_ref().trim();
            if value.is_empty() {
                continue;
            }
            match key.as_ref() {
                "q" => {
                    if value.chars().count() > MAX_QUERY_CHARS {
                        return Err("q must be at most 100 characters");
                    }
                    out.q = Some(value.to_owned());
                }
                "category" => {
                    out.category_id = Some(value.parse().map_err(|_| "category must be a category id")?);
                }
                "page" => {
                    out.page = value
                        .parse()
                        .ok()
                        .filter(|n| (1..=MAX_PAGE).contains(n))
                        .ok_or("page must be between 1 and 10000")?;
                }
                "per_page" => {
                    out.per_page = value
                        .parse()
                        .ok()
                        .filter(|n| (1..=MAX_PER_PAGE).contains(n))
                        .ok_or("per_page must be between 1 and 100")?;
                }
                _ => {}
            }
        }
        Ok(out)
    }

    pub fn offset(&self) -> i64 {
        i64::from(self.page - 1) * i64::from(self.per_page)
    }
}

/// Turns user text into a safe FTS5 expression: every word must match, each as
/// a prefix (`cord dri` finds "Cordless Drill"). Words are quoted, so FTS5
/// operators typed by a user are plain text. `None` if there is no word at all.
pub fn fts_expression(q: &str) -> Option<String> {
    let terms: Vec<String> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .take(MAX_TERMS)
        .map(|t| format!("\"{t}\"*"))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(pairs: &[(&str, &str)]) -> Result<ItemQuery, &'static str> {
        ItemQuery::parse(pairs.iter().copied())
    }

    #[test]
    fn defaults_and_blanks() {
        let q = parse(&[("q", "  "), ("category", ""), ("utm", "x")]).unwrap();
        assert_eq!(q, ItemQuery { q: None, category_id: None, page: 1, per_page: DEFAULT_PER_PAGE });
        assert_eq!(q.offset(), 0);
    }

    #[test]
    fn values_and_offset() {
        let q = parse(&[("q", " drill "), ("category", "3"), ("page", "3"), ("per_page", "10")]).unwrap();
        assert_eq!((q.q.as_deref(), q.category_id, q.offset()), (Some("drill"), Some(3), 20));
    }

    #[test]
    fn rejects_bad_values() {
        for bad in [("page", "0"), ("page", "10001"), ("page", "-1"), ("per_page", "101"), ("per_page", "x"), ("category", "Tools")] {
            assert!(parse(&[bad]).is_err(), "{bad:?}");
        }
        assert!(parse(&[("q", &"a".repeat(101))]).is_err());
    }

    #[test]
    fn fts_terms_are_quoted_prefixes() {
        assert_eq!(fts_expression("cord dri").as_deref(), Some("\"cord\"* \"dri\"*"));
        assert_eq!(fts_expression("2.5mm").as_deref(), Some("\"2\"* \"5mm\"*"));
        assert_eq!(fts_expression("a\" OR name:*").as_deref(), Some("\"a\"* \"OR\"* \"name\"*"));
        assert_eq!(fts_expression("\"*()"), None);
    }

    #[test]
    fn absent_prices_are_not_serialized() {
        let item = CatalogItem {
            id: 1, sku: "S".into(), name: "N".into(), description: None, image_key: None,
            stock: 0, category: None, price_cents: None, tier_prices: None,
        };
        assert!(!serde_json::to_string(&item).unwrap().contains("price"));
    }
}
