use std::sync::{Arc, Mutex, MutexGuard};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

const KEY: &str = "invented-key-0123456789";

/// What a server answers for a whole request. No text means that it never answers.
type Answers = Box<dyn Fn(&str) -> String + Send + Sync>;

/// A server on this computer, what it was asked, and how many connections ended before their answer.
struct Place {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
    left: Arc<Mutex<usize>>,
}

impl Place {
    async fn open(answers: Answers) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("a free port");
        let port = listener.local_addr().expect("the port").port();
        let place = Self {
            address: format!("http://127.0.0.1:{port}"),
            asked: Arc::default(),
            left: Arc::default(),
        };
        let (asked, left) = (Arc::clone(&place.asked), Arc::clone(&place.left));
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                let mut part = [0; 4096];
                while !is_whole(&request) {
                    match stream.read(&mut part).await {
                        Ok(count) if count > 0 => request.extend_from_slice(&part[..count]),
                        _ => break,
                    }
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let answer = answers(&request);
                lock(&asked).push(request);
                if answer.is_empty() {
                    while matches!(stream.read(&mut part).await, Ok(count) if count > 0) {}
                    *lock(&left) += 1;
                    continue;
                }
                // The app can close the connection before the end of a large answer.
                let _ = stream.write_all(answer.as_bytes()).await;
            }
        });
        place
    }

    /// A server that always says the same.
    async fn saying(status: &str, body: &str) -> Self {
        let answer = answer(status, body);
        Self::open(Box::new(move |_| answer.clone())).await
    }

    fn server(&self, dialect: Dialect) -> Server {
        Server {
            dialect,
            address: address(&self.address),
            key: Some(key()),
        }
    }

    fn asked(&self) -> Vec<String> {
        lock(&self.asked).clone()
    }
}

fn lock<T>(notes: &Mutex<T>) -> MutexGuard<'_, T> {
    notes.lock().expect("the notes")
}

fn is_whole(request: &[u8]) -> bool {
    let text = String::from_utf8_lossy(request);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let length = head
        .lines()
        .filter_map(|line| line.split_once(": "))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, length)| length.parse().expect("a length"));
    body.len() >= length
}

fn address(text: &str) -> ServerAddress {
    ServerAddress::read(text).expect("an address")
}

fn key() -> Key {
    Key::read(KEY).unwrap_or_else(|_| panic!("a key"))
}

