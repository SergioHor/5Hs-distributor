//! Input rules for account fields.

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 32;
pub const PASSWORD_MIN: usize = 10;
/// Upper bound keeps PBKDF2 input and request size sane.
pub const PASSWORD_MAX: usize = 128;
pub const NAME_MAX: usize = 100;

/// Letters, digits, `.`, `_` and `-`. Existing seed usernames such as
/// `corp-buyer` must stay valid.
pub fn username(value: &str) -> Result<(), &'static str> {
    let len = value.chars().count();
    if !(USERNAME_MIN..=USERNAME_MAX).contains(&len) {
        return Err("username must be 3 to 32 characters");
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("username may only contain letters, digits, '.', '_' and '-'");
    }
    Ok(())
}

pub fn password(value: &str) -> Result<(), &'static str> {
    let len = value.chars().count();
    if len < PASSWORD_MIN {
        return Err("password must be at least 10 characters");
    }
    if len > PASSWORD_MAX {
        return Err("password must be at most 128 characters");
    }
    Ok(())
}

pub fn person_name(value: &str) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("name must not be empty");
    }
    if trimmed.chars().count() > NAME_MAX {
        return Err("name is too long");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames() {
        assert!(username("corp-buyer").is_ok());
        assert!(username("a.b_c-9").is_ok());
        assert!(username("ab").is_err());
        assert!(username(&"x".repeat(33)).is_err());
        assert!(username("has space").is_err());
        assert!(username("emoji😀name").is_err());
    }

    #[test]
    fn passwords() {
        assert!(password("short").is_err());
        assert!(password("exactly-10").is_ok());
        assert!(password(&"p".repeat(129)).is_err());
    }

    #[test]
    fn names() {
        assert!(person_name("Ada").is_ok());
        assert!(person_name("   ").is_err());
        assert!(person_name(&"n".repeat(101)).is_err());
    }
}
