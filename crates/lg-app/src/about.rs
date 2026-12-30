//! What the app is, and which sites it can ask, so the person sees them before anything leaves the device.

use lg_sources::net::Address;
use lg_sources::systems::{himalayas, hosts};
use serde::Serialize;

use crate::App;

/// The version and the hosts of the parts that need the network. The model server is not here, because the person chose
/// it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct About {
    /// The version of the app.
    pub version: String,
    /// Where the source code of the app is.
    pub code: String,
    /// The hosts that give the open jobs of the companies that the person follows.
    pub companies: Vec<String>,
    /// The hosts that answer the search of remote jobs.
    pub search: Vec<String>,
}

impl App {
    /// What this version is and can ask. It asks no host now.
    #[must_use]
    pub fn about(&self) -> About {
        let search = Address::read(himalayas::HOME).ok();
        let search = search.and_then(|home| home.url().host_str().map(str::to_owned));
        About {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            code: env!("CARGO_PKG_REPOSITORY").to_owned(),
            companies: hosts(),
            search: search.into_iter().collect(),
        }
    }
}
