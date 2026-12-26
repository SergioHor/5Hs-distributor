//! Orders and their lifecycle.

use serde::{Deserialize, Serialize};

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

    /// What it means for the customer.
    pub fn meaning(self) -> &'static str {
        match self {
            OrderStatus::PendingConfirmation => "We received your order and will confirm it.",
            OrderStatus::Forthcoming => "Confirmed and waiting to be prepared.",
            OrderStatus::AlmostReady => "Being picked and packed.",
            OrderStatus::Ready => "Ready for pickup or dispatch.",
            OrderStatus::PendingPayment => "Delivered or collected, waiting for payment.",
            OrderStatus::Paid => "Payment received. The order is closed.",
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
    fn checkout_keys() {
        assert!(checkout_key("3b241101-e2bb-4255-8caf-4136c566a962").is_ok());
        for bad in ["", "short", "has spaces in it, sorry", &"a".repeat(65)] {
            assert!(checkout_key(bad).is_err(), "{bad:?}");
        }
    }
}
