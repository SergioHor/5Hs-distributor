//! Catalog page: search, category filter and the product grid.

use dioxus::prelude::*;
use distributor_shared::catalog::{CatalogItem, ItemPage, MAX_QUERY_CHARS};
use gloo_timers::future::TimeoutFuture;

use crate::cart::AddToCart;
use crate::query::ListQuery;
use crate::session::use_session;
use crate::ui::{GuestNote, LoadFailed, Price, ProductImage, Stock};
use crate::{api, Route};

/// Pause in typing before a search is sent.
const SEARCH_DELAY_MS: u32 = 250;

#[component]
pub fn Catalog(query: ListQuery) -> Element {
    let session = use_session();
    let mut page = use_resource(use_reactive!(|query| {
        session.changes(); // reload prices after signing in or out
        async move { api::items(&query).await }
    }));
    let loading = page.state().cloned() == UseResourceState::Pending;

    rsx! {
        document::Title { "Catalog | 5H's Distributor" }
        h1 { class: "visually-hidden", "Product catalog" }
        div { class: "catalog",
            div { class: "filters",
                SearchBox { query: query.clone() }
                Categories { query: query.clone() }
            }
            section { "aria-label": "Products", "aria-busy": loading,
                match &*page.read() {
                    None => rsx! { p { class: "summary", role: "status", "Loading products" } },
                    Some(Err(_)) => rsx! { LoadFailed { what: "The catalog", onretry: move |_| page.restart() } },
                    Some(Ok(result)) => rsx! { Results { query, result: result.clone() } },
                }
            }
        }
    }
}

#[component]
fn SearchBox(query: ListQuery) -> Element {
    let mut text = use_signal(|| query.q.clone());
    // The last search this box put in the URL. A different one means the URL
    // changed elsewhere (back button, header link) and the box must follow.
    let mut sent = use_signal(|| query.q.clone());
    let mut keystroke = use_signal(|| 0u32);

    let current = query.q.clone();
    use_effect(use_reactive!(|current| {
        if *sent.peek() != current {
            sent.set(current.clone());
            text.set(current);
        }
    }));

    let category = query.category;
    let mut search = move || {
        let q = text.peek().trim().to_owned();
        if *sent.peek() != q {
            sent.set(q.clone());
            navigator().replace(Route::Catalog { query: ListQuery { q, category, page: 1 } });
        }
    };

    rsx! {
        form {
            role: "search",
            onsubmit: move |event| {
                event.prevent_default();
                search();
            },
            label { r#for: "search", "Search products" }
            input {
                id: "search",
                r#type: "search",
                placeholder: "Name or product code",
                autocomplete: "off",
                maxlength: MAX_QUERY_CHARS as i64,
                value: text,
                oninput: move |event| {
                    text.set(event.value());
                    keystroke += 1;
                    let this = *keystroke.peek();
                    spawn(async move {
                        TimeoutFuture::new(SEARCH_DELAY_MS).await;
                        if *keystroke.peek() == this {
                            search();
                        }
                    });
                },
            }
        }
    }
}

#[component]
fn Categories(query: ListQuery) -> Element {
    let categories = use_resource(api::categories);
    // Without categories the catalog still works, so a failure is not shown.
    let list = match &*categories.read() {
        Some(Ok(list)) => list.clone(),
        _ => return rsx! {},
    };
    let choices = std::iter::once((None, "All products".to_owned()))
        .chain(list.into_iter().map(|c| (Some(c.id), c.name)));

    rsx! {
        nav { "aria-label": "Categories", class: "categories",
            for (id , name) in choices {
                Link {
                    key: "{id:?}",
                    to: Route::Catalog { query: ListQuery { category: id, page: 1, q: query.q.clone() } },
                    aria_current: if id == query.category { "true" },
                    "{name}"
                }
            }
        }
    }
}

#[component]
fn Results(query: ListQuery, result: ItemPage) -> Element {
    let pages = result.total.unsigned_abs().div_ceil(u64::from(result.per_page.max(1))).max(1);
    let summary = match result.total {
        1 => "1 product".to_owned(),
        n => format!("{n} products"),
    };

    rsx! {
        p { class: "summary", role: "status",
            "{summary}"
            GuestNote {}
        }
        if result.items.is_empty() {
            div { class: "message",
                if result.total > 0 {
                    p { "This page is past the end of the list." }
                    Link { to: Route::Catalog { query: ListQuery { page: 1, ..query.clone() } }, "Go to the first page" }
                } else {
                    p { "No products match. Try a shorter word or another category." }
                    Link { to: Route::home(), "Show all products" }
                }
            }
        }
        ul { class: "grid",
            for item in result.items {
                li { key: "{item.id}", Card { item } }
            }
        }
        if pages > 1 && result.total > 0 {
            nav { class: "pager", "aria-label": "Pages",
                if query.page > 1 {
                    Link { to: Route::Catalog { query: ListQuery { page: query.page - 1, ..query.clone() } }, "Previous" }
                }
                span { "Page {query.page} of {pages}" }
                if u64::from(query.page) < pages {
                    Link { to: Route::Catalog { query: ListQuery { page: query.page + 1, ..query.clone() } }, "Next" }
                }
            }
        }
    }
}

#[component]
fn Card(item: CatalogItem) -> Element {
    rsx! {
        div { class: "card",
            Link { to: Route::ItemDetails { id: item.id }, class: "card-link",
                div { class: "photo", ProductImage { image_key: item.image_key.clone(), alt: "" } }
                div { class: "card-body",
                    h2 { "{item.name}" }
                    span { class: "sku", "{item.sku}" }
                    div { class: "card-foot",
                        Price { item: item.clone() }
                        Stock { count: item.stock }
                    }
                }
            }
            AddToCart { item }
        }
    }
}
