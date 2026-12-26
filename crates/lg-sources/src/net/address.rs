//! Which addresses the app may ask.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

use super::Refusal;

/// The longest address that is read.
const LONGEST: usize = 2_048;

/// Names that only mean something inside a computer or a home network.
const LOCAL_NAMES: [&str; 8] = [
    "localhost",
    "local",
    "localdomain",
    "internal",
    "intranet",
    "lan",
    "home",
    "home.arpa",
];

/// Services that give each company a name of its own. All its names have one clock.
const SHARED_SERVICES: [&str; 3] = ["recruitee.com", "jobs.personio.de", "jobs.personio.com"];

/// A site that forbids programs. Nothing is asked there.
struct ClosedSite {
    name: &'static str,
    /// The parts of a host that every country of the site has.
    hosts: &'static [&'static str],
}

const CLOSED_SITES: [ClosedSite; 4] = [
    ClosedSite {
        name: "LinkedIn",
        hosts: &["linkedin", "lnkd.in"],
    },
    ClosedSite {
        name: "OCC",
        hosts: &["occ.com.mx"],
    },
    ClosedSite {
        name: "Computrabajo",
        hosts: &["computrabajo"],
    },
    ClosedSite {
        name: "Indeed",
        hosts: &["indeed"],
    },
];

/// The name of the closed site of a host, if it is one.
fn closed_site(host: &str) -> Option<&'static str> {
    // The points at both sides keep a host whole: `notindeed.com` is another site.
    let host = format!(".{host}.");
    CLOSED_SITES
        .iter()
        .find(|site| {
            site.hosts
                .iter()
                .any(|part| host.contains(&format!(".{part}.")))
        })
        .map(|site| site.name)
}

/// An address of the open web that the app may ask. It is always `https`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Address(Url);

impl Address {
    /// Reads an address that a person or a site wrote.
    ///
    /// # Errors
    ///
    /// Fails when it is not an address of the open web, or when its site forbids programs.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let text = text.trim();
        if text.len() > LONGEST {
            return Err(Refusal::BadAddress);
        }
        Self::check(Url::parse(text).map_err(|_| Refusal::BadAddress)?)
    }

    /// Reads where a site sends the app, from the address that it asked.
    pub(super) fn follow(&self, target: &str) -> Result<Self, Refusal> {
        if target.len() > LONGEST {
            return Err(Refusal::BadAddress);
        }
        Self::check(self.0.join(target).map_err(|_| Refusal::BadAddress)?)
    }

    fn check(mut url: Url) -> Result<Self, Refusal> {
        match url.scheme() {
            "https" => {}
            "http" => url.set_scheme("https").map_err(|()| Refusal::BadAddress)?,
            _ => return Err(Refusal::BadAddress),
        }
        // A port or a name of a user in a link is the sign of a trick or of an inner service.
        if url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
            return Err(Refusal::BadAddress);
        }
        url.set_fragment(None);
        match url.host() {
            Some(Host::Domain(name)) => {
                let name = name.trim_end_matches('.');
                if let Some(site) = closed_site(name) {
                    return Err(Refusal::Closed { site });
                }
                let is_local = LOCAL_NAMES
                    .iter()
                    .any(|local| name == *local || name.ends_with(&format!(".{local}")));
                if is_local || !name.contains('.') {
                    return Err(Refusal::NotPublic);
                }
            }
            Some(Host::Ipv4(ip)) if !is_public(IpAddr::V4(ip)) => return Err(Refusal::NotPublic),
            Some(Host::Ipv6(ip)) if !is_public(IpAddr::V6(ip)) => return Err(Refusal::NotPublic),
            Some(_) => {}
            None => return Err(Refusal::BadAddress),
        }
        Ok(Self(url))
    }

    /// Whether this is the first page of a site, and not one inside it.
    #[must_use]
    pub fn is_first_page(&self) -> bool {
        self.0.path() == "/" && self.0.query().is_none()
    }

    /// The address as a text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The address in its parts.
    #[must_use]
    pub const fn url(&self) -> &Url {
        &self.0
    }

    /// Who answers this address. All the companies of one service share its clock.
    pub(super) fn service(&self) -> String {
        let host = self.0.host_str().unwrap_or_default().trim_end_matches('.');
        SHARED_SERVICES
            .iter()
            .find(|service| host.ends_with(&format!(".{service}")))
            .map_or_else(|| host.to_owned(), |service| (*service).to_owned())
    }
}

impl fmt::Debug for Address {
    /// The part after the question mark can be personal, so it is never written in a message.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Address({})", self.0.host_str().unwrap_or_default())
    }
}

