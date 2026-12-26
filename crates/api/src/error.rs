use distributor_shared::dto::ApiError;
use worker::{console_error, Response};

#[derive(Debug)]
pub enum ApiErr {
    BadRequest(String),
    Unauthorized,
    InvalidCredentials,
    Forbidden,
    NotFound,
    Conflict(String),
    TooManyAttempts,
    Internal(String),
}

impl From<worker::Error> for ApiErr {
    fn from(e: worker::Error) -> Self {
        ApiErr::Internal(e.to_string())
    }
}

impl ApiErr {
    pub fn into_response(self) -> Response {
        let (status, message) = match self {
            ApiErr::BadRequest(m) => (400, m),
            ApiErr::Unauthorized => (401, "Authentication required".to_owned()),
            ApiErr::InvalidCredentials => (401, "Invalid username or password".to_owned()),
            ApiErr::Forbidden => (403, "You do not have permission to do that".to_owned()),
            ApiErr::NotFound => (404, "Not found".to_owned()),
            ApiErr::Conflict(m) => (409, m),
            ApiErr::TooManyAttempts => (429, "Too many failed sign-in attempts. Try again in 15 minutes.".to_owned()),
            ApiErr::Internal(detail) => {
                // Details go to the logs, never to the client.
                console_error!("internal error: {detail}");
                (500, "Internal server error".to_owned())
            }
        };
        let mut resp = Response::from_json(&ApiError { error: message })
            .map(|r| r.with_status(status))
            .unwrap_or_else(|_| Response::error("error", status).expect("static error response"));
        let _ = resp.headers_mut().set("Cache-Control", "no-store");
        resp
    }
}

pub type ApiResult<T> = Result<T, ApiErr>;
