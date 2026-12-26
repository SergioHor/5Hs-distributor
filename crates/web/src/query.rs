//! The catalog's search, filter and page, kept in the URL so that links can
//! be shared and the browser's back button works.

use std::fmt;

use distributor_shared::catalog::ItemQuery;
use url::form_urlencoded;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListQuery {
    pub q: String,
    pub category: Option<i64>,
    pub page: u32,
}

impl Default for ListQuery {
    fn default() -> Self {
        Self { q: String::new(), category: None, page: 1 }
    }
}

/// Reads what `Display` wrote, after the router has percent-decoded it once.
///
/// Decoding happens before splitting, so a `&` in the search text looks like a
/// separator. That is why `q` always comes last and runs to the end. An invalid
/// query string falls back to the unfiltered catalog.
impl From<&str> for ListQuery {
    fn from(raw: &str) -> Self {
        let raw = raw.trim_start_matches('?');
        let (rest, q) = match raw.strip_prefix("q=") {
            Some(q) => ("", q),
            None => raw.split_once("&q=").unwrap_or((raw, "")),
        };
        let pairs = rest.split('&').filter_map(|pair| pair.split_once('='));
        ItemQuery::parse(pairs.chain([("q", q)]))
            .map(|p| Self { q: p.q.unwrap_or_default(), category: p.category_id, page: p.page })
            .unwrap_or_default()
    }
}

/// Writes only the parts that differ from the defaults. Also valid as the
/// query string of the API's item list.
impl fmt::Display for ListQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        if let Some(category) = self.category {
            parts.push(format!("category={category}"));
        }
        if self.page > 1 {
            parts.push(format!("page={}", self.page));
        }
        if !self.q.is_empty() {
            // `+` for a space would not be decoded by the router.
            let q: String = form_urlencoded::byte_serialize(self.q.as_bytes()).collect();
            parts.push(format!("q={}", q.replace('+', "%20")));
        }
        f.write_str(&parts.join("&"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Route;

    #[test]
    fn survives_the_router() {
        for (q, category, page) in [
            ("", None, 1),
            ("", Some(2), 4),
            ("cord dri", None, 1),
            ("nuts & bolts 50% ñ+ a=b &q=x #1?", Some(2), 3),
            ("100%25", None, 2),
        ] {
            let query = ListQuery { q: q.into(), category, page };
            let url = Route::Catalog { query: query.clone() }.to_string();
            match url.parse::<Route>() {
                Ok(Route::Catalog { query: parsed }) => assert_eq!(parsed, query, "{url}"),
                _ => panic!("{url} is not a catalog link"),
            }
        }
    }

    #[test]
    fn invalid_falls_back() {
        assert_eq!(ListQuery::from("?page=zero&q=x"), ListQuery::default());
    }
}
