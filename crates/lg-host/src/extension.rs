//! Which extension belongs to this app. A browser makes the identifier of an extension from its public key, so the key
//! in the manifest keeps it the same on every computer. Nobody has the private keys: they only served to make these.

/// One extension, as a browser knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extension {
    /// The identifier that the browser makes from the key.
    pub id: &'static str,
    /// The public key, for the manifest.
    pub key: &'static str,
    /// Name of the program, as the extension asks for it.
    pub host: &'static str,
}

impl Extension {
    /// Who the browser says that asks.
    #[must_use]
    pub fn origin(&self) -> String {
        format!("chrome-extension://{}/", self.id)
    }
}

/// The extension of the app that people install.
pub const RELEASE: Extension = Extension {
    id: "hielopmahgdlfagipdpkackfmadioiim",
    key: "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEArBdNBvcCR9CdrBxjHbL/AYduSZdl3Ze8QFnFIC40uthjD6OpptDOZGfz8g+/Ycft1aPh8TYm9wA4HPVIm9ohb/B7d0vdZrd/eaUY2db/3iNV43vF+YQdq/DE/dpTOwz44BrqSUadhWDTcte1Z0NxBR2oqDejmVaCytcply6DHrdPE77/CZgduUTLeB0CRwEIFRBUPW0dB8ZbgfhfTcU9wuh3WThXJYbX/0ocVMcXr7Q1d9b2bFADlx63yT1dkj//ExGJ3Az5rHFGct+Qh4Wc4SWkJdo+ijF31UQjMGPRrg1y7UxrZ3bV1JMbX1fjn44wLpTq9qPJINtzkkgpcOmehwIDAQAB",
    host: "org.opengrimoire.labor",
};

/// The extension of the app in development. Both can be in one browser.
pub const DEVELOPMENT: Extension = Extension {
    id: "ealnlpemfgclpecmdibgicdjbhmlinlg",
    key: "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAsriavD0LuZ18/0ujIRWeiSQw8PpyiZ96Ool5Jbgkp9YlJNxxW2k1tC0VVj+nUvKzZPmFZKyz5SD/hxyESpmPfCoJN8dFRQp/uDL6BIJBtVVPeZQcrEqmyll1nQVgrI14taKlJx/NJGV1/pnglI339NESWojBho/s8tQJsXQEVJSFd/sgAEeR1gNdRIBvI3wZoYs3g9GnijDSMRtDDwB9NVLodPbdJyMoV3ymhtilXzSoUwnCHzcltkNkYVpUpmqNEv+pyub5MRbLJjSsCvV3D51xqxqdhcfuXlXQc8cCh3fEqRREyg1ShrsPmblCZwctuxSH20tns1igkrapP4en/QIDAQAB",
    host: "org.opengrimoire.labor.dev",
};

/// The extension of this build.
pub const EXTENSION: Extension = if cfg!(debug_assertions) {
    DEVELOPMENT
} else {
    RELEASE
};

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::prelude::BASE64_STANDARD;
    use sha2::{Digest, Sha256};

    use super::*;

    #[test]
    fn the_browser_makes_these_identifiers_from_the_keys() {
        for extension in [RELEASE, DEVELOPMENT] {
            let key = BASE64_STANDARD.decode(extension.key).expect("a key");
            let id: String = Sha256::digest(key)[..16]
                .iter()
                .flat_map(|byte| [byte >> 4, byte & 15])
                .map(|half| char::from(b'a' + half))
                .collect();
            assert_eq!(id, extension.id);
        }
    }
}
