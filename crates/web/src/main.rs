//! Browser frontend. Served by the Worker as static files, so API calls are
//! same-origin and carry the session cookie automatically.

mod account;
mod admin;
mod api;
mod cart;
mod catalog;
mod item;
mod orders;
mod query;
mod session;
mod ui;

use dioxus::prelude::*;
use distributor_shared::order::OrderFilter;

use account::{AccountMenu, AccountPage, SignIn, SignUp};
use admin::{AdminOrder, AdminOrders};
use cart::{CartPage, CartReminder};
use catalog::Catalog;
use item::ItemDetails;
use orders::{OrderPage, OrdersPage};
use query::ListQuery;

#[derive(Clone, PartialEq, Routable)]
#[rustfmt::skip]
pub enum Route {
    #[layout(Shell)]
    #[route("/?:..query")]
    Catalog { query: ListQuery },
    #[route("/items/:id")]
    ItemDetails { id: i64 },
    #[route("/cart")]
    CartPage {},
    #[route("/orders")]
    OrdersPage {},
    #[route("/orders/:id")]
    OrderPage { id: i64 },
    #[route("/admin/orders?:show&:page")]
    AdminOrders { show: OrderFilter, page: u32 },
    #[route("/admin/orders/:id")]
    AdminOrder { id: i64 },
    #[route("/account")]
    AccountPage {},
    #[route("/sign-in")]
    SignIn {},
    #[route("/sign-up")]
    SignUp {},
    #[route("/:..path")]
    NotFound { path: Vec<String> },
}

impl Route {
    /// The catalog without any search or filter.
    pub fn home() -> Self {
        Route::Catalog { query: ListQuery::default() }
    }
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    session::use_session_provider();
    cart::use_cart_provider();
    rsx! {
        document::Stylesheet { href: asset!("/assets/main.css") }
        Router::<Route> {}
    }
}

#[component]
fn Shell() -> Element {
    rsx! {
        header { class: "site-header",
            div { class: "site-header-inner",
                Link { to: Route::home(), class: "brand", "5H's Distributor" }
                AccountMenu {}
            }
        }
        CartReminder {}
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
            Link { to: Route::home(), "Go to the catalog" }
        }
    }
}
