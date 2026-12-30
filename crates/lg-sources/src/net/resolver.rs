//! Finds the numbers of a name, and gives only those of the open web.
//!
//! The connection uses exactly these numbers. A name that changes its number after a check gains nothing.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use super::address::is_public;

/// A name leads only to this computer, its network or a reserved range.
#[derive(Debug)]
pub(super) struct NoPublicAddress;

impl fmt::Display for NoPublicAddress {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("the name has no address on the open web")
    }
}

impl std::error::Error for NoPublicAddress {}

/// Gives the numbers of a name that are of the open web.
#[derive(Clone)]
pub(super) struct PublicOnly {
    is_allowed: fn(IpAddr) -> bool,
    /// The numbers of the names of a test. The system is not asked then.
    names: Option<Arc<[(&'static str, SocketAddr)]>>,
}

impl PublicOnly {
    /// Asks the system for the numbers.
    pub(super) const fn system() -> Self {
        Self {
            is_allowed: is_public,
            names: None,
        }
    }

    /// Knows only these names, and also allows this computer.
    #[cfg(test)]
    pub(super) fn only(names: &[(&'static str, SocketAddr)]) -> Self {
        Self {
            is_allowed: |ip| is_public(ip) || ip.is_loopback(),
            names: Some(names.into()),
        }
    }
}

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        let Self { is_allowed, names } = self.clone();
        Box::pin(async move {
            let found: Vec<SocketAddr> = match names {
                Some(names) => names
                    .iter()
                    .filter(|(known, _)| *known == name.as_str())
                    .map(|(_, number)| *number)
                    .collect(),
                None => tokio::net::lookup_host((name.as_str(), 0)).await?.collect(),
            };
            let is_known = !found.is_empty();
            let allowed: Vec<SocketAddr> = found
                .into_iter()
                .filter(|number| is_allowed(number.ip()))
                .collect();
            if is_known && allowed.is_empty() {
                return Err(NoPublicAddress.into());
            }
            Ok(Box::new(allowed.into_iter()) as Addrs)
        })
    }
}
