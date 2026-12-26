//! Types and rules shared by the Worker API and the Dioxus frontend.
//!
//! Nothing here touches the network, the database or Web Crypto, so all of it
//! is unit-tested natively with `cargo test`.

pub mod cart;
pub mod catalog;
pub mod cookie;
pub mod credentials;
pub mod dto;
pub mod format;
pub mod order;
pub mod role;
pub mod validation;

pub use role::{Capability, Role, Tier};
