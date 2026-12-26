//! The shopping cart: request and response types, and its rules.
//!
//! A cart belongs to the account, not the browser, and has no expiry. It does
//! not reserve stock, so a line can stop being buyable while it waits; such
//! lines stay in the cart and are marked with a `CartProblem`.

use serde::{Deserialize, Serialize};

pub const MAX_QUANTITY: i64 = 9_999;
/// How long a cart must sit unchanged before the customer is reminded of it.
pub const REMIND_AFTER_SECS: i64 = 30 * 60;

/// Body of both "add" (how many more) and "set" (how many in total).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CartQuantity {
    pub quantity: i64,
}

pub fn quantity(value: i64) -> Result<(), &'static str> {
    if (1..=MAX_QUANTITY).contains(&value) {
        Ok(())
    } else {
        Err("Quantity must be between 1 and 9999")
    }
}

/// Why a line cannot be bought as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CartProblem {
    NoLongerSold,
    OutOfStock,
    NotEnoughStock,
    NoPrice,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct CartLine {
    pub item_id: i64,
    pub sku: String,
    pub name: String,
    pub image_key: Option<String>,
    pub stock: i64,
    pub quantity: i64,
    /// Today's price for this customer. It is fixed only when they order.
    pub price_cents: Option<i64>,
    pub problem: Option<CartProblem>,
}

impl CartLine {
    pub fn find_problem(active: bool, stock: i64, quantity: i64, price: Option<i64>) -> Option<CartProblem> {
        if !active {
            Some(CartProblem::NoLongerSold)
        } else if stock <= 0 {
            Some(CartProblem::OutOfStock)
        } else if price.is_none() {
            Some(CartProblem::NoPrice)
        } else if quantity > stock {
            Some(CartProblem::NotEnoughStock)
        } else {
            None
        }
    }

    pub fn total_cents(&self) -> Option<i64> {
        self.price_cents.map(|price| price * self.quantity)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct CartView {
    pub lines: Vec<CartLine>,
    /// Units in the cart, over all lines.
    pub units: i64,
    /// Only lines without a problem count.
    pub total_cents: i64,
    /// Seconds since the cart last changed, on any computer.
    pub idle_secs: i64,
}

impl CartView {
    pub fn new(lines: Vec<CartLine>, idle_secs: i64) -> Self {
        Self {
            idle_secs,
            units: lines.iter().map(|l| l.quantity).sum(),
            total_cents: lines
                .iter()
                .filter(|l| l.problem.is_none())
                .filter_map(CartLine::total_cents)
                .sum(),
            lines,
        }
    }

    /// Seconds from now until the customer should be reminded; 0 when it is
    /// already time, `None` when there is nothing in the cart.
    pub fn remind_in_secs(&self) -> Option<u32> {
        let left = REMIND_AFTER_SECS - self.idle_secs;
        (!self.lines.is_empty()).then(|| left.clamp(0, REMIND_AFTER_SECS) as u32)
    }

    /// Identifies exactly what is being bought: products, quantities and
    /// prices. The server builds the same text from the database when ordering,
    /// so a customer can never buy something other than what was on screen.
    pub fn fingerprint(&self) -> String {
        let mut lines: Vec<&CartLine> = self.lines.iter().collect();
        lines.sort_by_key(|l| l.item_id);
        lines
            .iter()
            .map(|l| format!("{}:{}:{}", l.item_id, l.quantity, l.price_cents.map_or("none".to_owned(), |p| p.to_string())))
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn quantity_of(&self, item_id: i64) -> i64 {
        self.lines.iter().find(|l| l.item_id == item_id).map_or(0, |l| l.quantity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(item_id: i64, stock: i64, quantity: i64, price: Option<i64>) -> CartLine {
        CartLine {
            item_id,
            sku: "S".into(),
            name: "N".into(),
            image_key: None,
            stock,
            quantity,
            price_cents: price,
            problem: CartLine::find_problem(true, stock, quantity, price),
        }
    }

    #[test]
    fn problems() {
        use CartProblem::*;
        for (active, stock, quantity, price, expected) in [
            (true, 5, 5, Some(1), None),
            (true, 5, 6, Some(1), Some(NotEnoughStock)),
            (true, 0, 1, Some(1), Some(OutOfStock)),
            (true, 5, 1, None, Some(NoPrice)),
            (false, 5, 1, Some(1), Some(NoLongerSold)),
        ] {
            assert_eq!(CartLine::find_problem(active, stock, quantity, price), expected);
        }
    }

    #[test]
    fn total_counts_only_buyable_lines() {
        let cart = CartView::new(vec![line(1, 10, 2, Some(1999)), line(2, 0, 3, Some(500)), line(3, 9, 1, None)], 0);
        assert_eq!((cart.units, cart.total_cents), (6, 3998));
        assert_eq!((cart.quantity_of(2), cart.quantity_of(9)), (3, 0));
    }

    #[test]
    fn fingerprint_ignores_display_order() {
        let cart = CartView::new(vec![line(10, 9, 1, Some(5)), line(2, 9, 3, Some(700)), line(3, 9, 1, None)], 0);
        assert_eq!(cart.fingerprint(), "2:3:700,3:1:none,10:1:5");
        assert_eq!(CartView::default().fingerprint(), "");
    }

    #[test]
    fn reminder_time() {
        let cart = |idle| CartView::new(vec![line(1, 10, 1, Some(100))], idle).remind_in_secs();
        assert_eq!(cart(0), Some(1800));
        assert_eq!(cart(1799), Some(1));
        assert_eq!(cart(1800), Some(0));
        assert_eq!(cart(999_999), Some(0));
        assert_eq!(cart(-5), Some(1800));
        assert_eq!(CartView::new(vec![], 9_999).remind_in_secs(), None);
    }

    #[test]
    fn quantities() {
        assert!(quantity(1).is_ok() && quantity(9_999).is_ok());
        assert!(quantity(0).is_err() && quantity(-1).is_err() && quantity(10_000).is_err());
    }
}
