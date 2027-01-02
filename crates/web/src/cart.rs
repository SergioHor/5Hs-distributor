//! The cart page, the "Add to cart" control and the cart kept in context.

use dioxus::prelude::*;
use distributor_shared::cart::{CartLine, CartProblem, CartView, Reordered, Shortage, MAX_QUANTITY};
use distributor_shared::catalog::CatalogItem;
use distributor_shared::order::{Fulfilment, PlaceOrder};
use distributor_shared::validation::{ADDRESS_MAX, PHONE_HELP, PHONE_MAX, PHONE_PATTERN};
use distributor_shared::{format, Capability};
use futures_channel::mpsc::unbounded;
use futures_util::StreamExt;
use gloo_events::EventListener;
use dioxus::web::WebEventExt;
use gloo_timers::future::sleep;
use std::time::Duration;

use wasm_bindgen::JsCast;
use web_sys::HtmlDialogElement;

use crate::account::SignInLink;
use crate::api::{self, CartAction, Failure};
use crate::session::{use_session, Session, SessionState};
use crate::ui::{LoadFailed, ProductImage};
use crate::Route;

#[derive(Clone, Copy, PartialEq)]
pub struct Cart {
    session: Session,
    /// `None` until loaded, and for anyone who cannot have a cart.
    view: Signal<Option<CartView>>,
    load_failed: Signal<bool>,
    /// A change is being saved. Changes run one at a time.
    busy: Signal<bool>,
    /// Goes up when a change starts or the user changes, so that a slower
    /// refresh from before then is thrown away.
    version: Signal<u32>,
    /// The cart has been unchanged for `REMIND_AFTER_SECS`.
    idle: Signal<bool>,
    /// The customer closed the reminder. Lasts until the cart changes or the
    /// site is opened again.
    dismissed: Signal<bool>,
    /// The order placed last, to thank the customer on its page.
    just_placed: Signal<Option<i64>>,
    /// A past order was just put in the cart: its number and what is missing.
    reordered: Signal<Option<(i64, Vec<Shortage>)>>,
}

impl Cart {
    pub fn view(&self) -> Option<CartView> {
        self.view.read().clone()
    }

    pub fn quantity_of(&self, item_id: i64) -> i64 {
        self.view.read().as_ref().map_or(0, |cart| cart.quantity_of(item_id))
    }

    pub fn just_placed(&self) -> Option<i64> {
        (self.just_placed)()
    }

    /// Buys the cart as shown and opens the new order.
    async fn buy(mut self, order: PlaceOrder) -> Result<(), Failure> {
        if *self.busy.peek() {
            return Ok(());
        }
        self.busy.set(true);
        self.version += 1;
        let mut result = api::place_order(&order).await;
        if result.as_ref().is_err_and(|e| !e.refused()) {
            // No clear answer. The key makes it safe to ask again.
            sleep(Duration::from_secs(1)).await;
            result = api::place_order(&order).await;
        }
        self.busy.set(false);
        match result {
            Ok(order) => {
                self.view.set(Some(CartView::default()));
                self.just_placed.set(Some(order.summary.id));
                self.session.details_used(order.summary.delivery_address, order.summary.contact_phone);
                navigator().replace(Route::OrderPage { id: order.summary.id });
                Ok(())
            }
            Err(e) => {
                if e.signed_out() {
                    self.session.signed_out();
                } else {
                    self.refresh().await;
                }
                Err(e)
            }
        }
    }

    /// Puts a past order in the cart and opens the cart.
    pub async fn reorder(mut self, order_id: i64) -> Result<(), String> {
        if *self.busy.peek() {
            return Ok(());
        }
        self.busy.set(true);
        self.version += 1;
        let version = *self.version.peek();
        let result = api::reorder(order_id).await;
        self.busy.set(false);
        if *self.version.peek() != version {
            return Ok(()); // signed out meanwhile
        }
        match result {
            Ok(Reordered { order_id, cart, shortages }) => {
                self.load_failed.set(false);
                self.dismissed.set(false);
                self.view.set(Some(cart));
                self.reordered.set(Some((order_id, shortages)));
                navigator().push(Route::CartPage {});
                Ok(())
            }
            Err(e) => {
                if e.signed_out() {
                    self.session.signed_out();
                }
                Err(e.message)
            }
        }
    }

