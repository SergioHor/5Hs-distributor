use distributor_shared::cookie;
use distributor_shared::credentials::{hex_encode, SESSION_TOKEN_LEN};
use distributor_shared::dto::{
    CreateUserRequest, LoginRequest, RegisterRequest, SessionView, UpdateDetailsRequest, UpdateUserRequest,
};
use distributor_shared::{validation, Capability, Role};
use serde::de::DeserializeOwned;
use serde::Serialize;
use worker::{D1Database, Request, Response};

use crate::auth;
use crate::db::{self, NewUser, MAX_FAILURES};
use crate::error::{ApiErr, ApiResult};
use crate::password;
use crate::webcrypto::{random_bytes, sha256_hex};

fn internal<E: std::fmt::Debug>(e: E) -> ApiErr {
    ApiErr::Internal(format!("{e:?}"))
}

pub(crate) async fn parse_json<T: DeserializeOwned>(req: &mut Request) -> ApiResult<T> {
    req.json::<T>()
        .await
        .map_err(|_| ApiErr::BadRequest("Request body must be valid JSON with the expected fields".into()))
}

pub(crate) fn json<T: Serialize>(value: &T, status: u16) -> ApiResult<Response> {
    let mut resp = Response::from_json(value)?.with_status(status);
    resp.headers_mut().set("Cache-Control", "no-store")?;
    Ok(resp)
}

fn check_account(account: &RegisterRequest) -> ApiResult<()> {
    validation::username(account.username.trim())
        .and_then(|_| validation::password(&account.password))
        .and_then(|_| validation::person_name(&account.first_name))
        .and_then(|_| validation::person_name(&account.last_name))
        .and_then(|_| validation::address(account.address.as_deref().unwrap_or_default()))
        .and_then(|_| validation::phone(account.phone.as_deref().unwrap_or_default()))
        .and_then(|_| validation::birthday(account.birthday.as_deref().unwrap_or_default()))
        .map_err(|m| ApiErr::BadRequest(m.into()))
}

/// Creates a session row and returns the `Set-Cookie` value.
async fn start_session(db: &D1Database, user_id: i64, secure: bool) -> ApiResult<String> {
    let token = hex_encode(&random_bytes(SESSION_TOKEN_LEN).map_err(internal)?);
    let hash = sha256_hex(&token).await.map_err(internal)?;
    db::create_session(db, &hash, user_id).await?;
    Ok(cookie::session_set(&token, secure))
}

fn with_cookie(mut resp: Response, set_cookie: &str) -> ApiResult<Response> {
    resp.headers_mut().set("Set-Cookie", set_cookie)?;
    Ok(resp)
}

// --- /api/auth ---------------------------------------------------------------

pub async fn login(mut req: Request, db: &D1Database, secure: bool) -> ApiResult<Response> {
    let body: LoginRequest = parse_json(&mut req).await?;
    let username = body.username.trim();
    if username.is_empty() || body.password.is_empty() {
        return Err(ApiErr::BadRequest("Username and password are required".into()));
    }
    // Refuse oversized passwords before spending CPU on them.
    if body.password.chars().count() > validation::PASSWORD_MAX {
        return Err(ApiErr::InvalidCredentials);
    }
    if db::recent_failures(db, username).await? >= MAX_FAILURES {
        return Err(ApiErr::TooManyAttempts);
    }

    let found = db::find_credentials(db, username).await?;
    let stored = found.as_ref().map(|(_, _, hash)| hash.as_str());
    let password_ok = password::verify(&body.password, stored).await?;

    match found {
        Some((user, true, _)) if password_ok => {
            db::clear_failures(db, username).await?;
            let set_cookie = start_session(db, user.id, secure).await?;
            with_cookie(json(&SessionView::from(user), 200)?, &set_cookie)
        }
        _ => {
            // Same answer for unknown user, wrong password and disabled account.
            db::record_failure(db, username).await?;
            Err(ApiErr::InvalidCredentials)
        }
    }
}

