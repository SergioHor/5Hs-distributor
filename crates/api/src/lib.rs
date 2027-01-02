//! Cloudflare Worker entry point: routing and cross-cutting request checks.

mod admin_orders;
mod auth;
mod cart;
mod catalog;
mod db;
mod error;
mod handlers;
mod images;
mod orders;
mod password;
mod reorder;
mod webcrypto;

use error::{ApiErr, ApiResult};
use worker::{event, Context, Env, Method, Request, Response, Url};

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> worker::Result<Response> {
    Ok(match route(req, env).await {
        Ok(resp) => resp,
        Err(err) => err.into_response(),
    })
}


/// CSRF defence in depth (the session cookie is also `SameSite=Strict`):
/// a state-changing request that carries an `Origin` must come from our own origin.
fn same_origin(req: &Request, url: &Url) -> bool {
    match req.headers().get("Origin") {
        Ok(Some(origin)) => origin == url.origin().ascii_serialization(),
        Ok(None) => true,
        Err(_) => false,
    }
}

async fn route(req: Request, env: Env) -> ApiResult<Response> {
    let url = req.url()?;
    let method = req.method();
    if !matches!(method, Method::Get | Method::Head | Method::Options) && !same_origin(&req, &url) {
        return Err(ApiErr::Forbidden);
    }

    let secure = url.scheme() == "https";
    let path = url.path().trim_matches('/').to_owned();
    if let (Method::Get, Some(key)) = (&method, path.strip_prefix("images/")) {
        return images::get(&env, key).await;
    }
    let db = env.d1("DB")?;
    let segments: Vec<&str> = path.split('/').collect();

    match (method, segments.as_slice()) {
        (Method::Post, ["api", "auth", "login"]) => handlers::login(req, &db, secure).await,
        (Method::Post, ["api", "auth", "register"]) => handlers::register(req, &db, secure).await,
        (Method::Post, ["api", "auth", "logout"]) => handlers::logout(req, &db, secure).await,
        (Method::Get, ["api", "auth", "me"]) => handlers::me(req, &db).await,
        (Method::Put, ["api", "auth", "me"]) => handlers::update_me(req, &db).await,

        (Method::Get, ["api", "catalog", "items"]) => catalog::list_items(req, &db, &url).await,
        (Method::Get, ["api", "catalog", "items", id]) => catalog::get_item(req, &db, id).await,
        (Method::Get, ["api", "catalog", "categories"]) => catalog::list_categories(&db).await,

        (Method::Get, ["api", "cart"]) => cart::get(req, &db).await,
        (Method::Delete, ["api", "cart"]) => cart::clear(req, &db).await,
        (Method::Post, ["api", "cart", "items", id]) => cart::change(req, &db, id, cart::Change::Add).await,
        (Method::Put, ["api", "cart", "items", id]) => cart::change(req, &db, id, cart::Change::Set).await,
        (Method::Delete, ["api", "cart", "items", id]) => cart::remove(req, &db, id).await,

        (Method::Post, ["api", "orders"]) => orders::place(req, &db).await,
        (Method::Get, ["api", "orders"]) => orders::list(req, &db).await,
        (Method::Post, ["api", "orders", id, "cancel"]) => orders::cancel(req, &db, id).await,
        (Method::Post, ["api", "orders", id, "reorder"]) => reorder::reorder(req, &db, id).await,
        (Method::Get, ["api", "orders", id]) => orders::get(req, &db, id).await,

        (Method::Get, ["api", "admin", "orders"]) => admin_orders::list(req, &db, &url).await,
        (Method::Get, ["api", "admin", "orders", id]) => admin_orders::get(req, &db, id).await,
        (Method::Post, ["api", "admin", "orders", id, "status"]) => admin_orders::change_status(req, &db, id).await,
        (Method::Post, ["api", "admin", "orders", id, "cancel"]) => admin_orders::cancel(req, &db, id).await,

        (Method::Get, ["api", "admin", "users"]) => handlers::admin_list_users(req, &db).await,
        (Method::Post, ["api", "admin", "users"]) => handlers::admin_create_user(req, &db).await,
        (Method::Patch, ["api", "admin", "users", id]) => handlers::admin_update_user(req, &db, id).await,

        _ => Err(ApiErr::NotFound),
    }
}
