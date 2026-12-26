//! Pieces used by both the catalog and the product page.

use dioxus::prelude::*;
use distributor_shared::catalog::CatalogItem;
use distributor_shared::format;

use crate::api::image_url;

/// A product photo, or a neutral placeholder when there is none or it fails
/// to load. `onmissing` fires in the second case.
#[component]
pub fn ProductImage(image_key: Option<String>, alt: String, #[props(default)] onmissing: EventHandler<()>) -> Element {
    let mut failed = use_signal(|| false);
    match image_key.filter(|_| !failed()) {
        Some(key) => rsx! {
            img {
                src: image_url(&key),
                alt,
                loading: "lazy",
                onerror: move |_| {
                    failed.set(true);
                    onmissing.call(());
                },
            }
        },
        None => rsx! {
            span { class: "no-photo", "No photo yet" }
        },
    }
}

#[component]
pub fn Stock(count: i64) -> Element {
    if count > 0 {
        rsx! { span { class: "stock", "{count} in stock" } }
    } else {
        rsx! { span { class: "stock stock-out", "Out of stock" } }
    }
}

/// Whatever price the server chose to send: the customer's own, every tier for
/// administrators, or nothing for guests.
#[component]
pub fn Price(item: CatalogItem) -> Element {
    if let Some(cents) = item.price_cents {
        return rsx! { span { class: "price", {format::price(cents)} } };
    }
    let Some(tiers) = item.tier_prices else { return rsx! {} };
    let rows = [("Retail", tiers.retail), ("Trade", tiers.hardware_store), ("Contract", tiers.corporate)];
    rsx! {
        dl { class: "tier-prices",
            for (label , cents) in rows {
                div { key: "{label}",
                    dt { "{label}" }
                    dd { {cents.map_or_else(|| "Not set".to_owned(), format::price)} }
                }
            }
        }
    }
}

pub fn has_price(item: &CatalogItem) -> bool {
    item.price_cents.is_some() || item.tier_prices.is_some()
}

#[component]
pub fn LoadFailed(what: String, onretry: EventHandler<()>) -> Element {
    rsx! {
        div { class: "message", role: "alert",
            p { "{what} could not be loaded. Check your connection and try again." }
            button { r#type: "button", onclick: move |_| onretry.call(()), "Try again" }
        }
    }
}
