//! The real program, started as a browser starts it.

use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use lg_host::{Answer, EXTENSION, Outcome, VERSION, browser_folder, frame, waiting};
use serde_json::json;

/// Starts the program, gives it these bytes and waits for its end. It gives the output and whether it went well.
fn run(program: &Path, origin: &str, input: &[u8]) -> (Vec<u8>, bool) {
    let mut child = Command::new(program)
        .arg(origin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the program");
    let mut stdin = child.stdin.take().expect("its input");
    // A program that refuses its origin does not read.
    let _ = stdin.write_all(input);
    drop(stdin);
    let mut output = Vec::new();
    let mut stdout = child.stdout.take().expect("its output");
    stdout.read_to_end(&mut output).expect("its output");
    (output, child.wait().expect("its end").success())
}

/// The most memory of the program in kilobytes. A debug build has more code in memory than the one that people get.
#[cfg(target_os = "linux")]
const MOST_MEMORY: u32 = 10 * 1024;

/// The most memory that the program had after one answer, while it waits for the next question.
#[cfg(target_os = "linux")]
fn memory(program: &Path, input: &[u8]) -> u32 {
    let mut child = Command::new(program)
        .arg(EXTENSION.origin())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the program");
    let mut stdin = child.stdin.take().expect("its input");
    stdin.write_all(input).expect("a question");
    let mut first = [0; 4];
    let mut stdout = child.stdout.take().expect("its output");
    stdout.read_exact(&mut first).expect("an answer");
    let status = fs::read_to_string(format!("/proc/{}/status", child.id())).expect("its status");
    drop(stdin);
    child.wait().expect("its end");
    let line = status.lines().find(|line| line.starts_with("VmHWM:"));
    let number = line.and_then(|line| line.split_whitespace().nth(1)?.parse().ok());
    number.expect("a number of kilobytes")
}

// One test, because a system does not start a program while another thread still writes it.
#[tokio::test]
async fn the_program_finds_its_folder_and_only_serves_its_extension() {
    let data = tempfile::tempdir().expect("a folder");
    let folder = browser_folder(data.path());
    fs::create_dir(&folder).expect("a folder");
    let program = folder.join(format!("host{}", std::env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_labor-host"), &program).expect("a copy");

    let ask = json!({"ask": "save_job", "address": "https://jobs.example/1", "text": "Baker"});
    let request = json!({"version": VERSION, "id": 5, "ask": ask}).to_string();
    let mut input = Vec::new();
    frame::write(&mut input, request.as_bytes())
        .await
        .expect("a message");

    for stranger in ["", "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"] {
        assert_eq!(run(&program, stranger, &input), (Vec::new(), false));
    }
    assert!(waiting(data.path()).expect("the folder").is_empty());

    let (output, is_well) = run(&program, &EXTENSION.origin(), &input);
    assert!(is_well);
    let bytes = frame::read(&mut output.as_slice())
        .await
        .expect("an answer")
        .expect("an answer");
    let answer: Answer = serde_json::from_slice(&bytes).expect("an answer");
    assert_eq!(answer, Answer::new(5, Outcome::Waits));
    assert_eq!(waiting(data.path()).expect("the folder").len(), 1);

    #[cfg(target_os = "linux")]
    {
        let kilobytes = memory(&program, &input);
        assert!(kilobytes <= MOST_MEMORY, "{kilobytes} KB");
    }

    // A length without its bytes, and one that nobody accepts.
    let cut = &input[..input.len() - 1];
    let huge = u32::MAX.to_ne_bytes();
    for wrong in [cut, &huge] {
        assert_eq!(
            run(&program, &EXTENSION.origin(), wrong),
            (Vec::new(), false)
        );
    }
}
