//! Browser frontend. Served by the Worker as static files, so API calls are
//! same-origin and carry the session cookie automatically.

mod api;
mod catalog;
mod item;
mod query;
mod ui;

use dioxus::prelude::*;

use catalog::Catalog;
use item::ItemDetails;
use query::ListQuery;

#[derive(Clone, PartialEq, Routable)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
    #[route("/?:..query")]
    Catalog { query: ListQuery },
    #[route("/items/:id")]
    ItemDetails { id: i64 },
    #[route("/:..path")]
    NotFound { path: Vec<String> },
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: asset!("/assets/main.css") }
        Router::<Route> {}
    }
}

#[component]
fn Shell() -> Element {
    rsx! {
        header { class: "site-header",
            Link { to: Route::Catalog { query: ListQuery::default() }, class: "brand", "5H's Distributor" }
        }
        main { Outlet::<Route> {} }
    }
}

#[component]
fn NotFound(path: Vec<String>) -> Element {
    rsx! {
        document::Title { "Page not found | 5H's Distributor" }
        div { class: "message",
            h1 { "Page not found" }
            p { "There is nothing at /{path.join(\"/\")}." }
            Link { to: Route::Catalog { query: ListQuery::default() }, "Go to the catalog" }
        }
    }
}
