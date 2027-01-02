//! Input rules for account fields.

pub const USERNAME_MIN: usize = 3;
pub const USERNAME_MAX: usize = 32;
pub const PASSWORD_MIN: usize = 10;
/// Upper bound keeps PBKDF2 input and request size sane.
pub const PASSWORD_MAX: usize = 128;
pub const NAME_MAX: usize = 100;
pub const ADDRESS_MAX: usize = 300;
pub const PHONE_MAX: usize = 30;
/// A first check by the browser; `phone` has the final word.
pub const PHONE_PATTERN: &str = r" *\+?[0-9 .\(\)\-]{7,}";
pub const PHONE_HELP: &str = "Digits, spaces, dashes and an optional + at the start. At least 7 digits.";

/// Letters, digits, `.`, `_` and `-`. Existing seed usernames such as
/// `corp-buyer` must stay valid.
pub fn username(value: &str) -> Result<(), &'static str> {
    let len = value.chars().count();
    if !(USERNAME_MIN..=USERNAME_MAX).contains(&len) {
        return Err("Username must be 3 to 32 characters");
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("Username may only contain letters, digits, '.', '_' and '-'");
    }
    Ok(())
}

pub fn password(value: &str) -> Result<(), &'static str> {
    let len = value.chars().count();
    if len < PASSWORD_MIN {
        return Err("Password must be at least 10 characters");
    }
    if len > PASSWORD_MAX {
        return Err("Password must be at most 128 characters");
    }
    Ok(())
}

pub fn person_name(value: &str) -> Result<(), &'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("First and last name are required");
    }
    if trimmed.chars().count() > NAME_MAX {
        return Err("First and last name must be at most 100 characters each");
    }
    Ok(())
}

/// Optional: blank counts as not given.
pub fn address(value: &str) -> Result<(), &'static str> {
    if value.trim().chars().count() > ADDRESS_MAX {
        return Err("Address must be at most 300 characters");
    }
    Ok(())
}

/// Optional: blank counts as not given. Written the way people write phone
/// numbers in any country; only the number of digits is checked (7 to 15, the
/// longest international number).
pub fn phone(value: &str) -> Result<(), &'static str> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(());
    }
    let digits = value.chars().filter(char::is_ascii_digit).count();
    let allowed = value.chars().enumerate().all(|(i, c)| {
        c.is_ascii_digit() || matches!(c, ' ' | '-' | '.' | '(' | ')') || (c == '+' && i == 0)
    });
    if !allowed || !(7..=15).contains(&digits) || value.len() > PHONE_MAX {
        return Err("Enter a valid phone number, with 7 to 15 digits");
    }
    Ok(())
}

/// Optional: blank counts as not given. Otherwise a real `YYYY-MM-DD` date.
pub fn birthday(value: &str) -> Result<(), &'static str> {
    const ERROR: &str = "Birthday must be a valid date (YYYY-MM-DD)";
    let value = value.trim();
    if value.is_empty() {
        return Ok(());
    }
    let digits_and_dashes = value.len() == 10
        && value.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    if !digits_and_dashes {
        return Err(ERROR);
    }
    let number = |range: std::ops::Range<usize>| value[range].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0..4), number(5..7), number(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    if year < 1900 || day == 0 || day > days {
        return Err(ERROR);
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
    fn birthdays() {
        for ok in ["", "  ", "1992-09-30", "2000-02-29", "2024-02-29"] {
            assert!(birthday(ok).is_ok(), "{ok:?}");
        }
        for bad in ["1900-02-29", "2023-02-29", "1992-13-01", "1992-00-10", "1992-04-31", "1899-01-01", "30/09/1992", "1992-9-30", "1992-09-3é", "+992-09-30"] {
            assert!(birthday(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn phones() {
        for ok in ["", "  ", "555 0101", "+54 9 11 1234-5678", "(011) 4321.5678", " +1 202 555 0143 "] {
            assert!(phone(ok).is_ok(), "{ok:?}");
        }
        for bad in ["12345", "1234567890123456", "call me", "555-0101 ext 4", "55+5 0101", "555\n0101"] {
            assert!(phone(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn addresses() {
        assert!(address("22 Elm St").is_ok());
        assert!(address(&"x".repeat(301)).is_err());
    }

    #[test]
    fn names() {
        assert!(person_name("Ada").is_ok());
        assert!(person_name("   ").is_err());
        assert!(person_name(&"n".repeat(101)).is_err());
    }
}
