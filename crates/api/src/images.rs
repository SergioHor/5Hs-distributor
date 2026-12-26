//! Product photos, served from object storage by their `items.image_key`.

use worker::{Env, Response};

use crate::error::{ApiErr, ApiResult};

/// `None` for anything that is not a supported photo format.
fn content_type_for(key: &str) -> Option<&'static str> {
    let extension = key.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match extension.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "gif" => "image/gif",
        _ => return None,
    })
}

pub async fn get(env: &Env, encoded_key: &str) -> ApiResult<Response> {
    let key = js_sys::decode_uri_component(encoded_key)
        .map(String::from)
        .map_err(|_| ApiErr::NotFound)?;
    // The type comes from the extension, never from what the uploader claimed.
    let content_type = content_type_for(&key).ok_or(ApiErr::NotFound)?;
    let object = env.bucket("IMAGES")?.get(&key).execute().await?.ok_or(ApiErr::NotFound)?;
    let etag = object.http_etag();
    let body = object.body().ok_or(ApiErr::NotFound)?.response_body()?;

    let mut resp = Response::from_body(body)?;
    let headers = resp.headers_mut();
    headers.set("Content-Type", content_type)?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("Cache-Control", "public, max-age=3600")?;
    headers.set("ETag", &etag)?;
    Ok(resp)
}
