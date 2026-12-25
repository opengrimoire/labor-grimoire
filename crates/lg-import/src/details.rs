//! What an email, a phone and a link look like in a file.

pub(crate) fn is_email(text: &str) -> bool {
    let Some((name, host)) = text.split_once('@') else {
        return false;
    };
    !name.is_empty()
        && host.contains('.')
        && !text.contains(char::is_whitespace)
        && host
            .chars()
            .all(|letter| letter.is_alphanumeric() || matches!(letter, '.' | '-'))
}

pub(crate) fn is_phone(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    (7..=15).contains(&digits)
        && text.chars().all(|sign| {
            sign.is_ascii_digit() || matches!(sign, '+' | '(' | ')' | '-' | '.' | ' ' | '\u{a0}')
        })
}

pub(crate) fn is_link(text: &str) -> bool {
    let address = text
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host = address.split('/').next().unwrap_or_default();
    !text.contains(char::is_whitespace)
        && !text.contains('@')
        && host.split('.').count() >= 2
        && host.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|letter| letter.is_alphanumeric() || letter == '-')
        })
        && host
            .rsplit('.')
            .next()
            .is_some_and(|end| end.len() >= 2 && end.chars().all(char::is_alphabetic))
}

/// Whether the whole text is one contact detail. Two dates such as "2013 - 2017" have as many digits as a phone.
pub(crate) fn is_detail(text: &str) -> bool {
    is_email(text)
        || is_link(text)
        || (is_phone(text) && text.chars().filter(char::is_ascii_digit).count() >= 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_detail_is_the_whole_text() {
        assert!(is_detail("ines.robledo@example.com"));
        assert!(is_detail("+52 55 5550 0118"));
        assert!(is_detail("linkedin.com/in/ines-robledo"));
        assert!(!is_detail("2013 - 2017"));
        assert!(!is_detail("Write to ines.robledo@example.com"));
        assert!(!is_detail("Hotel Mirador"));
    }
}