/// Whether a number is of the open web, and not of this computer, its network or a reserved range.
pub(super) fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let is_reserved = matches!(
        (a, b, c),
        (0 | 10 | 127 | 224.., _, _)
            | (100, 64..=127, _)
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (192, 168, _)
            | (198, 18 | 19, _)
            | (198, 51, 100)
            | (203, 0, 113)
    );
    !is_reserved
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let parts = ip.segments();
    let inner = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        is_public_v4(Ipv4Addr::new(a, b, c, d))
    };
    match parts {
        // An old number inside a new one, in its three forms.
        [0, 0, 0, 0, 0, 0xffff, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
            inner(high, low)
        }
        [0x2002, high, low, ..] => inner(high, low),
        // Tunnels, tests and documents.
        [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x3fff, 0..=0xfff, ..] => false,
        // Only this part is given to the open web today.
        [first, ..] => (0x2000..0x4000).contains(&first),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(text: &str) -> Option<Refusal> {
        Address::read(text).err()
    }

    #[test]
    fn an_address_of_the_open_web_is_read_as_https() {
        let read = |text| Address::read(text).map(|one| one.as_str().to_owned());
        assert_eq!(
            read(" http://jobs.example.com/a?b=c#d "),
            Ok("https://jobs.example.com/a?b=c".to_owned())
        );
        assert_eq!(
            read("https://93.184.215.14/"),
            Ok("https://93.184.215.14/".to_owned())
        );
    }

    #[test]
    fn an_address_of_the_computer_or_its_network_is_refused() {
        for text in [
            "https://localhost/",
            "https://printer/",
            "https://router.local/",
            "https://nas.home.arpa./",
            "https://127.0.0.1/",
            "https://2130706433/",
            "https://0x7f.1/",
            "https://10.1.2.3/",
            "https://100.100.0.1/",
            "https://169.254.169.254/latest/meta-data/",
            "https://172.16.0.1/",
            "https://192.168.1.1/",
            "https://[::1]/",
            "https://[::]/",
            "https://[fe80::1]/",
            "https://[fd00::1]/",
            "https://[::ffff:192.168.1.1]/",
            "https://[::ffff:7f00:1]/",
            "https://[64:ff9b::10.0.0.1]/",
            "https://[2002:c0a8:101::1]/",
        ] {
            assert_eq!(refusal(text), Some(Refusal::NotPublic), "{text}");
        }
    }

    #[test]
    fn an_address_with_a_trick_is_refused() {
        for text in [
            "",
            "jobs.example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "ftp://example.com/",
            "https://example.com:8443/",
            "https://person@example.com/",
            "https://person:word@example.com/",
        ] {
            assert_eq!(refusal(text), Some(Refusal::BadAddress), "{text}");
        }
        let long = format!("https://example.com/{}", "a".repeat(LONGEST));
        assert_eq!(refusal(&long), Some(Refusal::BadAddress));
    }

    #[test]
    fn a_site_that_forbids_programs_is_refused_in_every_country() {
        for (text, site) in [
            ("https://www.linkedin.com/jobs/view/1", "LinkedIn"),
            ("https://mx.linkedin.com/jobs/view/1", "LinkedIn"),
            ("https://lnkd.in/abc", "LinkedIn"),
            ("https://www.occ.com.mx/empleo/1", "OCC"),
            ("https://mx.computrabajo.com/1", "Computrabajo"),
            ("https://mx.indeed.com/viewjob?jk=1", "Indeed"),
            ("https://INDEED.com./viewjob", "Indeed"),
        ] {
            assert_eq!(refusal(text), Some(Refusal::Closed { site }), "{text}");
        }
        assert_eq!(refusal("https://notindeed.com/"), None);
    }

    #[test]
    fn the_app_closes_the_same_sites_as_the_extension() {
        #[derive(serde::Deserialize)]
        struct Case {
            host: String,
            site: Option<String>,
        }
        let cases: Vec<Case> = serde_json::from_str(include_str!(
            "../../../../fixtures/boundary/closed-sites.json"
        ))
        .expect("the cases");
        for case in cases {
            assert_eq!(
                closed_site(&case.host),
                case.site.as_deref(),
                "{}",
                case.host
            );
        }
    }

    #[test]
    fn the_companies_of_one_service_share_its_clock() {
        let service = |text| Address::read(text).map(|one| one.service());
        assert_eq!(
            service("https://one.recruitee.com/api/offers/"),
            service("https://two.recruitee.com/api/offers/")
        );
        assert_ne!(
            service("https://one.example.com/"),
            service("https://two.example.com/")
        );
    }

    #[test]
    fn a_message_never_has_the_whole_address() {
        let address = Address::read("https://jobs.example.com/apply?email=ana@example.com");
        assert_eq!(format!("{address:?}"), "Ok(Address(jobs.example.com))");
    }
}
