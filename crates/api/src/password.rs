use distributor_shared::credentials::{
    constant_time_eq, PasswordRecord, ITERATIONS, KEY_LEN, SALT_LEN,
};
use worker::{Error, Result};

use crate::webcrypto::{pbkdf2_sha256, random_bytes};

fn js_err(e: wasm_bindgen::JsValue) -> Error {
    Error::RustError(format!("web crypto: {e:?}"))
}

/// Hashes a new password with a fresh random salt.
pub async fn hash(password: &str) -> Result<String> {
    let salt = random_bytes(SALT_LEN).map_err(js_err)?;
    let key = pbkdf2_sha256(password.as_bytes(), &salt, ITERATIONS, KEY_LEN)
        .await
        .map_err(js_err)?;
    Ok(PasswordRecord { iterations: ITERATIONS, salt, key }.encode())
}

/// Checks a password against a stored record.
///
/// When there is no usable record (unknown user, disabled placeholder hash)
/// a dummy derivation still runs, so response time does not reveal whether a
/// username exists.
pub async fn verify(password: &str, stored: Option<&str>) -> Result<bool> {
    match stored.and_then(PasswordRecord::parse) {
        Some(rec) => {
            let derived = pbkdf2_sha256(password.as_bytes(), &rec.salt, rec.iterations, rec.key.len())
                .await
                .map_err(js_err)?;
            Ok(constant_time_eq(&derived, &rec.key))
        }
        None => {
            let _ = pbkdf2_sha256(password.as_bytes(), &[0u8; SALT_LEN], ITERATIONS, KEY_LEN)
                .await
                .map_err(js_err)?;
            Ok(false)
        }
    }
}
