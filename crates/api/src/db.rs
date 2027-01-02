//! All SQL for authentication. Every statement is parameterised.

use distributor_shared::dto::{AdminUserView, UserView};
use distributor_shared::Role;
use serde::Deserialize;
use wasm_bindgen::JsValue;
use worker::D1Database;

use crate::error::{ApiErr, ApiResult};

/// Failed sign-ins allowed per username inside the window.
pub const MAX_FAILURES: i64 = 5;
const SESSION_DAYS: &str = "+7 days";

#[derive(Deserialize)]
struct UserRow {
    id: i64,
    username: String,
    first_name: String,
    last_name: String,
    address: Option<String>,
    phone: Option<String>,
    role: String,
    #[serde(default)]
    is_active: i64,
}

impl UserRow {
    fn view(self) -> ApiResult<(UserView, bool)> {
        let role = self
            .role
            .parse::<Role>()
            .map_err(|e| ApiErr::Internal(e.to_string()))?;
        Ok((
            UserView { id: self.id, username: self.username, first_name: self.first_name, last_name: self.last_name, address: self.address, phone: self.phone, role },
            self.is_active != 0,
        ))
    }
}

#[derive(Deserialize)]
struct CredentialRow {
    #[serde(flatten)]
    user: UserRow,
    password_hash: String,
}

#[derive(Deserialize)]
struct Count {
    n: i64,
}

fn text(s: &str) -> JsValue {
    JsValue::from_str(s)
}

fn opt_text(s: &Option<String>) -> JsValue {
    match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => JsValue::from_str(v),
        None => JsValue::NULL,
    }
}

fn num(n: i64) -> JsValue {
    JsValue::from_f64(n as f64)
}

pub fn is_unique_violation(e: &worker::Error) -> bool {
    e.to_string().contains("UNIQUE constraint failed")
}

// --- sign-in ---------------------------------------------------------------

pub async fn recent_failures(db: &D1Database, username: &str) -> ApiResult<i64> {
    let row = db
        .prepare("SELECT COUNT(*) AS n FROM login_failures WHERE username = ?1 AND created_at > datetime('now', '-15 minutes')")
        .bind(&[text(username)])?
        .first::<Count>(None)
        .await?;
    Ok(row.map_or(0, |c| c.n))
}

pub async fn record_failure(db: &D1Database, username: &str) -> ApiResult<()> {
    db.batch(vec![
        db.prepare("DELETE FROM login_failures WHERE created_at < datetime('now', '-15 minutes')"),
        db.prepare("INSERT INTO login_failures (username) VALUES (?1)").bind(&[text(username)])?,
    ])
    .await?;
    Ok(())
}

pub async fn clear_failures(db: &D1Database, username: &str) -> ApiResult<()> {
    db.prepare("DELETE FROM login_failures WHERE username = ?1")
        .bind(&[text(username)])?
        .run()
        .await?;
    Ok(())
}

/// Returns the user, whether the account is active, and the stored hash.
pub async fn find_credentials(db: &D1Database, username: &str) -> ApiResult<Option<(UserView, bool, String)>> {
    let row = db
        .prepare("SELECT id, username, first_name, last_name, address, phone, role, is_active, password_hash FROM users WHERE username = ?1")
        .bind(&[text(username)])?
        .first::<CredentialRow>(None)
        .await?;
    row.map(|r| {
        let hash = r.password_hash;
        r.user.view().map(|(u, active)| (u, active, hash))
    })
    .transpose()
}

// --- sessions --------------------------------------------------------------

pub async fn create_session(db: &D1Database, token_hash: &str, user_id: i64) -> ApiResult<()> {
    db.batch(vec![
        db.prepare("DELETE FROM sessions WHERE expires_at <= datetime('now')"),
        db.prepare("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, datetime('now', ?3))")
            .bind(&[text(token_hash), num(user_id), text(SESSION_DAYS)])?,
    ])
    .await?;
    Ok(())
}

pub async fn delete_session(db: &D1Database, token_hash: &str) -> ApiResult<()> {
    db.prepare("DELETE FROM sessions WHERE token_hash = ?1")
        .bind(&[text(token_hash)])?
        .run()
        .await?;
    Ok(())
}