fn answer(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn net() -> ModelNet {
    ModelNet::new().expect("a client")
}

fn model() -> Model {
    Model {
        id: "small".to_owned(),
        name: "Small".to_owned(),
        longest: None,
    }
}

fn body_of(request: &str) -> Value {
    let (_, body) = request.split_once("\r\n\r\n").expect("a body");
    serde_json::from_str(body).expect("data")
}

#[test]
fn an_address_is_safe_or_on_this_computer() {
    let read = |text: &str| ServerAddress::read(text).map(|address| address.as_str().to_owned());
    for (text, whole) in [
        ("https://api.example.com", "https://api.example.com/v1"),
        (
            " https://api.example.com/v1/ ",
            "https://api.example.com/v1",
        ),
        ("https://example.com/api/v1", "https://example.com/api/v1"),
        ("http://localhost:11434", "http://localhost:11434/v1"),
        ("http://127.0.0.1:8080/v1", "http://127.0.0.1:8080/v1"),
        ("http://[::1]:8080/v1", "http://[::1]:8080/v1"),
        ("https://192.168.1.20/v1", "https://192.168.1.20/v1"),
    ] {
        assert_eq!(read(text).as_deref(), Ok(whole), "{text}");
    }
    for text in [
        "http://api.example.com/v1",
        "http://192.168.1.20:11434",
        "http://localhost.example.com",
        "http://127.0.0.1.example.com",
    ] {
        assert_eq!(read(text), Err(ModelError::NotSafe), "{text}");
    }
    for text in [
        "",
        "api.example.com",
        "ftp://example.com",
        "file:///etc/hosts",
        "https://ana@example.com",
        "https://example.com/v1?key=1",
        "https://example.com/v1#a",
    ] {
        assert_eq!(read(text), Err(ModelError::Address), "{text}");
    }
}

#[test]
fn the_host_tells_who_gets_the_text() {
    let host = |text: &str| address(text).host();
    assert_eq!(host("https://api.example.com/v1"), "api.example.com");
    assert_eq!(host("http://localhost:11434"), "localhost:11434");
}

#[test]
fn a_key_fits_in_a_header() {
    assert!(Key::read(&format!(" {KEY}\n")).is_ok_and(|key| key.reveal() == KEY));
    for text in ["", "  ", "two words", "a\r\nhost: b", "llave-ñ"] {
        assert!(Key::read(text).is_err(), "{text}");
    }
    assert!(Key::read(&"a".repeat(LONGEST_KEY + 1)).is_err());
}

#[tokio::test]
async fn the_usual_format_gets_the_text_and_the_key() {
    let place = Place::saying(
        "200 OK",
        r#"{"choices":[{"finish_reason":"stop","message":{"content":"Hello"}}],"usage":{"prompt_tokens":4}}"#,
    )
    .await;
    let said = net()
        .ask(&place.server(Dialect::Compatible), &model(), "Hello, model")
        .await;
    assert_eq!(said.map(|said| said.text).as_deref(), Ok("Hello"));
    let request = place.asked().remove(0);
    assert!(
        request.starts_with("POST /v1/chat/completions "),
        "{request}"
    );
    assert!(request.contains(&format!("authorization: Bearer {KEY}\r\n")));
    assert!(request.contains("user-agent: jobs-client/1.0\r\n"));
    let messages = json!([{ "role": "user", "content": "Hello, model" }]);
    assert_eq!(
        body_of(&request),
        json!({ "model": "small", "stream": false, "messages": messages })
    );
}

#[tokio::test]
async fn the_format_of_anthropic_gets_the_text_and_the_key() {
    let place = Place::saying(
        "200 OK",
        r#"{"stop_reason":"end_turn","content":[{"type":"thinking","thinking":"hm"},
        {"type":"text","text":"Hel"},{"type":"text","text":"lo"}],"usage":{"input_tokens":4}}"#,
    )
    .await;
    let short = Model {
        longest: Some(4_096),
        ..model()
    };
    let server = place.server(Dialect::Anthropic);
    for (model, longest) in [(model(), LONGEST_ANSWER), (short, 4_096)] {
        let said = net().ask(&server, &model, "Hello, model").await;
        assert_eq!(said.map(|said| said.text).as_deref(), Ok("Hello"));
        let request = place.asked().pop().expect("a request");
        assert!(request.starts_with("POST /v1/messages "), "{request}");
        assert!(request.contains(&format!("authorization: Bearer {KEY}\r\n")));
        assert!(request.contains(&format!("anthropic-version: {ANTHROPIC_VERSION}\r\n")));
        let messages = json!([{ "role": "user", "content": "Hello, model" }]);
        assert_eq!(
            body_of(&request),
            json!({ "model": "small", "max_tokens": longest, "messages": messages })
        );
    }
}

