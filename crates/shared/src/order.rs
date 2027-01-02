//! Orders and their lifecycle.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::validation;
use crate::Role;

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

    pub fn as_str(self) -> &'static str {
        match self {
            OrderStatus::PendingConfirmation => "pending_confirmation",
            OrderStatus::Forthcoming => "forthcoming",
            OrderStatus::AlmostReady => "almost_ready",
            OrderStatus::Ready => "ready",
            OrderStatus::PendingPayment => "pending_payment",
            OrderStatus::Paid => "paid",
        }
    }

    pub fn next(self) -> Option<Self> {
        Self::ALL.into_iter().find(|s| *s > self)
    }

    pub fn previous(self) -> Option<Self> {
        Self::ALL.into_iter().rev().find(|s| *s < self)
    }

    /// Until the products leave, an administrator can still cancel. After
    /// that they are not on the shelf, so the stock must not go back up.
    pub fn admin_can_cancel(self) -> bool {
        self <= OrderStatus::Ready
    }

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
    /// How to reach the customer about this order.
    #[serde(default)]
    pub contact_phone: String,
}

impl PlaceOrder {
    pub fn phone(&self) -> Result<&str, &'static str> {
        let phone = self.contact_phone.trim();
        if phone.is_empty() {
            return Err("Enter a phone number, so we can reach you about your order");
        }
        validation::phone(phone)?;
        Ok(phone)
    }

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
    /// Unknown for orders older than phone numbers.
    pub contact_phone: Option<String>,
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

pub const ADMIN_PAGE_SIZE: i64 = 50;

/// Which orders an administrator is looking at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum OrderFilter {
    /// Everything that still needs work: not paid and not cancelled.
    #[default]
    Open,
    Status(OrderStatus),
    Cancelled,
}

impl OrderFilter {
    pub const ALL: [OrderFilter; 8] = [
        OrderFilter::Open,
        OrderFilter::Status(OrderStatus::PendingConfirmation),
        OrderFilter::Status(OrderStatus::Forthcoming),
        OrderFilter::Status(OrderStatus::AlmostReady),
        OrderFilter::Status(OrderStatus::Ready),
        OrderFilter::Status(OrderStatus::PendingPayment),
        OrderFilter::Status(OrderStatus::Paid),
        OrderFilter::Cancelled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OrderFilter::Open => "All open",
            OrderFilter::Status(s) => s.label(),
            OrderFilter::Cancelled => "Cancelled",
        }
    }

    pub fn includes(self, status: OrderStatus, cancelled: bool) -> bool {
        match self {
            OrderFilter::Open => !cancelled && status != OrderStatus::Paid,
            OrderFilter::Status(s) => !cancelled && status == s,
            OrderFilter::Cancelled => cancelled,
        }
    }

    /// Nothing left to do for these.
    pub fn is_closed(self) -> bool {
        matches!(self, OrderFilter::Cancelled | OrderFilter::Status(OrderStatus::Paid))
    }
}

impl fmt::Display for OrderFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            OrderFilter::Open => "open",
            OrderFilter::Status(s) => s.as_str(),
            OrderFilter::Cancelled => "cancelled",
        })
    }
}

impl FromStr for OrderFilter {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL.into_iter().find(|f| f.to_string() == s).ok_or("unknown order filter")
    }
}

impl TryFrom<String> for OrderFilter {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<OrderFilter> for String {
    fn from(f: OrderFilter) -> Self {
        f.to_string()
    }
}

/// Who placed an order. For administrators only: it includes the role.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Customer {
    pub id: i64,
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    /// The number in the account, which may have changed since the order.
    pub phone: Option<String>,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct AdminOrderSummary {
    #[serde(flatten)]
    pub summary: OrderSummary,
    pub customer: Customer,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct AdminOrderView {
    #[serde(flatten)]
    pub order: AdminOrderSummary,
    pub lines: Vec<OrderLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct FilterCount {
    pub show: OrderFilter,
    pub orders: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct AdminOrderPage {
    pub orders: Vec<AdminOrderSummary>,
    /// Number of orders behind every filter, in display order.
    pub counts: Vec<FilterCount>,
}

impl AdminOrderPage {
    pub fn count(&self, show: OrderFilter) -> i64 {
        self.counts.iter().find(|c| c.show == show).map_or(0, |c| c.orders)
    }
}

/// Body of `POST /api/admin/orders/:id/status`.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
pub struct ChangeStatus {
    /// The status the administrator saw when deciding.
    pub from: OrderStatus,
    pub to: OrderStatus,
}

impl ChangeStatus {
    pub fn is_one_step(&self) -> bool {
        self.from.next() == Some(self.to) || self.from.previous() == Some(self.to)
    }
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
    fn status_text_and_steps() {
        for s in OrderStatus::ALL {
            assert_eq!(serde_json::to_string(&s).unwrap(), format!("\"{}\"", s.as_str()));
        }
        assert_eq!(OrderStatus::PendingConfirmation.previous(), None);
        assert_eq!(OrderStatus::PendingConfirmation.next(), Some(OrderStatus::Forthcoming));
        assert_eq!(OrderStatus::Ready.previous(), Some(OrderStatus::AlmostReady));
        assert_eq!(OrderStatus::Paid.next(), None);
        let step = |from, to| ChangeStatus { from, to }.is_one_step();
        assert!(step(OrderStatus::Ready, OrderStatus::PendingPayment) && step(OrderStatus::Paid, OrderStatus::PendingPayment));
        assert!(!step(OrderStatus::Ready, OrderStatus::Ready) && !step(OrderStatus::Forthcoming, OrderStatus::Paid));
    }

    #[test]
    fn admins_cancel_until_the_products_leave() {
        let allowed: Vec<bool> = OrderStatus::ALL.iter().map(|s| s.admin_can_cancel()).collect();
        assert_eq!(allowed, [true, true, true, true, false, false]);
    }

    #[test]
    fn filters() {
        for f in OrderFilter::ALL {
            assert_eq!(f.to_string().parse(), Ok(f));
        }
        assert!("everything".parse::<OrderFilter>().is_err());
        // Every order is either open, paid or cancelled, never two of them.
        for status in OrderStatus::ALL {
            for cancelled in [false, true] {
                let groups = [OrderFilter::Open, OrderFilter::Status(OrderStatus::Paid), OrderFilter::Cancelled];
                assert_eq!(groups.iter().filter(|f| f.includes(status, cancelled)).count(), 1);
            }
        }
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
            contact_phone: " 555 0101 ".to_owned(),
        };
        assert_eq!(order(Fulfilment::Pickup, None).phone(), Ok("555 0101"));
        for bad in ["", "  ", "nope"] {
            assert!(PlaceOrder { contact_phone: bad.into(), ..order(Fulfilment::Pickup, None) }.phone().is_err());
        }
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
