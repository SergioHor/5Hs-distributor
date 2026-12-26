//! Session cookie building and parsing.

pub const SESSION_COOKIE: &str = "session";
pub const SESSION_TTL_SECS: u64 = 60 * 60 * 24 * 7; // 7 days

/// `secure` should be true everywhere except plain-http local development.
pub fn session_set(token: &str, secure: bool) -> String {
    format!(
        "{SESSION_COOKIE}={token}; Path=/; Max-Age={SESSION_TTL_SECS}; HttpOnly; SameSite=Strict{}",
        if secure { "; Secure" } else { "" }
    )
}

pub fn session_clear(secure: bool) -> String {
    format!(
        "{SESSION_COOKIE}=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict{}",
        if secure { "; Secure" } else { "" }
    )
}

/// Extracts the session token from a `Cookie:` request header.
pub fn session_from_header(header: &str) -> Option<&str> {
    header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == SESSION_COOKIE)
        .map(|(_, value)| value)
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_cookie_flags() {
        let c = session_set("tok", true);
        assert!(c.starts_with("session=tok;"));
        for flag in ["HttpOnly", "SameSite=Strict", "Secure", "Path=/"] {
            assert!(c.contains(flag), "{flag}");
        }
        assert!(!session_set("tok", false).contains("Secure"));
    }

    #[test]
    fn clear_cookie_expires_immediately() {
        assert!(session_clear(true).contains("Max-Age=0"));
    }

    #[test]
    fn parses_header() {
        assert_eq!(session_from_header("a=1; session=abc; b=2"), Some("abc"));
        assert_eq!(session_from_header("session=abc"), Some("abc"));
        assert_eq!(session_from_header("xsession=abc"), None);
        assert_eq!(session_from_header("session="), None);
        assert_eq!(session_from_header(""), None);
    }
}
