//! Draws the CV for a job in each design, to look at it.
//! `cargo run -p lg-app --example draw_cv -- <posting.txt> <person.json> <folder>`

use std::error::Error;
use std::fs;
use std::path::Path;

use lg_app::{App, Design, Dossier, Setting};
use lg_document::image;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let mut next = || arguments.next().ok_or("an argument is missing");
    let posting = fs::read_to_string(next()?)?;
    let dossier = Dossier {
        profile: serde_json::from_slice(&fs::read(next()?)?)?,
        ..Dossier::default()
    };
    let folder = next()?;
    let app = App::sample(&dossier, None).await?;
    let id = app.add_job(&posting).await?.view.row.id;
    for design in Design::ALL {
        app.save_setting(Setting::Design(design)).await?;
        let cv = app.cv(&id).await?;
        for (number, page) in image::draw(&cv.document)?.iter().enumerate() {
            let name = format!("{}-{design:?}-{number}.svg", dossier.profile.id);
            fs::write(Path::new(&folder).join(name.to_lowercase()), &page.svg)?;
        }
    }
    Ok(())
}
