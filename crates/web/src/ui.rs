//! Pieces used by both the catalog and the product page.

use dioxus::prelude::*;
use distributor_shared::catalog::CatalogItem;
use distributor_shared::format;

use crate::account::SignInLink;
use crate::api::image_url;
use crate::session::{use_session, SessionState};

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
    let session = use_session();
    if let Some(cents) = item.price_cents {
        return rsx! { span { class: "price", {format::price(cents)} } };
    }
    let Some(tiers) = item.tier_prices else {
        // A signed-in customer without a price: none has been set for them.
        return match session.state() {
            SessionState::SignedIn(_) => rsx! { span { class: "guest-note", "Ask us for a price" } },
            _ => rsx! {},
        };
    };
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

/// Tells guests how to see prices. Empty for everyone else.
#[component]
pub fn GuestNote() -> Element {
    if !use_session().is_guest() {
        return rsx! {};
    }
    rsx! {
        span { class: "guest-note",
            SignInLink { "Sign in" }
            " to see your prices and order."
        }
    }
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