    async fn refresh(mut self) {
        if *self.busy.peek() {
            return;
        }
        let version = *self.version.peek();
        let result = api::cart(CartAction::Load).await;
        if *self.version.peek() != version {
            return;
        }
        self.load_failed.set(result.is_err());
        match result {
            Ok(cart) => self.view.set(Some(cart)),
            Err(e) if e.signed_out() => self.session.signed_out(),
            Err(_) => {}
        }
    }

    /// Saves a change. The error is a message to show next to the control.
    async fn apply(mut self, action: CartAction) -> Result<(), String> {
        if *self.busy.peek() {
            return Ok(());
        }
        self.busy.set(true);
        self.version += 1;
        let version = *self.version.peek();
        let result = api::cart(action).await;
        self.busy.set(false);
        if *self.version.peek() != version {
            return Ok(()); // signed out meanwhile
        }
        match result {
            Ok(cart) => {
                self.load_failed.set(false);
                self.dismissed.set(false);
                self.view.set(Some(cart));
                Ok(())
            }
            Err(e) => {
                if e.signed_out() {
                    self.session.signed_out();
                }
                Err(e.message)
            }
        }
    }
}

/// Call once at the root, after the session provider.
pub fn use_cart_provider() {
    let session = use_session();
    let mut cart = use_context_provider(|| Cart {
        session,
        view: Signal::new(None),
        load_failed: Signal::new(false),
        busy: Signal::new(false),
        version: Signal::new(0),
        idle: Signal::new(false),
        dismissed: Signal::new(false),
        just_placed: Signal::new(None),
        reordered: Signal::new(None),
    });

    use_effect(move || {
        let allowed = session.can(Capability::UseCart);
        cart.version += 1;
        cart.view.set(None);
        cart.load_failed.set(false);
        cart.dismissed.set(false);
        if allowed {
            spawn(cart.refresh());
        }
    });

    // Restarted by every new copy of the cart, so it always counts from the
    // last change.
    let mut timer = use_signal(|| None::<dioxus::core::Task>);
    use_effect(move || {
        let remind_in = cart.view.read().as_ref().and_then(CartView::remind_in_secs);
        if let Some(previous) = timer.take() {
            previous.cancel();
        }
        cart.idle.set(remind_in == Some(0));
        if let Some(secs) = remind_in.filter(|secs| *secs > 0) {
            timer.set(Some(spawn(async move {
                sleep(Duration::from_secs(secs.into())).await;
                cart.idle.set(true);
            })));
        }
    });

    // Coming back to this tab picks up what was added on another computer.
    use_future(move || async move {
        let (sender, mut returned) = unbounded::<()>();
        let window = web_sys::window().expect("runs in a browser");
        let _on_focus = EventListener::new(&window, "focus", move |_| {
            let _ = sender.unbounded_send(());
        });
        while returned.next().await.is_some() {
            if session.can(Capability::UseCart) {
                cart.refresh().await;
            }
        }
    });
}

pub fn use_cart() -> Cart {
    use_context::<Cart>()
}

/// Header link with the number of units. Only for those who can have a cart.
#[component]
pub fn CartLink() -> Element {
    let session = use_session();
    let cart = use_cart();
    if !session.can(Capability::UseCart) {
        return rsx! {};
    }
    let units = cart.view().map_or(0, |c| c.units);
    rsx! {
        Link { to: Route::CartPage {}, class: "cart-link",
            if units > 0 { "Cart ({units})" } else { "Cart" }
        }
    }
}

