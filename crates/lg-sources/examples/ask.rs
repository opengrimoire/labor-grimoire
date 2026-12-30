//! Asks a real site once and prints what the app reads. A check by hand, never one of the tests.
//! `cargo run -p lg-sources --example ask -- <link of a job or of the jobs of a company>`
//! `cargo run -p lg-sources --example ask -- <board, such as lever/main/nube> <file with a saved answer> [job]`
//! `cargo run -p lg-sources --example ask -- search <code of a country> <words>`

use std::error::Error;
use std::{env, fs};

use lg_core::opening::Opening;
use lg_sources::follow::read_list;
use lg_sources::net::{Address, Asker, Net};
use lg_sources::systems::himalayas::{Search, search};
use lg_sources::systems::{Board, link};
use lg_sources::{Posting, read_link};

fn show_posting(posting: &Posting) {
    println!("title     {}", posting.title);
    println!("company   {}", posting.company);
    println!("place     {}", posting.place);
    println!("salary    {}", posting.salary);
    println!("contract  {}", posting.contract);
    println!("posted    {:?}", posting.posted);
    println!("text      {} letters", posting.text.chars().count());
    println!("{}", posting.text.chars().take(300).collect::<String>());
}

fn show_list(openings: &[Opening], unreadable: usize) {
    let count = |has: fn(&Opening) -> bool| openings.iter().filter(|one| has(one)).count();
    println!("jobs        {}", openings.len());
    println!("unreadable  {unreadable}");
    println!("place       {}", count(|one| !one.place.is_empty()));
    println!("country     {}", count(|one| !one.countries.is_empty()));
    println!("remote      {}", count(|one| one.is_remote));
    println!("posted      {}", count(|one| one.posted.is_some()));
    for one in openings.iter().take(3) {
        println!("{} | {} | {}", one.title, one.place, one.address);
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        [address] => {
            let net = Net::new()?;
            let address = Address::read(address)?;
            match link(&address) {
                Some(link) if link.job.is_none() => {
                    match read_list(&net, &link.board, None, Asker::Person).await? {
                        Some(list) => {
                            show_list(&list.openings, list.unreadable);
                            println!("complete    {}", list.is_complete);
                        }
                        None => println!("the same as before"),
                    }
                }
                _ => show_posting(&read_link(&net, &address).await?.posting),
            }
        }
        ["search", country, ref rest @ ..] => {
            let asked = Search {
                words: rest.join(" "),
                country: Some(country.to_owned()),
                page: 1,
            };
            let jobs = search(&Net::new()?, &asked).await?.unwrap_or_default();
            println!("jobs     {}", jobs.len());
            println!(
                "salary   {}",
                jobs.iter().filter(|one| !one.salary.is_empty()).count()
            );
            println!(
                "unknown  {}",
                jobs.iter().map(|one| one.others).sum::<usize>()
            );
            for one in jobs.iter().take(3) {
                println!("{:?} | {} | {}", one.posted, one.title, one.salary);
            }
        }
        [board, file] => {
            let board = Board::of_key(board).ok_or("not a board")?;
            let listing = board.read_list(&fs::read(file)?)?;
            show_list(&listing.openings, listing.unreadable);
            println!("complete    {}", listing.is_complete());
        }
        [board, file, job] => {
            let board = Board::of_key(board).ok_or("not a board")?;
            match board.read_job(job, &fs::read(file)?)? {
                Some(posting) => show_posting(&posting),
                None => println!("the job is not open"),
            }
        }
        _ => return Err("give a link, or a board and a file".into()),
    }
    Ok(())
}
