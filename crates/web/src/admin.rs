//! Administrators' screens: the order queue and one order.

use dioxus::prelude::*;
use distributor_shared::order::{
    AdminOrderPage, AdminOrderView, ChangeStatus, Fulfilment, OrderFilter, OrderStatus, ADMIN_PAGE_SIZE,
};
use distributor_shared::{format, Capability};
use gloo_timers::future::TimeoutFuture;

use crate::account::SignInLink;
use crate::api::{self, Failure, LoadError};
use crate::orders::{local_time, OrderLines, OrderProgress};
use crate::session::{use_session, SessionState};
use crate::ui::LoadFailed;
use crate::Route;

/// How often an open list looks for new orders.
const REFRESH_MS: u32 = 60_000;
const DOUBLE_CLICK_MS: u32 = 600;

/// The server checks every request too; this only explains the page.
#[component]
fn AdminsOnly(children: Element) -> Element {
    let session = use_session();
    match session.state() {
        SessionState::Unknown => rsx! {},
        SessionState::Guest => rsx! {
            p {
                SignInLink { "Sign in" }
                " to see this page."
            }
        },
        SessionState::SignedIn(_) if !session.can(Capability::ManageOrders) => rsx! {
            p { "This page is not available for your account." }
            Link { to: Route::home(), "Go to the catalog" }
        },
        SessionState::SignedIn(_) => children,
    }
}

#[component]
pub fn AdminOrders(show: OrderFilter, page: u32) -> Element {
    rsx! {
        document::Title { "Customer orders | 5H's Distributor" }
        div { class: "orders",
            h1 { "Customer orders" }
            AdminsOnly { Queue { show, page: page.max(1) } }
        }
    }
}

#[component]
fn Queue(show: OrderFilter, page: u32) -> Element {
    let mut orders = use_resource(use_reactive!(|(show, page)| async move {
        // Kept with the answer, so that a list never appears under another
        // filter's name while the next one loads.
        (show, page, api::admin_orders(show, page).await)
    }));
    use_future(move || async move {
        loop {
            TimeoutFuture::new(REFRESH_MS).await;
            orders.restart();
        }
    });
    let content = match &*orders.read() {
        None => rsx! { p { role: "status", "Loading orders" } },
        Some((_, _, Err(_))) => rsx! { LoadFailed { what: "The orders", onretry: move |_| orders.restart() } },
        Some((show, page, Ok(result))) => rsx! { QueueTable { show: *show, page: *page, result: result.clone() } },
    };
    content
}

#[component]
fn QueueTable(show: OrderFilter, page: u32, result: AdminOrderPage) -> Element {
    let total = result.count(show);
    let pages = total.unsigned_abs().div_ceil(ADMIN_PAGE_SIZE.unsigned_abs()).max(1);
    rsx! {
        nav { class: "order-filters", aria_label: "Show orders",
            for count in result.counts.clone() {
                Link {
                    key: "{count.show}",
                    to: Route::AdminOrders { show: count.show, page: 1 },
                    aria_current: if count.show == show { "true" },
                    {count.show.label()}
                    span { class: "count", " {count.orders}" }
                }
            }
        }
        if result.orders.is_empty() {
            if total > 0 {
                p { "This page is past the end of the list." }
                Link { to: Route::AdminOrders { show, page: 1 }, "Go to the first page" }
            } else {
                p { "There are no orders here." }
            }
        } else {
            p { class: "hint",
                if show.is_closed() { "Newest first." } else { "Oldest first." }
            }
            div { class: "table-scroll",
                table {
                    thead {
                        tr {
                            th { scope: "col", "Order" }
                            th { scope: "col", "Status" }
                            th { scope: "col", "Customer" }
                            th { scope: "col", "Placed" }
                            th { scope: "col", "Pickup or delivery" }
                            th { scope: "col", class: "number", "Total" }
                        }
                    }
                    tbody {
                        for order in result.orders {
                            tr { key: "{order.summary.id}",
                                td { class: "nowrap",
                                    Link { to: Route::AdminOrder { id: order.summary.id }, "Order {order.summary.id}" }
                                }
                                td { {order.summary.label()} }
                                td { "{order.customer.first_name} {order.customer.last_name}" }
                                td { {local_time(&order.summary.created_at)} }
                                td { {fulfilment_label(order.summary.fulfilment)} }
                                td { class: "number", {format::price(order.summary.total_cents)} }
                            }
                        }
                    }
                }
            }
        }
        if pages > 1 && total > 0 {
            nav { class: "pager", aria_label: "Pages",
                if page > 1 {
                    Link { to: Route::AdminOrders { show, page: page - 1 }, "Previous" }
                }
                span { "Page {page} of {pages}" }
                if u64::from(page) < pages {
                    Link { to: Route::AdminOrders { show, page: page + 1 }, "Next" }
                }
            }
        }
    }
}

fn fulfilment_label(fulfilment: Option<Fulfilment>) -> &'static str {
    match fulfilment {
        Some(Fulfilment::Pickup) => "Pickup",
        Some(Fulfilment::Delivery) => "Delivery",
        None => "Not recorded",
    }
}

#[component]
pub fn AdminOrder(id: i64) -> Element {
    rsx! {
        document::Title { "Order {id} | 5H's Distributor" }
        div { class: "orders",
            Link { to: Route::AdminOrders { show: OrderFilter::Open, page: 1 }, "Customer orders" }
            AdminsOnly { Loader { key: "{id}", id } }
        }
    }
}

