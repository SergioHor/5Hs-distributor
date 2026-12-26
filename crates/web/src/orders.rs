//! The customer's orders: the list, and one order with its progress.

use dioxus::prelude::*;
use distributor_shared::order::{Fulfilment, OrderStatus, OrderView};
use distributor_shared::{format, Capability};

use crate::account::SignInLink;
use crate::api::{self, LoadError};
use crate::cart::use_cart;
use crate::session::{use_session, SessionState};
use crate::ui::LoadFailed;
use crate::Route;

/// A database time (UTC) in the visitor's own time zone and format.
fn local_time(utc: &str) -> String {
    let date = js_sys::Date::new(&format!("{}Z", utc.replacen(' ', "T", 1)).into());
    let options = js_sys::Object::new();
    for key in ["dateStyle", "timeStyle"] {
        let style = if key == "dateStyle" { "medium" } else { "short" };
        let _ = js_sys::Reflect::set(&options, &key.into(), &style.into());
    }
    date.to_locale_string("default", &options).into()
}

/// Shows its content to customers, and explains itself to everyone else.
#[component]
fn CustomersOnly(children: Element) -> Element {
    let session = use_session();
    match session.state() {
        SessionState::Unknown => rsx! {},
        SessionState::Guest => rsx! {
            p {
                SignInLink { "Sign in" }
                " to see your orders."
            }
        },
        SessionState::SignedIn(_) if !session.can(Capability::ViewOrderHistory) => rsx! {
            p { "Administrator accounts do not place orders." }
        },
        SessionState::SignedIn(_) => children,
    }
}

#[component]
pub fn OrdersPage() -> Element {
    rsx! {
        document::Title { "Your orders | 5H's Distributor" }
        div { class: "orders",
            h1 { "Your orders" }
            CustomersOnly { OrderList {} }
        }
    }
}

#[component]
fn OrderList() -> Element {
    let session = use_session();
    let mut orders = use_resource(move || {
        session.changes();
        api::orders()
    });
    let content = match &*orders.read() {
        None => rsx! { p { role: "status", "Loading your orders" } },
        Some(Err(_)) => rsx! { LoadFailed { what: "Your orders", onretry: move |_| orders.restart() } },
        Some(Ok(list)) if list.is_empty() => rsx! {
            p { "You have not ordered anything yet." }
            Link { to: Route::home(), "Browse the catalog" }
        },
        Some(Ok(list)) => rsx! {
            div { class: "table-scroll",
                table {
                    thead {
                        tr {
                            th { scope: "col", "Order" }
                            th { scope: "col", "Placed" }
                            th { scope: "col", "Status" }
                            th { scope: "col", class: "number", "Total" }
                        }
                    }
                    tbody {
                        for order in list.clone() {
                            tr { key: "{order.id}",
                                td { Link { to: Route::OrderPage { id: order.id }, "Order {order.id}" } }
                                td { {local_time(&order.created_at)} }
                                td { {order.label()} }
                                td { class: "number", {format::price(order.total_cents)} }
                            }
                        }
                    }
                }
            }
        },
    };
    content
}

#[component]
pub fn OrderPage(id: i64) -> Element {
    rsx! {
        document::Title { "Order {id} | 5H's Distributor" }
        div { class: "orders",
            Link { to: Route::OrdersPage {}, "All your orders" }
            CustomersOnly { OrderLoader { id } }
        }
    }
}

#[component]
fn OrderLoader(id: i64) -> Element {
    let session = use_session();
    let mut order = use_resource(use_reactive!(|id| {
        session.changes();
        api::order(id)
    }));
    let content = match &*order.read() {
        None => rsx! { p { role: "status", "Loading your order" } },
        Some(Err(LoadError::NotFound)) => rsx! {
            h1 { "Order not found" }
            p { "You have no order with this number." }
        },
        Some(Err(LoadError::Failed)) => rsx! {
            LoadFailed { what: "Your order", onretry: move |_| order.restart() }
        },
        Some(Ok(loaded)) => rsx! {
            OrderDetails { order: loaded.clone(), onchange: move |_| order.restart() }
        },
    };
    content
}

