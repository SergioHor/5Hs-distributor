//! Product page, with a photo that enlarges on click.

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use distributor_shared::catalog::CatalogItem;
use wasm_bindgen::JsCast;
use web_sys::HtmlDialogElement;

use crate::cart::AddToCart;
use crate::api::{self, image_url, LoadError};
use crate::query::ListQuery;
use crate::session::use_session;
use crate::ui::{GuestNote, LoadFailed, Price, ProductImage, Stock};
use crate::Route;

#[component]
pub fn ItemDetails(id: i64) -> Element {
    let session = use_session();
    let mut item = use_resource(use_reactive!(|id| {
        session.changes(); // reload the price after signing in or out
        async move { api::item(id).await }
    }));
    let content = match &*item.read() {
        None => rsx! { p { role: "status", "Loading product" } },
        Some(Err(LoadError::NotFound)) => rsx! {
            document::Title { "Product not found | 5H's Distributor" }
            div { class: "message",
                h1 { "Product not found" }
                p { "It may no longer be sold." }
            }
        },
        Some(Err(LoadError::Failed)) => rsx! {
            LoadFailed { what: "This product", onretry: move |_| item.restart() }
        },
        Some(Ok(item)) => rsx! { Details { key: "{item.id}", item: item.clone() } },
    };
    rsx! {
        BackToCatalog {}
        {content}
    }
}

/// Returns to the search the visitor came from when there is one.
#[component]
fn BackToCatalog() -> Element {
    let nav = navigator();
    rsx! {
        if nav.can_go_back() {
            button { r#type: "button", class: "back", onclick: move |_| nav.go_back(), "Back to results" }
        } else {
            Link { class: "back", to: Route::home(), "All products" }
        }
    }
}

#[component]
fn Details(item: CatalogItem) -> Element {
    // The native dialog gives us Escape, focus trapping and focus return.
    let mut dialog = use_signal(|| None::<HtmlDialogElement>);
    let mut missing = use_signal(|| false);
    let photo = item.image_key.clone().filter(|_| !missing());

    rsx! {
        document::Title { "{item.name} | 5H's Distributor" }
        article { class: "product",
            if let Some(key) = photo {
                button {
                    r#type: "button",
                    class: "photo photo-large",
                    aria_label: "Enlarge photo of {item.name}",
                    onclick: move |_| {
                        if let Some(d) = dialog() {
                            let _ = d.show_modal();
                        }
                    },
                    ProductImage { image_key: key.clone(), alt: "{item.name}", onmissing: move |_| missing.set(true) }
                }
                dialog {
                    class: "lightbox",
                    aria_label: "{item.name}",
                    onmounted: move |event| dialog.set(event.as_web_event().dyn_into().ok()),
                    // A click anywhere closes it, the photo and backdrop included.
                    onclick: move |_| {
                        if let Some(d) = dialog() {
                            d.close();
                        }
                    },
                    button { r#type: "button", "Close" }
                    img { src: image_url(&key), alt: "{item.name}", loading: "lazy" }
                }
            } else {
                div { class: "photo photo-large", span { class: "no-photo", "No photo yet" } }
            }
            div { class: "product-info",
                if let Some(category) = &item.category {
                    Link {
                        class: "crumb",
                        to: Route::Catalog { query: ListQuery { category: Some(category.id), ..Default::default() } },
                        "{category.name}"
                    }
                }
                h1 { "{item.name}" }
                p { class: "sku", "Product code {item.sku}" }
                Price { item: item.clone() }
                GuestNote {}
                Stock { count: item.stock }
                AddToCart { item: item.clone(), choose_quantity: true }
                if let Some(description) = &item.description {
                    p { class: "description", "{description}" }
                }
            }
        }
    }
}
