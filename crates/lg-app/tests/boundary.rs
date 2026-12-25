//! What the core and the interface say to each other. The tests of the interface read the same files, so a change of a
//! shape on one side fails on the other.

use lg_app::{App, Change, Dossier};
use serde_json::Value;

const VIEW: &str = include_str!("../../../fixtures/boundary/profile-view.json");
const CHANGES: &str = include_str!("../../../fixtures/boundary/changes.json");

#[tokio::test]
async fn the_interface_gets_the_profile_in_the_shape_that_it_knows() {
    let expected: Value = serde_json::from_str(VIEW).expect("a view");
    let dossier: Dossier = serde_json::from_value(expected["dossier"].clone()).expect("a dossier");
    let app = App::sample(&dossier, None).await.expect("an app");
    let view = serde_json::to_value(app.profile().await).expect("a view");
    assert_eq!(view, expected);
}

#[test]
fn the_interface_can_ask_for_every_change() {
    let expected: Value = serde_json::from_str(CHANGES).expect("a list");
    let changes: Vec<Change> = serde_json::from_str(CHANGES).expect("the changes");
    assert_eq!(serde_json::to_value(&changes).expect("a list"), expected);
}
