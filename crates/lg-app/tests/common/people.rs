//! The invented people.

use lg_core::profile::Profile;

/// Every invented person, in the order of their names.
pub fn people() -> Vec<Profile> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/people");
    let mut paths: Vec<_> = std::fs::read_dir(folder)
        .expect("the invented people")
        .map(|file| file.expect("a file").path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = std::fs::read(path).expect("a profile");
            serde_json::from_slice(&text).expect("a valid profile")
        })
        .collect()
}