pub async fn register(mut req: Request, db: &D1Database, secure: bool) -> ApiResult<Response> {
    let body: RegisterRequest = parse_json(&mut req).await?;
    check_account(&body)?;
    let hash = password::hash(&body.password).await?;
    // Self-registration can only ever create a retail customer.
    let user = db::insert_user(
        db,
        NewUser {
            username: body.username.trim(),
            password_hash: &hash,
            first_name: &body.first_name,
            last_name: &body.last_name,
            address: &body.address,
            phone: &body.phone,
            birthday: &body.birthday,
            role: Role::Retail,
        },
    )
    .await?;
    let set_cookie = start_session(db, user.id, secure).await?;
    with_cookie(json(&SessionView::from(user), 201)?, &set_cookie)
}

pub async fn logout(req: Request, db: &D1Database, secure: bool) -> ApiResult<Response> {
    if let Some(token) = auth::session_token(&req) {
        let hash = sha256_hex(&token).await.map_err(internal)?;
        db::delete_session(db, &hash).await?;
    }
    let resp = Response::empty()?.with_status(204);
    with_cookie(resp, &cookie::session_clear(secure))
}

pub async fn me(req: Request, db: &D1Database) -> ApiResult<Response> {
    let user = auth::current_user(&req, db).await?.ok_or(ApiErr::Unauthorized)?;
    json(&SessionView::from(user), 200)
}

pub async fn update_me(mut req: Request, db: &D1Database) -> ApiResult<Response> {
    let user = auth::current_user(&req, db).await?.ok_or(ApiErr::Unauthorized)?;
    let body: UpdateDetailsRequest = parse_json(&mut req).await?;
    validation::address(&body.address)
        .and_then(|_| validation::phone(&body.phone))
        .map_err(|m| ApiErr::BadRequest(m.into()))?;
    json(&SessionView::from(db::update_details(db, user.id, body.address, body.phone).await?), 200)
}

// --- /api/admin/users --------------------------------------------------------

pub async fn admin_list_users(req: Request, db: &D1Database) -> ApiResult<Response> {
    auth::require(&req, db, Capability::ManageCatalogAndUsers).await?;
    json(&db::list_users(db).await?, 200)
}

pub async fn admin_create_user(mut req: Request, db: &D1Database) -> ApiResult<Response> {
    auth::require(&req, db, Capability::ManageCatalogAndUsers).await?;
    let body: CreateUserRequest = parse_json(&mut req).await?;
    check_account(&body.account)?;
    let hash = password::hash(&body.account.password).await?;
    let a = &body.account;
    let user = db::insert_user(
        db,
        NewUser {
            username: a.username.trim(),
            password_hash: &hash,
            first_name: &a.first_name,
            last_name: &a.last_name,
            address: &a.address,
            phone: &a.phone,
            birthday: &a.birthday,
            role: body.role,
        },
    )
    .await?;
    json(&user, 201)
}

pub async fn admin_update_user(mut req: Request, db: &D1Database, id: &str) -> ApiResult<Response> {
    let admin = auth::require(&req, db, Capability::ManageCatalogAndUsers).await?;
    let id: i64 = id.parse().map_err(|_| ApiErr::NotFound)?;
    let body: UpdateUserRequest = parse_json(&mut req).await?;
    if body.role.is_none() && body.is_active.is_none() {
        return Err(ApiErr::BadRequest("Nothing to update".into()));
    }
    // An admin cannot lock themselves out, which also guarantees at least one
    // active admin always remains.
    if id == admin.id && (body.role.is_some_and(|r| r != Role::Admin) || body.is_active == Some(false)) {
        return Err(ApiErr::BadRequest("You cannot demote or disable your own account".into()));
    }
    let updated = db::update_user(db, id, body.role, body.is_active)
        .await?
        .ok_or(ApiErr::NotFound)?;
    if body.is_active == Some(false) {
        db::delete_user_sessions(db, id).await?;
    }
    json(&updated, 200)
}