#[tokio::test]
async fn a_server_on_this_computer_needs_no_key() {
    let place = Place::saying("200 OK", r#"{"object":"list","data":null}"#).await;
    let server = Server {
        address: address(&place.address.replace("127.0.0.1", "localhost")),
        key: None,
        dialect: Dialect::Compatible,
    };
    assert_eq!(net().list(&server).await, Ok(Vec::new()));
    let request = place.asked().remove(0).to_lowercase();
    assert!(!request.contains("authorization"), "{request}");
}

#[tokio::test]
async fn the_models_come_in_the_order_of_the_server() {
    let named = |id: &str, name: &str, longest| Model {
        id: id.to_owned(),
        name: name.to_owned(),
        longest,
    };
    let place = Place::saying(
        "200 OK",
        r#"{"data":[{"id":"b-2","display_name":"B  2","max_tokens":64000},
        {"id":"b-1","display_name":"B 1","max_tokens":null},{"id":"b-0","max_tokens":0}]}"#,
    )
    .await;
    assert_eq!(
        net().list(&place.server(Dialect::Anthropic)).await,
        Ok(vec![
            named("b-2", "B 2", Some(64_000)),
            named("b-1", "B 1", None),
            named("b-0", "b-0", None),
        ])
    );
    let request = place.asked().remove(0);
    assert!(
        request.starts_with("GET /v1/models?limit=1000 "),
        "{request}"
    );
    let place = Place::saying(
        "200 OK",
        r#"[{"id":"x/one"},{"id":""},{"id":5},{"name":"no id"},{"id":"two","name":"Two"},{"id":"two","name":"2"},{"id":"a\u0000"}]"#,
    )
    .await;
    assert_eq!(
        net().list(&place.server(Dialect::Compatible)).await,
        Ok(vec![
            named("x/one", "x/one", None),
            named("two", "Two", None)
        ])
    );
}

#[tokio::test]
async fn a_page_is_not_a_list_of_models() {
    for body in ["<html>", "{}", "3", r#"{"data":"a"}"#] {
        let place = Place::saying("200 OK", body).await;
        let list = net().list(&place.server(Dialect::Compatible)).await;
        assert_eq!(list, Err(ModelError::Unreadable), "{body}");
    }
}

