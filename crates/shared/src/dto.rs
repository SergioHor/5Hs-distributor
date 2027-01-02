//! JSON bodies exchanged between the frontend and the API.

use crate::{Capability, Role};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

/// Public self-registration. Always creates a `retail` account;
/// other roles are assigned by an administrator.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub birthday: Option<String>,
}

/// Body of `PUT /api/auth/me`: what people may change about themselves.
/// Blank removes the value.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpdateDetailsRequest {
    pub address: String,
    pub phone: String,
}

/// Admin-provisioned account with an explicit role.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CreateUserRequest {
    #[serde(flatten)]
    pub account: RegisterRequest,
    pub role: Role,
}

/// Admin edit. Absent fields are left unchanged.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpdateUserRequest {
    #[serde(default)]
    pub role: Option<Role>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

/// The signed-in user as they see themselves. Pricing tiers are internal, so
/// this lists what the user can do instead of naming their role.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct SessionView {
    pub id: i64,
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    pub capabilities: Vec<Capability>,
}

impl SessionView {
    pub fn can(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }
}

impl From<UserView> for SessionView {
    fn from(u: UserView) -> Self {
        Self {
            id: u.id,
            username: u.username,
            first_name: u.first_name,
            last_name: u.last_name,
            address: u.address,
            phone: u.phone,
            capabilities: u.role.capabilities(),
        }
    }
}

/// A user with their role. Server-side and admin responses only: send
/// `SessionView` to the user themselves. Never contains the hash.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct UserView {
    pub id: i64,
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    pub role: Role,
}

/// Admin-only listing row; includes `is_active`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct AdminUserView {
    #[serde(flatten)]
    pub user: UserView,
    pub is_active: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ApiError {
    pub error: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_user_flattens_account_fields() {
        let body = r#"{"username":"newhire","password":"correct-horse","first_name":"N","last_name":"H","role":"corporate"}"#;
        let req: CreateUserRequest = serde_json::from_str(body).unwrap();
        assert_eq!(req.account.username, "newhire");
        assert_eq!(req.role, Role::Corporate);
    }

    #[test]
    fn unknown_role_is_rejected() {
        let body = r#"{"username":"x","password":"y","first_name":"N","last_name":"H","role":"root"}"#;
        assert!(serde_json::from_str::<CreateUserRequest>(body).is_err());
    }

    #[test]
    fn session_view_does_not_reveal_the_tier() {
        let view = |role| {
            let u = UserView { id: 1, username: "a".into(), first_name: "A".into(), last_name: "B".into(), address: None, phone: None, role };
            serde_json::to_string(&SessionView::from(u)).unwrap()
        };
        assert!(!view(Role::HardwareStore).contains("role"));
        assert_eq!(view(Role::Retail), view(Role::HardwareStore));
        assert!(view(Role::Corporate).contains("bulk_order"));
    }

    #[test]
    fn user_view_has_no_password_field() {
        let v = UserView { id: 1, username: "a".into(), first_name: "A".into(), last_name: "B".into(), address: None, phone: None, role: Role::Admin };
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains("password"));
    }
}