#[component]
fn OrderDetails(order: OrderView, onchange: EventHandler<()>) -> Element {
    let OrderView { summary, lines } = order;
    let just_placed = use_cart().just_placed() == Some(summary.id);
    rsx! {
        div { role: "status",
            if summary.cancelled_at.is_none() && just_placed {
                p { class: "placed", "Thank you. Your order is placed." }
            }
        }
        h1 { "Order {summary.id}" }
        p { class: "hint", "Placed {local_time(&summary.created_at)}" }
        if let Some(when) = &summary.cancelled_at {
            p { class: "cancelled", role: "status",
                "This order was cancelled on {local_time(when)}. There is nothing to pay."
            }
        } else {
            ol { class: "progress", aria_label: "Order progress",
                for step in OrderStatus::ALL {
                    li {
                        key: "{step.label()}",
                        class: if step < summary.status { "done" },
                        aria_current: if step == summary.status { "step" },
                        strong { {step.label()} }
                        if step < summary.status {
                            span { class: "visually-hidden", " (done)" }
                        }
                        if step == summary.status {
                            span { {step.meaning(summary.fulfilment)} }
                        }
                    }
                }
            }
        }
        if let Some(fulfilment) = summary.fulfilment {
            div { class: "fulfilment",
                h2 { if fulfilment == Fulfilment::Delivery { "Delivery" } else { "Pickup" } }
                if let Some(address) = &summary.delivery_address {
                    p { class: "address", "{address}" }
                } else {
                    p { "You will collect this order." }
                }
            }
        }
        div { class: "table-scroll",
            table {
                thead {
                    tr {
                        th { scope: "col", "Product" }
                        th { scope: "col", class: "number", "Price" }
                        th { scope: "col", class: "number", "Quantity" }
                        th { scope: "col", class: "number", "Total" }
                    }
                }
                tbody {
                    for line in lines {
                        tr { key: "{line.item_id}",
                            td {
                                "{line.name}"
                                span { class: "sku", "{line.sku}" }
                            }
                            td { class: "number", {format::price(line.unit_price_cents)} }
                            td { class: "number", "{line.quantity}" }
                            td { class: "number", {format::price(line.unit_price_cents * line.quantity)} }
                        }
                    }
                }
                tfoot {
                    tr {
                        th { scope: "row", colspan: 3, "Total" }
                        td { class: "number", strong { {format::price(summary.total_cents)} } }
                    }
                }
            }
        }
        if summary.cancelled_at.is_none() && summary.status < OrderStatus::Paid {
            p { class: "hint", "You pay when you receive or collect your order." }
        }
        if summary.can_cancel() {
            CancelOrder { id: summary.id, onchange }
        }
    }
}

#[component]
fn CancelOrder(id: i64, onchange: EventHandler<()>) -> Element {
    let session = use_session();
    let mut confirming = use_signal(|| false);
    let mut sending = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let cancel = move |_| async move {
        if sending() {
            return;
        }
        sending.set(true);
        let result = api::cancel_order(id).await;
        sending.set(false);
        confirming.set(false);
        match result {
            Ok(_) => onchange.call(()),
            Err(e) if e.signed_out() => session.signed_out(),
            Err(e) => error.set(Some(e.message)),
        }
    };

    rsx! {
        div { class: "cancel-order",
            if confirming() {
                span { "Cancel the whole order? This cannot be undone." }
                button { r#type: "button", class: "danger", aria_disabled: sending(), onclick: cancel, "Yes, cancel it" }
                button { r#type: "button", onclick: move |_| confirming.set(false), "Keep order" }
            } else {
                button {
                    r#type: "button",
                    onclick: move |_| {
                        error.set(None);
                        confirming.set(true);
                    },
                    "Cancel order"
                }
                span { class: "hint", "You can cancel until we start packing it." }
            }
            if let Some(message) = error() {
                p { role: "alert", class: "form-error", "{message}" }
            }
        }
    }
}