#[tokio::test]
async fn the_key_never_goes_to_another_address() {
    let other = Place::saying("200 OK", "[]").await;
    let target = other.address.clone();
    let place = Place::open(Box::new(move |_| {
        format!(
            "HTTP/1.1 307 Moved\r\nlocation: {target}/v1/models\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        )
    }))
    .await;
    let server = place.server(Dialect::Compatible);
    assert_eq!(net().list(&server).await, Err(ModelError::NotFound));
    let said = net().ask(&server, &model(), "Hello").await;
    assert_eq!(said, Err(ModelError::NotFound));
    assert_eq!(place.asked().len(), 2);
    assert_eq!(other.asked(), Vec::<String>::new());
}

#[tokio::test]
async fn each_error_has_its_reason_and_never_the_words_of_the_server() {
    use Dialect::{Anthropic, Compatible};
    let repeated = format!(r#"{{"error":{{"message":"bad key {KEY}"}}}}"#);
    let cases = [
        (Compatible, "401 No", repeated.as_str(), ModelError::Key),
        (
            Anthropic,
            "400 No",
            &repeated,
            ModelError::Refused { status: 400 },
        ),
        (Compatible, "402 No", "{}", ModelError::Credit),
        (
            Compatible,
            "429 No",
            r#"{"error":{"code":"insufficient_quota"}}"#,
            ModelError::Credit,
        ),
        (
            Anthropic,
            "429 No",
            r#"{"error":{"type":"rate_limit_error","details":{"error_code":"enforced_spend_limit_reached"}}}"#,
            ModelError::Credit,
        ),
        (Compatible, "429 No", "wait", ModelError::Busy),
        (Anthropic, "529 No", "{}", ModelError::Busy),
        (
            Compatible,
            "404 No",
            r#"{"error":"no such model"}"#,
            ModelError::NotFound,
        ),
        (
            Compatible,
            "400 No",
            r#"{"error":{"code":"context_length_exceeded"}}"#,
            ModelError::TooLong,
        ),
        (Anthropic, "413 No", "{}", ModelError::TooLong),
        (
            Compatible,
            "200 OK",
            r#"{"error":{"code":402,"message":"credit"}}"#,
            ModelError::Credit,
        ),
        (
            Compatible,
            "200 OK",
            r#"{"choices":[{"error":{"code":"503"}}]}"#,
            ModelError::Busy,
        ),
        (
            Compatible,
            "200 OK",
            r#"{"choices":[{"finish_reason":"length","message":{"content":"a"}}]}"#,
            ModelError::Cut,
        ),
        (
            Compatible,
            "200 OK",
            r#"{"choices":[{"message":{"content":null,"refusal":"no"}}]}"#,
            ModelError::Declined,
        ),
        (
            Anthropic,
            "200 OK",
            r#"{"stop_reason":"refusal","content":[]}"#,
            ModelError::Declined,
        ),
        (
            Anthropic,
            "200 OK",
            r#"{"stop_reason":"max_tokens","content":[{"type":"text","text":"a"}]}"#,
            ModelError::Cut,
        ),
        (
            Anthropic,
            "200 OK",
            r#"{"content":[]}"#,
            ModelError::Unreadable,
        ),
    ];
    for (dialect, status, body, wanted) in cases {
        let place = Place::saying(status, body).await;
        let got = net().ask(&place.server(dialect), &model(), "Hello").await;
        let told = format!("{got:?}");
        assert_eq!(got, Err(wanted), "{status} {body}");
        assert!(!told.contains(KEY), "{told}");
    }
}

#[tokio::test]
async fn a_text_can_come_in_parts() {
    let place = Place::saying(
        "200 OK",
        r#"{"choices":[{"message":{"content":[{"type":"text","text":"a"},{"type":"image"},{"type":"text","text":"b"}]}}]}"#,
    )
    .await;
    let said = net()
        .ask(&place.server(Dialect::Compatible), &model(), "Hello")
        .await;
    assert_eq!(said.map(|said| said.text).as_deref(), Ok("ab"));
}

#[tokio::test]
async fn a_model_that_reads_only_a_part_is_known() {
    let place = Place::open(Box::new(|request| {
        let read = if request.contains("unknown") { 0 } else { 100 };
        let usage = format!(r#""usage":{{"prompt_tokens":{read}}}"#);
        let choices = r#""choices":[{"message":{"content":"a"}}]"#;
        answer("200 OK", &format!("{{{choices},{usage}}}"))
    }))
    .await;
    let server = place.server(Dialect::Compatible);
    for (text, is_cut) in [
        ("word ".repeat(80), false),
        ("word ".repeat(1_000), true),
        ("unknown ".repeat(1_000), false),
    ] {
        let said = net().ask(&server, &model(), &text).await;
        assert_eq!(said.map(|said| said.is_question_cut), Ok(is_cut));
    }
}

#[tokio::test]
async fn an_answer_has_a_size_and_a_time() {
    let place = Place::saying("200 OK", &"a".repeat(LARGEST_ANSWER + 1)).await;
    let said = net()
        .ask(&place.server(Dialect::Compatible), &model(), "Hello")
        .await;
    assert_eq!(said, Err(ModelError::TooLarge));
    let place = Place::open(Box::new(|_| String::new())).await;
    let quick = ModelNet {
        ask: Duration::from_millis(200),
        ..net()
    };
    let said = quick
        .ask(&place.server(Dialect::Compatible), &model(), "Hello")
        .await;
    assert_eq!(said, Err(ModelError::TooSlow));
}

#[tokio::test]
async fn a_question_that_nobody_waits_for_ends_its_connection() {
    let place = Place::open(Box::new(|_| String::new())).await;
    let server = place.server(Dialect::Compatible);
    let (net, model) = (net(), model());
    let stopped = tokio::time::timeout(
        Duration::from_millis(300),
        net.ask(&server, &model, "Hello"),
    );
    assert!(stopped.await.is_err());
    let closed = async {
        while *lock(&place.left) == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let closed = tokio::time::timeout(Duration::from_secs(5), closed).await;
    assert!(closed.is_ok(), "the connection is still open");
}

#[tokio::test]
async fn a_server_can_be_off() {
    let server = Server {
        dialect: Dialect::Compatible,
        address: address("http://127.0.0.1:9"),
        key: None,
    };
    assert_eq!(net().list(&server).await, Err(ModelError::Unreachable));
}
