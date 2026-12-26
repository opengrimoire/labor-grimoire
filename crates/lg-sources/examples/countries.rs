//! Notes in which countries the companies of the list have open jobs, for `companies.tsv`. It asks a site at most once
//! in a second, so it takes hours. It goes on where it stopped, and it keeps no job. A tool by hand, never a test.
//! `cargo run --release -p lg-sources --example countries -- <start of the boards, such as smartrecruiters/> <file>`

use std::collections::{BTreeSet, HashSet};
use std::error::Error;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::time::Duration;
use std::{env, fs};

use jiff::Timestamp;
use lg_sources::companies;
use lg_sources::follow::{ListError, read_list};
use lg_sources::net::{Asker, Net, Refusal};
use lg_sources::systems::Board;

/// How often a company is asked when its site has a problem.
const TRIES: usize = 3;
/// The wait after a problem with the connection.
const WAIT: Duration = Duration::from_secs(60);

/// Writes the line of a company: its board, the codes of the countries, and how the reading ended.
async fn note(net: &Net, board: &Board, file: &mut File) -> Result<(), Box<dyn Error>> {
    for _ in 0..TRIES {
        match read_list(net, board, None, Asker::App).await {
            Ok(list) => {
                let list = list.unwrap_or_default();
                let countries: BTreeSet<&str> = list
                    .openings
                    .iter()
                    .flat_map(|opening| opening.countries.iter().map(String::as_str))
                    .collect();
                let countries: Vec<&str> = countries.into_iter().collect();
                let end = if list.is_complete { "all" } else { "part" };
                writeln!(file, "{}\t{}\t{end}", board.key(), countries.join(" "))?;
                return Ok(());
            }
            Err(ListError::Site(Refusal::Busy { until })) => {
                let wait = until.duration_since(Timestamp::now());
                tokio::time::sleep(Duration::try_from(wait).unwrap_or_default()).await;
            }
            Err(ListError::Site(Refusal::Unreachable | Refusal::TooSlow)) => {
                tokio::time::sleep(WAIT).await;
            }
            Err(error) => {
                writeln!(file, "{}\t\t{error}", board.key())?;
                return Ok(());
            }
        }
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<String> = env::args().skip(1).collect();
    let [start, path] = &words[..] else {
        return Err("give the start of the boards and a file".into());
    };
    let known = if fs::exists(path)? {
        fs::read_to_string(path)?
    } else {
        String::new()
    };
    let known: HashSet<&str> = known
        .lines()
        .filter_map(|line| line.split('\t').next())
        .collect();
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let net = Net::new()?;
    for company in companies::all() {
        let key = company.board.key();
        if key.starts_with(start.as_str()) && !known.contains(key.as_str()) {
            note(&net, &company.board, &mut file).await?;
        }
    }
    Ok(())
}
