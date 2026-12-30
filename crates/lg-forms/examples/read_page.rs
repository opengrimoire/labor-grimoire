//! Prints what each question of a page asks.
//! `cargo run --example read_page -- <questions>`
//!
//! The questions are a list as the extension sends it.

use std::{env, fs};

use lg_forms::kind::{Question, read_form};

fn main() {
    let path = env::args().nth(1).expect("the file with the questions");
    let text = fs::read_to_string(path).expect("a readable file");
    let questions: Vec<Question> = serde_json::from_str(&text).expect("a list of questions");
    for (question, asks) in questions.iter().zip(read_form(&questions)) {
        println!("{asks:?}\t{:?}\t{}", question.input, question.label);
    }
}
