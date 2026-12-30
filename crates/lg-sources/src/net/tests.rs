use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Mutex;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

/// What a site answers, for the first line and the headers that it got.
type Answers = fn(&str) -> Vec<u8>;

/// A site on this computer and what it was asked.
struct Site {
    net: Net,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Site {
    async fn open(answers: Answers) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("a free port");
        let server = listener.local_addr().expect("the port of the site");
        let asked = Arc::new(Mutex::new(Vec::new()));
        let notes = Arc::clone(&asked);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let notes = Arc::clone(&notes);
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    while !request.ends_with(b"\r\n\r\n") {
                        let mut part = [0; 1024];
                        match stream.read(&mut part).await {
                            Ok(count) if count > 0 => request.extend_from_slice(&part[..count]),
                            _ => return,
                        }
                    }
                    let request = String::from_utf8_lossy(&request).to_lowercase();
                    let answer = answers(&request);
                    notes.lock().expect("the notes").push(request);
                    // The app can close the connection before the end of a large answer.
                    let _ = stream.write_all(&answer).await;
                    if answer.ends_with(SLOW) {
                        tokio::time::sleep(Duration::from_secs(600)).await;
                    }
                });
            }
        });
        let here = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let inner = SocketAddr::from(([192, 168, 1, 1], 0));
        let names = [
            ("jobs.example.com", here),
            ("other.example.com", here),
            ("inner.example.com", inner),
        ];
        Self {
            net: Net {
                client: client(PublicOnly::only(&names)).expect("a client"),
                clock: Arc::default(),
                server: Some(server),
            },
            asked,
        }
    }

    async fn get(&self, address: &str, format: Format) -> Result<Got, Refusal> {
        self.net.get(&ask(address, format)).await
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().expect("the notes").clone()
    }
}

/// The end of an answer that never finishes.
const SLOW: &[u8] = b"...";

fn ask(address: &str, format: Format) -> Ask {
    Ask {
        address: Address::read(address).expect("a public address"),
        format,
        most: 1_000,
        known: None,
        asker: Asker::Person,
    }
}

fn answer(status: &str, headers: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n{headers}\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn to(target: &str) -> Vec<u8> {
    answer("302 Found", &format!("location: {target}\r\n"), "")
}

const JOBS: &str = "https://jobs.example.com/a";

#[tokio::test]
async fn an_answer_comes_with_its_letters_and_its_mark() {
    let site = Site::open(|request| {
        if request.contains("if-none-match: \"one\"") {
            return answer("304 Not Modified", "", "");
        }
        let headers = "content-type: Text/HTML; Charset=\"ISO-8859-1\"\r\netag: \"one\"\r\nset-cookie: a=b\r\n";
        answer("200 OK", headers, "<p>hello")
    })
    .await;
    let mut ask = ask(JOBS, Format::Page);
    let got = site.net.get(&ask).await;
    let Ok(Got::Fresh(fresh)) = got else {
        panic!("no content: {got:?}");
    };
    assert_eq!(fresh.bytes, b"<p>hello");
    assert_eq!(fresh.charset.as_deref(), Some("iso-8859-1"));
    ask.known = fresh.mark;
    assert_eq!(site.net.get(&ask).await, Ok(Got::Same));

    let asked = site.asked();
    assert_eq!(asked.len(), 2);
    for request in asked {
        assert!(
            request.contains("user-agent: jobs-client/1.0\r\n"),
            "{request}"
        );
        for word in ["cookie", "referer", "grimoire", "accept-language"] {
            assert!(!request.contains(word), "{word}: {request}");
        }
    }
}

#[tokio::test]
async fn an_answer_of_another_type_or_size_is_refused() {
    let site = Site::open(|request| {
        if request.contains("/large") {
            return answer(
                "200 OK",
                "content-type: application/json\r\n",
                &"1".repeat(1_001),
            );
        }
        answer("200 OK", "content-type: text/html\r\n", "<p>")
    })
    .await;
    assert_eq!(site.get(JOBS, Format::Json).await, Err(Refusal::WrongType));
    assert_eq!(
        site.get("https://other.example.com/large", Format::Json)
            .await,
        Err(Refusal::TooLarge)
    );
}

#[tokio::test]
async fn a_packed_answer_counts_with_its_open_size() {
    // 100,000 times the letter "a", packed with gzip.
    const PACKED: &[u8] = include_bytes!("packed.gz");
    let site = Site::open(|_| {
        let headers = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-encoding: gzip\r\ncontent-length: {}\r\n\r\n",
            PACKED.len()
        );
        [headers.as_bytes(), PACKED].concat()
    })
    .await;
    assert!(PACKED.len() < 1_000);
    assert_eq!(site.get(JOBS, Format::Page).await, Err(Refusal::TooLarge));
}

