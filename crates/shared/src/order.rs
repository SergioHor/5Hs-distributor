//! Orders and their lifecycle.

use serde::{Deserialize, Serialize};

use crate::validation;

/// In the order they happen. Matches the check constraint on `orders.status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    PendingConfirmation,
    Forthcoming,
    AlmostReady,
    Ready,
    PendingPayment,
    Paid,
}

impl OrderStatus {
    pub const ALL: [OrderStatus; 6] = [
        OrderStatus::PendingConfirmation,
        OrderStatus::Forthcoming,
        OrderStatus::AlmostReady,
        OrderStatus::Ready,
        OrderStatus::PendingPayment,
        OrderStatus::Paid,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrderStatus::PendingConfirmation => "Pending confirmation",
            OrderStatus::Forthcoming => "Forthcoming",
            OrderStatus::AlmostReady => "Almost ready",
            OrderStatus::Ready => "Ready",
            OrderStatus::PendingPayment => "Pending payment",
            OrderStatus::Paid => "Paid",
        }
    }

    /// Until packing starts, the customer can still cancel.
    pub fn can_cancel(self) -> bool {
        self < OrderStatus::AlmostReady
    }

    /// What it means for the customer.
    pub fn meaning(self, fulfilment: Option<Fulfilment>) -> &'static str {
        let delivery = fulfilment == Some(Fulfilment::Delivery);
        match self {
            OrderStatus::PendingConfirmation => "We received your order and will confirm it.",
            OrderStatus::Forthcoming => "Confirmed and waiting to be prepared.",
            OrderStatus::AlmostReady => "Being picked and packed.",
            OrderStatus::Ready if delivery => "Packed and ready to be delivered to you.",
            OrderStatus::Ready => "Ready for you to collect.",
            OrderStatus::PendingPayment if delivery => "Delivered, waiting for payment.",
            OrderStatus::PendingPayment => "Collected, waiting for payment.",
            OrderStatus::Paid => "Payment received. The order is closed.",
        }
    }
}

/// How the customer gets the products.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fulfilment {
    Pickup,
    Delivery,
}

impl Fulfilment {
    pub fn as_str(self) -> &'static str {
        match self {
            Fulfilment::Pickup => "pickup",
            Fulfilment::Delivery => "delivery",
        }
    }
}

/// Body of `POST /api/orders`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlaceOrder {
    /// Same value when retrying the same purchase, new for each purchase.
    pub checkout_key: String,
    /// `CartView::fingerprint` of the cart the customer agreed to buy.
    pub cart: String,
    pub fulfilment: Fulfilment,
    /// Required for delivery, ignored for pickup.
    #[serde(default)]
    pub delivery_address: Option<String>,
}

impl PlaceOrder {
    /// The address to store: `None` for pickup.
    pub fn address(&self) -> Result<Option<&str>, &'static str> {
        if self.fulfilment == Fulfilment::Pickup {
            return Ok(None);
        }
        let address = self.delivery_address.as_deref().map_or("", str::trim);
        if address.is_empty() {
            return Err("Enter the delivery address");
        }
        validation::address(address)?;
        Ok(Some(address))
    }
}

pub fn checkout_key(value: &str) -> Result<(), &'static str> {
    if (16..=64).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        Ok(())
    } else {
        Err("Invalid checkout key")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct OrderSummary {
    pub id: i64,
    pub status: OrderStatus,
    pub total_cents: i64,
    /// UTC, `YYYY-MM-DD HH:MM:SS`.
    pub created_at: String,
    /// Unknown for orders older than the choice.
    pub fulfilment: Option<Fulfilment>,
    pub delivery_address: Option<String>,
    pub cancelled_at: Option<String>,
}

impl OrderSummary {
    pub fn label(&self) -> &'static str {
        if self.cancelled_at.is_some() { "Cancelled" } else { self.status.label() }
    }

    pub fn can_cancel(&self) -> bool {
        self.cancelled_at.is_none() && self.status.can_cancel()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct OrderLine {
    pub item_id: i64,
    pub sku: String,
    pub name: String,
    pub quantity: i64,
    /// The price at the time of the order.
    pub unit_price_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct OrderView {
    #[serde(flatten)]
    pub summary: OrderSummary,
    pub lines: Vec<OrderLine>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_match_the_database() {
        let names: Vec<String> = OrderStatus::ALL.iter().map(|s| serde_json::to_string(s).unwrap()).collect();
        assert_eq!(
            names.join(" "),
            r#""pending_confirmation" "forthcoming" "almost_ready" "ready" "pending_payment" "paid""#
        );
        assert!(OrderStatus::ALL.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn cancelling_stops_at_packing() {
        let allowed: Vec<bool> = OrderStatus::ALL.iter().map(|s| s.can_cancel()).collect();
        assert_eq!(allowed, [true, true, false, false, false, false]);
    }

    #[test]
    fn delivery_needs_an_address() {
        let order = |fulfilment, address: Option<&str>| PlaceOrder {
            checkout_key: String::new(),
            cart: String::new(),
            fulfilment,
            delivery_address: address.map(str::to_owned),
        };
        assert_eq!(order(Fulfilment::Delivery, Some(" 5 Main Ave ")).address(), Ok(Some("5 Main Ave")));
        assert_eq!(order(Fulfilment::Pickup, Some("5 Main Ave")).address(), Ok(None));
        for bad in [None, Some("  "), Some("x".repeat(301).as_str())] {
            assert!(order(Fulfilment::Delivery, bad).address().is_err());
        }
    }

    #[test]
    fn checkout_keys() {
        assert!(checkout_key("3b241101-e2bb-4255-8caf-4136c566a962").is_ok());
        for bad in ["", "short", "has spaces in it, sorry", &"a".repeat(65)] {
            assert!(checkout_key(bad).is_err(), "{bad:?}");
        }
    }
}
