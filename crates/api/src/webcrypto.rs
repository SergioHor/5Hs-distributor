//! Thin async wrappers over the Workers Web Crypto API.
//!
//! PBKDF2 runs inside the runtime's native crypto, which is far cheaper in
//! CPU time than a PBKDF2 or Argon2 implementation compiled to WebAssembly.

use js_sys::futures::JsFuture;
use js_sys::{Array, ArrayBuffer, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CryptoKey, SubtleCrypto, WorkerGlobalScope};

use distributor_shared::credentials::hex_encode;

fn crypto() -> Result<web_sys::Crypto, JsValue> {
    js_sys::global().unchecked_into::<WorkerGlobalScope>().crypto()
}

fn subtle() -> Result<SubtleCrypto, JsValue> {
    Ok(crypto()?.subtle())
}

pub fn random_bytes(len: usize) -> Result<Vec<u8>, JsValue> {
    let mut buf = vec![0u8; len];
    crypto()?.get_random_values_with_u8_array(&mut buf)?;
    Ok(buf)
}

pub async fn sha256_hex(input: &str) -> Result<String, JsValue> {
    let mut data = input.as_bytes().to_vec();
    let promise = subtle()?.digest_with_str_and_u8_array("SHA-256", &mut data)?;
    let buffer: ArrayBuffer = JsFuture::from(promise).await?.unchecked_into();
    Ok(hex_encode(&Uint8Array::new(&buffer).to_vec()))
}

pub async fn pbkdf2_sha256(
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    key_len: usize,
) -> Result<Vec<u8>, JsValue> {
    let subtle = subtle()?;
    let usages = Array::of1(&JsValue::from_str("deriveBits"));
    let raw = Uint8Array::from(password);
    let key: CryptoKey = JsFuture::from(subtle.import_key_with_str(
        "raw",
        raw.unchecked_ref::<Object>(),
        "PBKDF2",
        false,
        &usages,
    )?)
    .await?
    .unchecked_into();

    let params = Object::new();
    Reflect::set(&params, &"name".into(), &"PBKDF2".into())?;
    Reflect::set(&params, &"hash".into(), &"SHA-256".into())?;
    Reflect::set(&params, &"salt".into(), &Uint8Array::from(salt).into())?;
    Reflect::set(&params, &"iterations".into(), &JsValue::from_f64(iterations as f64))?;

    let bits: ArrayBuffer =
        JsFuture::from(subtle.derive_bits_with_object(&params, &key, (key_len * 8) as u32)?)
            .await?
            .unchecked_into();
    Ok(Uint8Array::new(&bits).to_vec())
}
