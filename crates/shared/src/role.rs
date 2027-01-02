//! Roles, price tiers and the permission matrix from the README.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// What a user is allowed to do. Stored in `users.role`.
/// A visitor without a session is a *guest* and has no `Role` at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Retail,
    HardwareStore,
    Corporate,
    Admin,
}

/// Which price list a customer sees. Matches `item_prices.tier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Retail,
    HardwareStore,
    Corporate,
}

/// Every action the API guards. One variant per row of the README matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    BrowseCatalog,
    ViewPrices,
    UseCart,
    ViewOrderHistory,
    BulkOrder,
    RepeatLastOrder,
    ManageCatalogAndUsers,
    ViewLowStock,
    ManageOrders,
}

impl Capability {
    pub const ALL: [Capability; 9] = [
        Capability::BrowseCatalog,
        Capability::ViewPrices,
        Capability::UseCart,
        Capability::ViewOrderHistory,
        Capability::BulkOrder,
        Capability::RepeatLastOrder,
        Capability::ManageCatalogAndUsers,
        Capability::ViewLowStock,
        Capability::ManageOrders,
    ];
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Retail, Role::HardwareStore, Role::Corporate, Role::Admin];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Retail => "retail",
            Role::HardwareStore => "hardware_store",
            Role::Corporate => "corporate",
            Role::Admin => "admin",
        }
    }

    /// For administrators only: customers never see their own role.
    pub fn label(self) -> &'static str {
        match self {
            Role::Retail => "Retail",
            Role::HardwareStore => "Hardware store",
            Role::Corporate => "Corporate",
            Role::Admin => "Administrator",
        }
    }

    /// The price list this role sees. `None` for admins: they are not
    /// customers, but may read every tier through the admin endpoints.
    pub fn price_tier(self) -> Option<Tier> {
        match self {
            Role::Retail => Some(Tier::Retail),
            Role::HardwareStore => Some(Tier::HardwareStore),
            Role::Corporate => Some(Tier::Corporate),
            Role::Admin => None,
        }
    }

    pub fn capabilities(self) -> Vec<Capability> {
        Capability::ALL.into_iter().filter(|c| self.can(*c)).collect()
    }

    /// The permission matrix. Keep in sync with the README table.
    pub fn can(self, cap: Capability) -> bool {
        use Capability::*;
        match cap {
            BrowseCatalog | ViewPrices => true,
            UseCart | ViewOrderHistory => self != Role::Admin,
            BulkOrder | RepeatLastOrder => self == Role::Corporate,
            ManageCatalogAndUsers | ViewLowStock | ManageOrders => self == Role::Admin,
        }
    }
}

/// Guests (no session) may only browse the catalog and see stock.
pub fn guest_can(cap: Capability) -> bool {
    cap == Capability::BrowseCatalog
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::Retail => "retail",
            Tier::HardwareStore => "hardware_store",
            Tier::Corporate => "corporate",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct UnknownRole(pub String);

impl fmt::Display for UnknownRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown role: {}", self.0)
    }
}

impl FromStr for Role {
    type Err = UnknownRole;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Role::ALL
            .into_iter()
            .find(|r| r.as_str() == s)
            .ok_or_else(|| UnknownRole(s.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Capability::*;

    #[test]
    fn matrix_matches_readme() {
        // (capability, retail, hardware_store, corporate, admin)
        let rows = [
            (BrowseCatalog, true, true, true, true),
            (ViewPrices, true, true, true, true),
            (UseCart, true, true, true, false),
            (ViewOrderHistory, true, true, true, false),
            (BulkOrder, false, false, true, false),
            (RepeatLastOrder, false, false, true, false),
            (ManageCatalogAndUsers, false, false, false, true),
            (ViewLowStock, false, false, false, true),
            (ManageOrders, false, false, false, true),
        ];
        for (cap, r, h, c, a) in rows {
            assert_eq!(Role::Retail.can(cap), r, "retail {cap:?}");
            assert_eq!(Role::HardwareStore.can(cap), h, "hardware {cap:?}");
            assert_eq!(Role::Corporate.can(cap), c, "corporate {cap:?}");
            assert_eq!(Role::Admin.can(cap), a, "admin {cap:?}");
        }
    }

    #[test]
    fn guests_only_browse() {
        assert!(guest_can(BrowseCatalog));
        for cap in [ViewPrices, UseCart, ViewOrderHistory, BulkOrder, RepeatLastOrder, ManageCatalogAndUsers, ViewLowStock, ManageOrders] {
            assert!(!guest_can(cap), "{cap:?}");
        }
    }

    #[test]
    fn tiers() {
        assert_eq!(Role::Retail.price_tier(), Some(Tier::Retail));
        assert_eq!(Role::HardwareStore.price_tier(), Some(Tier::HardwareStore));
        assert_eq!(Role::Corporate.price_tier(), Some(Tier::Corporate));
        assert_eq!(Role::Admin.price_tier(), None);
    }

    #[test]
    fn string_round_trip_matches_db_check_constraint() {
        for role in Role::ALL {
            assert_eq!(role.as_str().parse::<Role>(), Ok(role));
            assert_eq!(serde_json::to_string(&role).unwrap(), format!("\"{}\"", role.as_str()));
        }
        assert!("superuser".parse::<Role>().is_err());
    }
}