/// "You still have products in your cart", for a purchase left unfinished.
///
/// Browsers do not let a page show its own message while it closes, so this
/// appears when the customer is next on the site. Ordering will empty the
/// cart, which ends the reminder by itself.
#[component]
pub fn CartReminder() -> Element {
    let mut cart = use_cart();
    let on_cart_page = use_route::<Route>() == Route::CartPage {};
    let products = cart.view.read().as_ref().map_or(0, |view| view.lines.len());
    let show = products > 0 && (cart.idle)() && !(cart.dismissed)() && !on_cart_page;
    let what = if products == 1 { "1 product".to_owned() } else { format!("{products} products") };
    rsx! {
        div { role: "status",
            if show {
                div { class: "reminder",
                    p { "You still have {what} in your cart. Your purchase is not finished." }
                    Link { to: Route::CartPage {}, "Go to cart" }
                    button { r#type: "button", onclick: move |_| cart.dismissed.set(true), "Not now" }
                }
            }
        }
    }
}

/// Shown for products the visitor can buy; nothing otherwise.
#[component]
pub fn AddToCart(item: CatalogItem, #[props(default)] choose_quantity: bool) -> Element {
    let session = use_session();
    let cart = use_cart();
    let mut quantity = use_signal(|| "1".to_owned());
    let mut error = use_signal(|| None::<String>);
    if !session.can(Capability::UseCart) || item.stock <= 0 || item.price_cents.is_none() {
        return rsx! {};
    }

    let id = item.id;
    let add = move |event: FormEvent| async move {
        event.prevent_default();
        let Ok(count) = quantity.peek().trim().parse() else { return };
        let result = cart.apply(CartAction::Add(id, count)).await;
        if result.is_ok() {
            quantity.set("1".to_owned());
        }
        error.set(result.err());
    };
    let in_cart = cart.quantity_of(id);

    rsx! {
        form { class: "add-to-cart", onsubmit: add,
            if choose_quantity {
                label { r#for: "quantity", "Quantity" }
                input {
                    id: "quantity",
                    r#type: "number",
                    inputmode: "numeric",
                    required: true,
                    min: 1,
                    max: item.stock.min(MAX_QUANTITY),
                    value: quantity,
                    oninput: move |event| quantity.set(event.value()),
                }
            }
            button { r#type: "submit", class: "primary", aria_disabled: (cart.busy)(),
                "Add to cart"
                span { class: "visually-hidden", ": {item.name}" }
            }
            span { role: "status", class: "in-cart",
                if in_cart > 0 { "{in_cart} in cart" }
            }
            if let Some(message) = error() {
                p { role: "alert", class: "line-problem", "{message}" }
            }
        }
    }
}

#[component]
pub fn CartPage() -> Element {
    let session = use_session();
    let mut cart = use_cart();
    use_drop(move || cart.reordered.set(None));

    let content = match session.state() {
        SessionState::Unknown => rsx! {},
        SessionState::Guest => rsx! {
            p {
                SignInLink { "Sign in" }
                " to see your cart. It is saved in your account, on any computer."
            }
        },
        SessionState::SignedIn(_) if !session.can(Capability::UseCart) => rsx! {
            p { "Administrator accounts do not have a cart." }
        },
        SessionState::SignedIn(_) => match cart.view() {
            None if (cart.load_failed)() => rsx! {
                LoadFailed { what: "Your cart", onretry: move |_| { spawn(cart.refresh()); } }
            },
            None => rsx! { p { role: "status", "Loading your cart" } },
            Some(view) if view.lines.is_empty() => rsx! {
                p { "Your cart is empty." }
                Link { to: Route::home(), "Browse the catalog" }
                Link { to: Route::OrdersPage {}, "See your orders" }
            },
            Some(view) => rsx! { Lines { view } },
        },
    };
    rsx! {
        document::Title { "Cart | 5H's Distributor" }
        div { class: "cart",
            h1 { "Your cart" }
            ReorderNotice {}
            {content}
        }
    }
}

/// After "Order again": what came back, and what could not.
#[component]
fn ReorderNotice() -> Element {
    let cart = use_cart();
    let Some((order_id, shortages)) = (cart.reordered)() else {
        return rsx! {};
    };
    rsx! {
        div { class: "placed reordered", role: "status",
            p {
                if shortages.is_empty() {
                    "The products of order {order_id} are in your cart, at today's prices. Nothing is ordered until you buy."
                } else {
                    "Part of order {order_id} is in your cart, at today's prices. Nothing is ordered until you buy."
                }
            }
            if !shortages.is_empty() {
                ul {
                    for s in shortages {
                        li { key: "{s.name}",
                            if s.available == 0 {
                                "{s.name}: not available now"
                            } else {
                                "{s.name}: only {s.available} available, you ordered {s.ordered} last time"
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Lines(view: CartView) -> Element {
    let cart = use_cart();
    let mut confirming = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let excluded = view.lines.iter().any(|l| l.problem.is_some());

    let empty = move |_| async move {
        error.set(cart.apply(CartAction::Clear).await.err());
        confirming.set(false);
    };

    let total = view.total_cents;
    rsx! {
        ul { class: "cart-lines",
            for line in view.lines.clone() {
                li { key: "{line.item_id}", Line { line } }
            }
        }
        div { class: "cart-total",
            p { "Total " strong { {format::price(total)} } }
            if excluded {
                p { class: "hint", "Products with a notice are not included." }
            }
            p { class: "hint", "Saved in your account. You can continue on another computer. Prices and stock can change until you order." }
            Buy { view }
        }
        div { class: "cart-empty",
            if confirming() {
                span { "Remove everything from your cart?" }
                button { r#type: "button", class: "danger", onclick: empty, "Empty cart" }
                button { r#type: "button", onclick: move |_| confirming.set(false), "Keep items" }
            } else {
                button { r#type: "button", onclick: move |_| confirming.set(true), "Empty cart" }
            }
            if let Some(message) = error() {
                p { role: "alert", class: "line-problem", "{message}" }
            }
        }
    }
}

/// The Buy button, and the dialog that confirms the purchase.
#[component]
fn Buy(view: CartView) -> Element {
    let cart = use_cart();
    let session = use_session();
    let mut fulfilment = use_signal(|| None::<Fulfilment>);
    let mut address = use_signal(|| session.address().unwrap_or_default());
    let mut phone = use_signal(|| session.phone().unwrap_or_default());
    let mut dialog = use_signal(|| None::<HtmlDialogElement>);
    let mut error = use_signal(|| None::<String>);
    // Kept while the outcome of a try is unknown, so that trying again cannot
    // place the same order twice.
    let mut key = use_signal(|| None::<String>);
    let blocked = view.lines.iter().any(|l| l.problem.is_some());
    let busy = (cart.busy)();
    let total = format::price(view.total_cents);
    let what = match view.lines.len() {
        1 => "1 product".to_owned(),
        n => format!("{n} products"),
    };
    let fingerprint = view.fingerprint();

    let close = move || {
        if let Some(d) = dialog() {
            d.close();
        }
    };
    let confirm = move |event: FormEvent| {
        event.prevent_default();
        let cart_seen = fingerprint.clone();
        async move {
            let Some(fulfilment) = fulfilment() else { return };
            let delivery_address = (fulfilment == Fulfilment::Delivery).then(|| address());
            let checkout_key = key.peek().clone().unwrap_or_else(new_key);
            key.set(Some(checkout_key.clone()));
            if let Err(e) = cart.buy(PlaceOrder { checkout_key, cart: cart_seen, fulfilment, delivery_address, contact_phone: phone() }).await {
                if e.refused() {
                    key.set(None);
                }
                error.set(Some(e.message));
                close();
            }
        }
    };

    rsx! {
        if let Some(message) = error() {
            p { role: "alert", class: "form-error", "{message}" }
        }
        button {
            r#type: "button",
            class: "primary buy",
            disabled: blocked,
            onclick: move |_| {
                error.set(None);
                if let Some(d) = dialog() {
                    let _ = d.show_modal();
                }
            },
            "Buy"
        }
        if blocked {
            p { class: "hint", "To buy, change or remove the products with a notice." }
        }
        dialog {
            class: "confirm",
            aria_labelledby: "confirm-title",
            onmounted: move |event| dialog.set(event.as_web_event().dyn_into().ok()),
            h2 { id: "confirm-title", "Place this order?" }
            p { "{what}, {total} in total." }
            form { onsubmit: confirm,
                fieldset {
                    legend { "How do you want to get it?" }
                    for (choice , label) in [(Fulfilment::Pickup, "Pickup: I will collect it"), (Fulfilment::Delivery, "Delivery to my address")] {
                        label { key: "{label}",
                            input {
                                r#type: "radio",
                                name: "fulfilment",
                                value: choice.as_str(),
                                required: true,
                                checked: fulfilment() == Some(choice),
                                onchange: move |_| fulfilment.set(Some(choice)),
                            }
                            "{label}"
                        }
                    }
                }
                if fulfilment() == Some(Fulfilment::Delivery) {
                    div { class: "field",
                        label { r#for: "delivery-address", "Delivery address" }
                        textarea {
                            id: "delivery-address",
                            rows: 3,
                            required: true,
                            maxlength: ADDRESS_MAX as i64,
                            autocomplete: "street-address",
                            value: address,
                            oninput: move |event| address.set(event.value()),
                        }
                    }
                }
                div { class: "field",
                    label { r#for: "contact-phone", "Phone" }
                    input {
                        id: "contact-phone",
                        r#type: "tel",
                        required: true,
                        maxlength: PHONE_MAX as i64,
                        pattern: PHONE_PATTERN,
                        title: PHONE_HELP,
                        autocomplete: "tel",
                        aria_describedby: "contact-phone-hint",
                        value: phone,
                        oninput: move |event| phone.set(event.value()),
                    }
                    p { id: "contact-phone-hint", class: "hint", "So we can reach you about this order." }
                }
                p { "You pay when you receive or collect your order." }
                div { class: "confirm-actions",
                    button { r#type: "button", onclick: move |_| close(), "Go back" }
                    button { r#type: "submit", class: "primary", aria_disabled: busy,
                        if busy { "Placing order" } else { "Place order" }
                    }
                }
            }
        }
    }
}

fn new_key() -> String {
    let crypto = web_sys::window().and_then(|w| w.crypto().ok()).expect("browsers have crypto");
    let mut bytes = [0u8; 16];
    crypto.get_random_values_with_u8_array(&mut bytes).expect("16 bytes is allowed");
    distributor_shared::credentials::hex_encode(&bytes)
}

#[component]
fn Line(line: CartLine) -> Element {
    let cart = use_cart();
    let id = line.item_id;
    let saved = line.quantity;
    let mut text = use_signal(|| saved.to_string());
    let mut error = use_signal(|| None::<String>);

    // Follow the saved quantity when it changes, here or on another computer.
    use_effect(use_reactive!(|saved| text.set(saved.to_string())));

    let set = move |quantity: i64| async move {
        let result = cart.apply(CartAction::Set(id, quantity)).await;
        if result.is_err() {
            text.set(saved.to_string());
        }
        error.set(result.err());
    };
    let notice = line.problem.map(|problem| match problem {
        CartProblem::NoLongerSold => "No longer sold. Remove it to continue.".to_owned(),
        CartProblem::OutOfStock => "Out of stock right now.".to_owned(),
        CartProblem::NotEnoughStock => format!("Only {} in stock. Lower the quantity.", line.stock),
        CartProblem::NoPrice => "No price right now. Ask us for one.".to_owned(),
    });
    let editable = matches!(line.problem, None | Some(CartProblem::NotEnoughStock));
    let limit = line.stock.min(MAX_QUANTITY);

    rsx! {
        div { class: "photo", ProductImage { image_key: line.image_key.clone(), alt: "" } }
        div { class: "line-info",
            if line.problem == Some(CartProblem::NoLongerSold) {
                span { class: "line-name", "{line.name}" }
            } else {
                Link { class: "line-name", to: Route::ItemDetails { id }, "{line.name}" }
            }
            span { class: "sku", "{line.sku}" }
            if let Some(cents) = line.price_cents {
                span { class: "hint", "{format::price(cents)} each" }
            }
            if let Some(message) = error().or(notice) {
                p { role: "alert", class: "line-problem", "{message}" }
            }
        }
        div { class: "line-quantity",
            if editable {
                button {
                    r#type: "button",
                    aria_label: "One less {line.name}",
                    disabled: saved <= 1,
                    onclick: move |_| set((saved - 1).min(limit)),
                    "−"
                }
                input {
                    r#type: "number",
                    inputmode: "numeric",
                    min: 1,
                    max: limit,
                    aria_label: "Quantity of {line.name}",
                    value: text,
                    oninput: move |event| text.set(event.value()),
                    // Fires on Enter or when leaving the field, not on each key.
                    onchange: move |event| async move {
                        match event.value().trim().parse::<i64>() {
                            Ok(n) if n == saved => {}
                            Ok(n) => set(n).await,
                            Err(_) => text.set(saved.to_string()),
                        }
                    },
                }
                button {
                    r#type: "button",
                    aria_label: "One more {line.name}",
                    disabled: saved >= limit,
                    onclick: move |_| set(saved + 1),
                    "+"
                }
            } else {
                span { "Quantity {saved}" }
            }
        }
        strong { class: "line-total",
            if line.problem.is_none() {
                {line.total_cents().map(format::price)}
            }
        }
        button {
            r#type: "button",
            class: "line-remove",
            aria_label: "Remove {line.name}",
            onclick: move |_| async move { error.set(cart.apply(CartAction::Remove(id)).await.err()) },
            "Remove"
        }
    }
}