#[component]
fn Loader(id: i64) -> Element {
    let mut order = use_resource(move || api::admin_order(id));
    let content = match &*order.read() {
        None => rsx! { p { role: "status", "Loading the order" } },
        Some(Err(LoadError::NotFound)) => rsx! {
            h1 { "Order not found" }
            p { "There is no order with this number." }
        },
        Some(Err(LoadError::Failed)) => rsx! {
            LoadFailed { what: "The order", onretry: move |_| order.restart() }
        },
        Some(Ok(loaded)) => rsx! { Details { view: loaded.clone(), onchange: move |_| order.restart() } },
    };
    content
}

#[component]
fn Details(view: AdminOrderView, onchange: EventHandler<()>) -> Element {
    let AdminOrderView { order, lines } = view;
    let (summary, customer) = (order.summary, order.customer);
    rsx! {
        h1 { "Order {summary.id}" }
        p { class: "hint", "Placed {local_time(&summary.created_at)}" }
        if let Some(when) = &summary.cancelled_at {
            p { class: "cancelled", role: "status",
                "Cancelled on {local_time(when)}. The products are back in stock."
            }
        } else {
            OrderProgress { status: summary.status }
            Actions { id: summary.id, status: summary.status, fulfilment: summary.fulfilment, onchange }
        }
        div { class: "order-facts",
            div {
                h2 { "Customer" }
                p { "{customer.first_name} {customer.last_name}" }
                p { class: "hint", "{customer.username}, {customer.role.label()}" }
                if let Some(phone) = summary.contact_phone.as_ref().or(customer.phone.as_ref()) {
                    p { a { href: "tel:{dialable(phone)}", "{phone}" } }
                } else {
                    p { "No phone number" }
                }
            }
            div {
                h2 { {fulfilment_label(summary.fulfilment)} }
                match (summary.fulfilment, &summary.delivery_address) {
                    (_, Some(address)) => rsx! { p { class: "address", "{address}" } },
                    (Some(_), None) => rsx! { p { "The customer collects this order." } },
                    (None, None) => rsx! { p { "Placed before customers could choose pickup or delivery." } },
                }
            }
        }
        OrderLines { lines, total_cents: summary.total_cents }
    }
}

/// Only what a phone can dial: `+54 (11) 1234` becomes `+54111234`.
fn dialable(phone: &str) -> String {
    phone.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect()
}

/// What the button that leaves this status says.
fn next_action(status: OrderStatus, fulfilment: Option<Fulfilment>) -> &'static str {
    match (status, fulfilment) {
        (OrderStatus::PendingConfirmation, _) => "Confirm order",
        (OrderStatus::Forthcoming, _) => "Start packing",
        (OrderStatus::AlmostReady, _) => "Mark as ready",
        (OrderStatus::Ready, Some(Fulfilment::Pickup)) => "Mark as collected",
        (OrderStatus::Ready, Some(Fulfilment::Delivery)) => "Mark as delivered",
        (OrderStatus::Ready, None) => "Mark as delivered or collected",
        (OrderStatus::PendingPayment, _) => "Mark as paid",
        (OrderStatus::Paid, _) => "",
    }
}

#[component]
fn Actions(id: i64, status: OrderStatus, fulfilment: Option<Fulfilment>, onchange: EventHandler<()>) -> Element {
    let session = use_session();
    let mut sending = use_signal(|| false);
    let mut confirming = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let mut finish = move |result: Result<AdminOrderView, Failure>| {
        // The button for the next step appears in the same place. Without a
        // pause, a double click would move the order two steps.
        spawn(async move {
            TimeoutFuture::new(DOUBLE_CLICK_MS).await;
            sending.set(false);
        });
        confirming.set(false);
        match result {
            Err(e) if e.signed_out() => return session.signed_out(),
            Err(e) => error.set(Some(e.message)),
            Ok(_) => {}
        }
        // After a refusal too: the order is not what this page shows.
        onchange.call(());
    };
    let move_to = use_callback(move |to: OrderStatus| {
        if sending() {
            return;
        }
        sending.set(true);
        error.set(None);
        spawn(async move {
            finish(api::change_status(id, &ChangeStatus { from: status, to }).await);
        });
    });
    let cancel = move |_| {
        if sending() {
            return;
        }
        sending.set(true);
        spawn(async move {
            finish(api::admin_cancel_order(id).await);
        });
    };

    rsx! {
        div { class: "order-actions",
            if confirming() {
                span { "Cancel the whole order? The products go back in stock. This cannot be undone." }
                button { r#type: "button", class: "danger", aria_disabled: sending(), onclick: cancel, "Yes, cancel it" }
                button { r#type: "button", onclick: move |_| confirming.set(false), "Keep order" }
            } else {
                if let Some(next) = status.next() {
                    button {
                        r#type: "button",
                        class: "primary",
                        aria_disabled: sending(),
                        onclick: move |_| move_to(next),
                        {next_action(status, fulfilment)}
                    }
                }
                if let Some(previous) = status.previous() {
                    button {
                        r#type: "button",
                        aria_disabled: sending(),
                        onclick: move |_| move_to(previous),
                        "Back to {previous.label().to_lowercase()}"
                    }
                }
                if status.admin_can_cancel() {
                    button {
                        r#type: "button",
                        onclick: move |_| {
                            error.set(None);
                            confirming.set(true);
                        },
                        "Cancel order"
                    }
                }
            }
        }
        if let Some(message) = error() {
            p { role: "alert", class: "form-error", "{message}" }
        }
    }
}
