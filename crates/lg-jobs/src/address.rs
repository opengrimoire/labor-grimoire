//! Where a person applies: a page or an email address. A posting is a hostile text, so only addresses of these two kinds
//! exist, and the app shows a whole one before it opens it.

use url::{Host, Url};

/// The most bytes of an address.
const LONGEST: usize = 2_000;
/// The most addresses that a posting offers.
const MOST: usize = 5;
/// The start of an email address that a program can open.
const EMAIL: &str = "mailto:";
/// The end of a sentence or of a quote, which is not a part of an address.
const AROUND: &[char] = &[
    '.', ',', ';', ':', '!', '?', '(', ')', '[', ']', '{', '}', '<', '>', '"', '\'', '*', '_', '“',
    '”', '‘', '’', '«', '»', '¿', '¡',
];

/// The address in the only form that the app stores and opens, or nothing when it is not a page or an email address.
/// "example.com/jobs" is a page, and "jobs@example.com" is an email address.
#[must_use]
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() > LONGEST || text.contains(|sign: char| sign.is_whitespace() || sign.is_control())
    {
        return None;
    }
    let found = if let Some(email) = text.strip_prefix(EMAIL) {
        email_address(email)
    } else if text.contains("://") {
        page(text)
    } else if text.contains('/') || !text.contains('@') {
        page(&format!("https://{text}"))
    } else {
        email_address(text)
    }?;
    (found.len() <= LONGEST).then_some(found)
}

/// The addresses in a posting, in the order of its text.
#[must_use]
pub fn addresses(posting: &str) -> Vec<String> {
    let mut found = Vec::new();
    for word in posting.split_whitespace() {
        let is_page = ["https://", "http://", "www."]
            .iter()
            .any(|start| word.contains(start));
        let next = if is_page {
            // Something can stand before it, as in "(https://".
            let start = word.find("http").or_else(|| word.find("www."));
            start.and_then(|start| address(word[start..].trim_end_matches(AROUND)))
        } else if word.contains('@') {
            email_in(word).and_then(email_address)
        } else {
            None
        };
        if let Some(next) = next
            && !found.contains(&next)
        {
            found.push(next);
        }
        if found.len() == MOST {
            break;
        }
    }
    found
}

/// A page that everybody can open. An address with a user in it looks like another site, so it is refused, and so is one
/// without a name, because no employer has it.
fn page(text: &str) -> Option<String> {
    let url = Url::parse(text).ok()?;
    let is_web = matches!(url.scheme(), "http" | "https");
    let has_user = !url.username().is_empty() || url.password().is_some();
    let has_name = matches!(url.host(), Some(Host::Domain(name)) if is_domain(name));
    (is_web && !has_user && has_name).then(|| url.to_string())
}

/// Only the address itself. What can follow it, such as a copy to somebody else, never gets to the mail program.
fn email_address(text: &str) -> Option<String> {
    let (name, domain) = text.split_once('@')?;
    let is_name = !name.is_empty()
        && !name.starts_with(['.', '-'])
        && !name.ends_with('.')
        && name.chars().all(is_email_sign);
    (is_name && is_domain(domain)).then(|| format!("{EMAIL}{name}@{}", domain.to_lowercase()))
}

fn is_email_sign(sign: char) -> bool {
    sign.is_ascii_alphanumeric() || matches!(sign, '.' | '_' | '-' | '+')
}

/// The part of a word such as "Correo:jobs@example.com." that can be an email address.
fn email_in(word: &str) -> Option<&str> {
    let at = word.find('@')?;
    let before = word[..at].trim_end_matches(is_email_sign).len();
    let after = word[at + 1..].trim_start_matches(is_email_sign);
    Some(word[before..word.len() - after.len()].trim_matches(AROUND))
}

fn is_domain(text: &str) -> bool {
    let is_part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part
                .chars()
                .all(|sign| sign.is_ascii_alphanumeric() || sign == '-')
    };
    let parts: Vec<&str> = text.split('.').collect();
    let has_end = parts
        .last()
        .is_some_and(|end| end.len() > 1 && !end.chars().all(|sign| sign.is_ascii_digit()));
    parts.len() > 1 && has_end && parts.into_iter().all(is_part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_a_page_or_an_email_address() {
        for (text, expected) in [
            (
                " https://jobs.example.com/42 ",
                "https://jobs.example.com/42",
            ),
            (
                "example.com/jobs?id=4#form",
                "https://example.com/jobs?id=4#form",
            ),
            ("HTTP://Example.com", "http://example.com/"),
            // The real name of a domain with other letters is shown, so it cannot look like another one.
            ("https://ехample.com/a", "https://xn--ample-ywe6i.com/a"),
            ("example.com/@team", "https://example.com/@team"),
            ("Jobs+mx@Example.com", "mailto:Jobs+mx@example.com"),
            ("mailto:jobs@example.com", "mailto:jobs@example.com"),
        ] {
            assert_eq!(address(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn nothing_else_is_an_address() {
        for text in [
            "",
            "Puebla",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,hi",
            "ftp://example.com/cv",
            "https://user:word@example.com/",
            "https://example.com@evil.example/",
            "https://127.0.0.1/",
            "http://[::1]/",
            "http://localhost:3000/",
            "https://example.com/a b",
            "https://example.com/a\n--flag",
            "--flag",
            "@example",
            "jobs@example",
            "jobs@example.com?bcc=other@example.com",
            "mailto:jobs@example.com?attach=/etc/passwd",
            "a@b@example.com",
        ] {
            assert_eq!(address(text), None, "{text}");
        }
        assert_eq!(
            address(&format!("https://example.com/{}", "a".repeat(LONGEST))),
            None
        );
    }

    #[test]
    fn a_posting_offers_its_addresses_once() {
        let posting = "Envía tu CV a Correo:rh@tienda.example.mx. o rh@tienda.example.mx\n\
            Más en (https://tienda.example.mx/empleo/cajera), www.tienda.example.mx y @tienda.\n\
            Pago: 9,000 a 10,000. javascript:alert(1)";
        assert_eq!(
            addresses(posting),
            [
                "mailto:rh@tienda.example.mx",
                "https://tienda.example.mx/empleo/cajera",
                "https://www.tienda.example.mx/",
            ]
        );
        let many: Vec<String> = (0..20)
            .map(|number| format!("a{number}@example.com"))
            .collect();
        assert_eq!(addresses(&many.join(" ")).len(), MOST);
    }
}