#[tokio::test]
async fn a_site_cannot_send_the_app_inside() {
    for (target, refusal) in [
        ("http://127.0.0.1/", Refusal::NotPublic),
        ("https://[::1]/", Refusal::NotPublic),
        ("https://inner.example.com/", Refusal::NotPublic),
        ("file:///etc/passwd", Refusal::BadAddress),
        (
            "https://www.linkedin.com/jobs",
            Refusal::Closed { site: "LinkedIn" },
        ),
    ] {
        TARGET.with(|one| one.replace(target));
        let site = Site::open(|_| to(TARGET.with(std::cell::Cell::get))).await;
        assert_eq!(site.get(JOBS, Format::Page).await, Err(refusal), "{target}");
        assert_eq!(site.asked().len(), 1);
    }
}

thread_local! {
    static TARGET: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
}

#[tokio::test]
async fn a_site_can_send_the_app_to_another_page_and_not_for_ever() {
    let site = Site::open(|request| {
        if request.starts_with("get /a ") {
            return to("https://other.example.com/b");
        }
        if request.starts_with("get /b ") {
            return answer("200 OK", "content-type: text/html\r\n", "here");
        }
        to("/again")
    })
    .await;
    let got = site.get(JOBS, Format::Page).await;
    let Ok(Got::Fresh(fresh)) = got else {
        panic!("no content: {got:?}");
    };
    assert_eq!(fresh.address.as_str(), "https://other.example.com/b");

    tokio::time::pause();
    let start = tokio::time::Instant::now();
    let got = site
        .get("https://jobs.example.com/again", Format::Page)
        .await;
    assert_eq!(got, Err(Refusal::Refused));
    assert_eq!(site.asked().len(), 2 + MOST_STEPS + 1);
    assert!(start.elapsed() >= Duration::from_secs(5));
}

#[tokio::test]
async fn a_site_that_wants_a_pause_is_not_asked_again() {
    let site = Site::open(|_| answer("429 Too Many Requests", "retry-after: 7200\r\n", "")).await;
    let first = site.get(JOBS, Format::Json).await;
    let Err(Refusal::Busy { until }) = first else {
        panic!("not busy: {first:?}");
    };
    let hours = until.duration_since(Timestamp::now()).as_secs_f64() / 3_600.0;
    assert!((1.9..=2.0).contains(&hours), "{hours}");
    assert!(matches!(
        site.get(JOBS, Format::Json).await,
        Err(Refusal::Busy { .. })
    ));
    assert_eq!(site.asked().len(), 1);
}

#[tokio::test]
async fn each_bad_answer_has_its_reason() {
    for (status, refusal) in [
        ("404 Not Found", Refusal::NotFound),
        ("410 Gone", Refusal::NotFound),
        ("403 Forbidden", Refusal::Refused),
        ("401 Unauthorized", Refusal::NeedsKey),
        ("204 No Content", Refusal::Refused),
    ] {
        TARGET.with(|one| one.replace(status));
        let site = Site::open(|_| answer(TARGET.with(std::cell::Cell::get), "", "")).await;
        assert_eq!(site.get(JOBS, Format::Page).await, Err(refusal), "{status}");
    }
    let site = Site::open(|_| answer("503 Service Unavailable", "", "")).await;
    assert!(matches!(
        site.get(JOBS, Format::Page).await,
        Err(Refusal::Busy { .. })
    ));
    assert_eq!(
        site.get("https://unknown.example.com/", Format::Page).await,
        Err(Refusal::Unreachable)
    );
}

#[tokio::test]
async fn a_slow_site_is_left() {
    let site = Site::open(|_| {
        [
            b"HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: 900\r\n\r\n".as_slice(),
            SLOW,
        ]
        .concat()
    })
    .await;
    let late = async {
        // The answer has begun when the time starts to run by itself.
        tokio::time::sleep(Duration::from_millis(300)).await;
        tokio::time::pause();
    };
    let (got, ()) = tokio::join!(site.get(JOBS, Format::Page), late);
    assert_eq!(got, Err(Refusal::TooSlow));
}

#[test]
fn a_pause_can_be_a_date() {
    let day = "Wed, 21 Oct 2015 07:28:00 GMT";
    let read = jiff::fmt::rfc2822::parse(day).map(|day| day.timestamp().as_second());
    assert_eq!(read.ok(), Some(1_445_412_480));
}
