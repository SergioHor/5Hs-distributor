//! Resolving the caller and enforcing the permission matrix.

use distributor_shared::cookie::session_from_header;
use distributor_shared::dto::UserView;
use distributor_shared::Capability;
use worker::{D1Database, Request};

use crate::db;
use crate::error::{ApiErr, ApiResult};
use crate::webcrypto::sha256_hex;

pub fn session_token(req: &Request) -> Option<String> {
    let header = req.headers().get("Cookie").ok().flatten()?;
    session_from_header(&header).map(str::to_owned)
}

/// The signed-in user, or `None` for a guest.
pub async fn current_user(req: &Request, db: &D1Database) -> ApiResult<Option<UserView>> {
    let Some(token) = session_token(req) else { return Ok(None) };
    let hash = sha256_hex(&token)
        .await
        .map_err(|e| ApiErr::Internal(format!("{e:?}")))?;
    db::user_for_session(db, &hash).await
}

/// 401 for guests, 403 for signed-in users whose role lacks the capability.
///
/// Later features (cart, orders, admin dashboard) call this at the top of
/// each handler: `let user = auth::require(&req, &db, Capability::UseCart).await?;`
pub async fn require(req: &Request, db: &D1Database, cap: Capability) -> ApiResult<UserView> {
    let user = current_user(req, db).await?.ok_or(ApiErr::Unauthorized)?;
    if user.role.can(cap) {
        Ok(user)
    } else {
        Err(ApiErr::Forbidden)
    }
}
