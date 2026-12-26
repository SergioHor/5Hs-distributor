//! Display formatting shared by every screen.

/// `123456` cents becomes `$1,234.56`.
pub fn price(cents: i64) -> String {
    let abs = cents.unsigned_abs();
    let whole = (abs / 100).to_string();
    let mut grouped = String::with_capacity(whole.len() + whole.len() / 3);
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}${grouped}.{:02}", abs % 100)
}

#[cfg(test)]
mod tests {
    use super::price;

    #[test]
    fn prices() {
        for (cents, text) in [
            (0, "$0.00"),
            (5, "$0.05"),
            (1999, "$19.99"),
            (100_000, "$1,000.00"),
            (123_456_789, "$1,234,567.89"),
            (-1999, "-$19.99"),
        ] {
            assert_eq!(price(cents), text);
        }
    }
}