pub async fn delete_user_sessions(db: &D1Database, user_id: i64) -> ApiResult<()> {
    db.prepare("DELETE FROM sessions WHERE user_id = ?1")
        .bind(&[num(user_id)])?
        .run()
        .await?;
    Ok(())
}

/// Resolves a session to its user. The role is read from `users` on every
/// request, so a role change or deactivation takes effect immediately.
pub async fn user_for_session(db: &D1Database, token_hash: &str) -> ApiResult<Option<UserView>> {
    let row = db
        .prepare(
            "SELECT u.id, u.username, u.first_name, u.last_name, u.address, u.phone, u.role, u.is_active \
             FROM sessions s JOIN users u ON u.id = s.user_id \
             WHERE s.token_hash = ?1 AND s.expires_at > datetime('now') AND u.is_active = 1",
        )
        .bind(&[text(token_hash)])?
        .first::<UserRow>(None)
        .await?;
    row.map(|r| r.view().map(|(u, _)| u)).transpose()
}

// --- accounts --------------------------------------------------------------

pub struct NewUser<'a> {
    pub username: &'a str,
    pub password_hash: &'a str,
    pub first_name: &'a str,
    pub last_name: &'a str,
    pub address: &'a Option<String>,
    pub phone: &'a Option<String>,
    pub birthday: &'a Option<String>,
    pub role: Role,
}

/// Inserts a user. A taken username (case-insensitive) becomes `Conflict`.
pub async fn insert_user(db: &D1Database, u: NewUser<'_>) -> ApiResult<UserView> {
    let result = db
        .prepare(
            "INSERT INTO users (username, password_hash, first_name, last_name, address, birthday, role, phone) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             RETURNING id, username, first_name, last_name, address, phone, role, is_active",
        )
        .bind(&[
            text(u.username),
            text(u.password_hash),
            text(u.first_name.trim()),
            text(u.last_name.trim()),
            opt_text(u.address),
            opt_text(u.birthday),
            text(u.role.as_str()),
            opt_text(u.phone),
        ])?
        .first::<UserRow>(None)
        .await;
    match result {
        Ok(Some(row)) => Ok(row.view()?.0),
        Ok(None) => Err(ApiErr::Internal("insert returned no row".into())),
        Err(e) if is_unique_violation(&e) => Err(ApiErr::Conflict("That username is already taken".into())),
        Err(e) => Err(e.into()),
    }
}

/// The user's own changes. Blank values are stored as missing.
pub async fn update_details(db: &D1Database, id: i64, address: String, phone: String) -> ApiResult<UserView> {
    db.prepare(
        "UPDATE users SET address = ?2, phone = ?3 WHERE id = ?1 \
         RETURNING id, username, first_name, last_name, address, phone, role, is_active",
    )
    .bind(&[num(id), opt_text(&Some(address)), opt_text(&Some(phone))])?
    .first::<UserRow>(None)
    .await?
    .ok_or(ApiErr::NotFound)?
    .view()
    .map(|(user, _)| user)
}

pub async fn list_users(db: &D1Database) -> ApiResult<Vec<AdminUserView>> {
    let rows = db
        .prepare("SELECT id, username, first_name, last_name, address, phone, role, is_active FROM users ORDER BY username")
        .all()
        .await?
        .results::<UserRow>()?;
    rows.into_iter()
        .map(|r| r.view().map(|(user, is_active)| AdminUserView { user, is_active }))
        .collect()
}

pub async fn update_user(
    db: &D1Database,
    id: i64,
    role: Option<Role>,
    is_active: Option<bool>,
) -> ApiResult<Option<AdminUserView>> {
    let role_arg = role.map_or(JsValue::NULL, |r| text(r.as_str()));
    let active_arg = is_active.map_or(JsValue::NULL, |a| num(a as i64));
    let row = db
        .prepare(
            "UPDATE users SET role = COALESCE(?1, role), is_active = COALESCE(?2, is_active) WHERE id = ?3 \
             RETURNING id, username, first_name, last_name, address, phone, role, is_active",
        )
        .bind(&[role_arg, active_arg, num(id)])?
        .first::<UserRow>(None)
        .await?;
    row.map(|r| r.view().map(|(user, is_active)| AdminUserView { user, is_active }))
        .transpose()
}
