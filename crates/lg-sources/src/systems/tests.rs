//! The answers are small ones with the shape that each system has, about invented companies.

use jiff::civil::date;

use super::*;

fn board(system: System, name: &str) -> Board {
    Board::new(system, Place::Main, name).expect("the name is good")
}

fn list(system: System, answer: &str) -> Listing {
    board(system, "nube")
        .read_list(answer.as_bytes())
        .expect("the list is good")
}

fn job(system: System, job: &str, answer: &str) -> Posting {
    board(system, "nube")
        .read_job(job, answer.as_bytes())
        .expect("the answer is good")
        .expect("the job is there")
}

const GREENHOUSE: &str = r#"{"id":42,"title":"Analista de datos ","company_name":"Nube Azul",
    "location":{"name":"León"},"first_published":"2026-12-14T11:07:00-05:00","application_deadline":null,
    "absolute_url":"https://nube.example/vacantes?gh_jid=42",
    "content":"&lt;h2&gt;Lo que harás&lt;/h2&gt;&lt;ul&gt;&lt;li&gt;Informes de ventas &amp;amp; costos&lt;/li&gt;&lt;/ul&gt;"}"#;

const LEVER: &str = r#"{"id":"a-1","text":"Panadero","country":"MX","workplaceType":"remote","createdAt":1780072936160,
    "categories":{"commitment":"Full-Time","location":"León","allLocations":["León","Ciudad de México"]},
    "description":"<div>Haces pan para la ciudad.</div>",
    "lists":[{"text":"Requisitos:","content":"<li>Dos años</li><li>Manejo de alimentos</li>"}],
    "additional":"<div>Con prestaciones de la ley.</div>","hostedUrl":"https://jobs.lever.co/nube/a-1",
    "salaryRange":{"min":9000,"max":12000,"currency":"MXN","interval":"per-month-salary"}}"#;

const ASHBY: &str = r#"{"jobs":[{"id":"a-1","title":"Analyst","location":"London","isListed":true,"isRemote":true,
    "address":{"postalAddress":{"addressCountry":"United Kingdom"}},"employmentType":"FullTime",
    "secondaryLocations":[{"location":"Mexico","address":{"postalAddress":{"addressCountry":"Mexico"}}}],
    "publishedAt":"2026-11-26T16:16:41.328+00:00","jobUrl":"https://jobs.ashbyhq.com/nube/a-1",
    "descriptionHtml":"<p>You read the data of the company.</p>",
    "compensation":{"scrapeableCompensationSalarySummary":"$75K - $95K","compensationTierSummary":null}},
    {"id":"a-2","title":"Secret","isListed":false}]}"#;

const SMART: &str = r#"{"id":"7440","name":"Cajera","company":{"name":"Nube Azul"},"active":true,
    "location":{"city":"León","region":"GTO","country":"mx","remote":false},
    "releasedDate":"2026-12-20T10:00:00.000Z","typeOfEmployment":{"label":"Part-time"},
    "postingUrl":"https://jobs.smartrecruiters.com/nube/7440-cajera",
    "jobAd":{"sections":{"companyDescription":{"title":"La empresa","text":"<p>Vendemos pan.</p>"},
    "jobDescription":{"title":"El puesto","text":"<p>Cobras y das cambio.</p>"},
    "qualifications":{"title":"Requisitos","text":""}}}}"#;

const WORKABLE: &str = r#"{"name":"Nube Azul","jobs":[{"shortcode":"AB12","title":"Chofer","telecommuting":false,
    "url":"https://apply.workable.com/j/AB12","employment_type":"Full-time","published_on":"2026-12-01",
    "locations":[{"city":"León","region":"Guanajuato","country":"Mexico","countryCode":"MX","hidden":false},
    {"city":"Secreto","country":"Mexico","countryCode":"MX","hidden":true}],
    "description":"<p>Llevas el pan a las tiendas de la ciudad.</p>"}]}"#;

const RECRUITEE: &str = r#"{"offer":{"slug":"cook","title":"Cook","company_name":"Nube Azul","remote":false,
    "locations":[{"city":"Utrecht","state":"Utrecht","country":"Netherlands","country_code":"NL"}],
    "employment_type_code":"parttime_fixed_term","salary":{"min":"2400","max":null,"period":"month","currency":"EUR"},
    "published_at":"2026-12-23 08:43:50 UTC","close_at":"2027-01-10 00:00:00 UTC",
    "careers_url":"https://jobs.nube.example/o/cook","description":"<p>You cook for the team.</p>",
    "requirements":"<ul><li>One year in the kitchen</li></ul>"}}"#;

const PERSONIO: &str = r#"<?xml version="1.0" encoding="UTF-8"?><workzag-jobs><position><id>42</id>
    <subcompany>Nube &amp; Azul</subcompany><office>Madrid, Spain</office>
    <additionalOffices><office>Remote</office></additionalOffices><name>Baker &#38; cook</name>
    <jobDescriptions><jobDescription><name>Your work</name><value><![CDATA[<p>You bake for the city.</p>]]></value>
    </jobDescription><jobDescription><name>Empty</name><value/></jobDescription></jobDescriptions>
    <employmentType>permanent</employmentType><schedule>full-time</schedule>
    <createdAt>2026-10-01T08:00:00+00:00</createdAt><salaryInformation><min>2000</min><max>2500</max>
    <currencyCode>EUR</currencyCode><type>monthly</type></salaryInformation></position></workzag-jobs>"#;

#[test]
fn each_system_gives_the_fields_and_the_text_of_a_job() {
    let expected = [
        (
            job(System::Greenhouse, "42", GREENHOUSE),
            ["Analista de datos", "Nube Azul", "León", "", ""],
            date(2026, 12, 14),
            "Lo que harás\n\n- Informes de ventas & costos",
        ),
        (
            job(System::Lever, "a-1", LEVER),
            [
                "Panadero",
                "",
                "Remoto; León; Ciudad de México",
                "9,000 - 12,000 MXN / mes",
                "Tiempo completo",
            ],
            date(2026, 5, 29),
            "Haces pan para la ciudad.\n\nRequisitos:\n\n- Dos años\n- Manejo de alimentos\n\nCon prestaciones de la ley.",
        ),
        (
            job(System::Ashby, "A-1", ASHBY),
            [
                "Analyst",
                "",
                "Remote; London, United Kingdom; Mexico",
                "$75K - $95K",
                "Full time",
            ],
            date(2026, 11, 26),
            "You read the data of the company.",
        ),
        (
            job(System::SmartRecruiters, "7440", SMART),
            [
                "Cajera",
                "Nube Azul",
                "León, GTO, México",
                "",
                "Medio tiempo",
            ],
            date(2026, 12, 20),
            "La empresa\n\nVendemos pan.\n\nEl puesto\n\nCobras y das cambio.",
        ),
        (
            job(System::Workable, "AB12", WORKABLE),
            [
                "Chofer",
                "Nube Azul",
                "León, Guanajuato, Mexico",
                "",
                "Tiempo completo",
            ],
            date(2026, 12, 1),
            "Llevas el pan a las tiendas de la ciudad.",
        ),
        (
            job(System::Recruitee, "cook", RECRUITEE),
            [
                "Cook",
                "Nube Azul",
                "Utrecht, Netherlands",
                "From 2,400 EUR / month",
                "Part time, Fixed term",
            ],
            date(2026, 12, 23),
            "You cook for the team.\n\n- One year in the kitchen",
        ),
        (
            job(System::Personio, "42", PERSONIO),
            [
                "Baker & cook",
                "Nube & Azul",
                "Madrid, Spain; Remote",
                "2,000 - 2,500 EUR / month",
                "Permanent, Full time",
            ],
            date(2026, 10, 1),
            "Your work\n\nYou bake for the city.",
        ),
    ];
    for (posting, [title, company, place, salary, contract], posted, text) in expected {
        let expected = Posting {
            title: title.to_owned(),
            company: company.to_owned(),
            place: place.to_owned(),
            salary: salary.to_owned(),
            contract: contract.to_owned(),
            posted: Some(posted),
            text: text.to_owned(),
        };
        assert_eq!(posting, expected);
    }
}

#[test]
fn a_list_keeps_what_the_person_filters_by() {
    let found = list(
        System::Greenhouse,
        &format!(r#"{{"jobs":[{GREENHOUSE},{GREENHOUSE}]}}"#),
    );
    assert!(found.is_complete());
    let [opening] = found.openings.as_slice() else {
        panic!("the same job is there once: {found:?}");
    };
    assert_eq!(opening.id, "42");
    assert_eq!(opening.title, "Analista de datos");
    assert_eq!(opening.address, "https://nube.example/vacantes?gh_jid=42");
    assert!(opening.countries.is_empty() && !opening.is_remote);

    let found = list(System::Lever, &format!("[{LEVER}]"));
    assert!(found.openings[0].is_remote);
    assert_eq!(
        found.openings[0].countries,
        BTreeSet::from(["MX".to_owned()])
    );

    let found = list(System::Ashby, ASHBY);
    assert_eq!(found.openings.len(), 1);
    assert_eq!(
        found.openings[0].countries,
        BTreeSet::from(["GB", "MX"].map(str::to_owned))
    );

    let offers = RECRUITEE.replacen("\"offer\":", "\"offers\":[", 1);
    let found = list(
        System::Recruitee,
        &format!("{}]}}", &offers[..offers.len() - 1]),
    );
    assert_eq!(found.openings[0].closes, Some(date(2027, 1, 10)));

    let found = list(System::Personio, PERSONIO);
    assert!(found.openings[0].is_remote);
    assert_eq!(
        found.openings[0].address,
        "https://nube.jobs.personio.de/job/42"
    );
}

#[test]
fn a_part_of_a_list_says_where_the_next_one_starts() {
    let page = |offset: usize, total: usize| {
        list(
            System::SmartRecruiters,
            &format!(
                r#"{{"offset":{offset},"limit":100,"totalFound":{total},"content":[{SMART}]}}"#
            ),
        )
    };
    assert_eq!(page(0, 3).next, Some(1));
    assert!(!page(0, 3).is_complete());
    assert_eq!(page(2, 3).next, None);
    // A system that says that there are more jobs, but gives none, would never end.
    let empty = list(
        System::SmartRecruiters,
        r#"{"offset":5,"totalFound":9,"content":[]}"#,
    );
    assert_eq!(empty.next, None);
    // The jobs that did not come are not closed.
    assert!(!empty.is_complete());
    let end = r#"{"offset":9,"totalFound":9,"content":[]}"#;
    assert!(list(System::SmartRecruiters, end).is_complete());
}

#[test]
fn a_title_does_not_change_the_place() {
    for (title, is_remote) in [("Remote Sensing Analyst", false), ("Cook (Remote)", true)] {
        let answer = GREENHOUSE.replace("Analista de datos ", title);
        let found = list(System::Greenhouse, &format!(r#"{{"jobs":[{answer}]}}"#));
        assert_eq!(found.openings[0].is_remote, is_remote, "{title}");
        assert_eq!(
            job(System::Greenhouse, "42", &answer).place,
            job(System::Greenhouse, "42", GREENHOUSE).place
        );
    }
}

#[test]
fn a_strange_job_does_not_hide_the_others() {
    let answer = format!(r#"{{"jobs":[{{"id":"x"}},7,{{"id":1,"title":" "}},{GREENHOUSE}]}}"#);
    let found = list(System::Greenhouse, &answer);
    assert_eq!((found.openings.len(), found.unreadable), (1, 3));
    assert!(!found.is_complete());
    let board = board(System::Greenhouse, "nube");
    assert_eq!(board.read_job("7", answer.as_bytes()), Err(Unreadable));

    let trick = LEVER.replace("a-1", "../a");
    assert_eq!(list(System::Lever, &format!("[{trick}]")).unreadable, 1);
}

#[test]
fn an_address_that_the_app_does_not_open_is_not_kept() {
    for address in [
        "javascript:alert(1)",
        "http://127.0.0.1/",
        "https://www.linkedin.com/jobs/view/1",
    ] {
        let job = LEVER.replace("https://jobs.lever.co/nube/a-1", address);
        let found = list(System::Lever, &format!("[{job}]"));
        assert_eq!(found.openings[0].address, "https://jobs.lever.co/nube/a-1");
    }
}

#[test]
fn a_job_that_is_not_there_is_closed() {
    let read = |system, answer: &str| board(system, "nube").read_job("zz", answer.as_bytes());
    assert_eq!(read(System::Workable, WORKABLE), Ok(None));
    assert_eq!(read(System::Personio, PERSONIO), Ok(None));
    let closed = SMART
        .replace("\"active\":true", "\"active\":false")
        .replace("7440", "zz");
    assert_eq!(read(System::SmartRecruiters, &closed), Ok(None));
}

#[test]
fn an_answer_of_another_shape_is_refused() {
    let systems = [
        System::Greenhouse,
        System::Lever,
        System::Ashby,
        System::SmartRecruiters,
        System::Workable,
        System::Recruitee,
        System::Personio,
    ];
    let cut = &PERSONIO[..PERSONIO.len() - 30];
    for system in systems {
        for answer in [
            "",
            "null",
            "7",
            "{}",
            r#"{"jobs":{},"content":3,"offers":""}"#,
            "<html></html>",
            cut,
        ] {
            let read = board(system, "nube").read_list(answer.as_bytes());
            assert_eq!(read, Err(Unreadable), "{system:?} {answer}");
        }
    }
    let deep = "[".repeat(1_000_000);
    assert_eq!(
        board(System::Lever, "nube").read_list(deep.as_bytes()),
        Err(Unreadable)
    );
}

#[test]
fn a_job_with_days_in_the_office_is_not_remote() {
    let board = Board::new(System::Ashby, Place::Main, "nube").expect("a good name");
    let listing = |kind: &str| {
        let answer = format!(
            r#"{{"jobs":[{{"id":"a-1","title":"Cook","isRemote":true,"workplaceType":{kind}}}]}}"#
        );
        board.read_list(answer.as_bytes()).expect("a list")
    };
    assert!(listing(r#""Remote""#).openings[0].is_remote);
    assert!(listing("null").openings[0].is_remote);
    assert!(!listing(r#""Hybrid""#).openings[0].is_remote);
}

#[test]
fn a_place_without_a_region_has_no_empty_part() {
    let board = Board::new(System::SmartRecruiters, Place::Main, "nube").expect("a good name");
    let answer = r#"{"offset":0,"limit":100,"totalFound":1,"content":[
        {"id":"1","name":"Cook","location":{"country":"in","fullLocation":"Pune, , India"}}]}"#;
    let listing = board.read_list(answer.as_bytes()).expect("a list");
    assert_eq!(listing.openings[0].place, "Pune, India");
}

#[test]
fn many_places_are_cut_between_two_of_them() {
    let board = Board::new(System::Ashby, Place::Main, "nube").expect("a good name");
    let places: Vec<String> = (0..60)
        .map(|number| format!(r#"{{"location":"Town {number}"}}"#))
        .collect();
    let answer = format!(
        r#"{{"jobs":[{{"id":"a-1","title":"Cook","isRemote":true,"location":"León","secondaryLocations":[{}],
        "descriptionHtml":"<p>You cook for the team.</p>"}}]}}"#,
        places.join(",")
    );
    let posting = board
        .read_job("a-1", answer.as_bytes())
        .expect("a job")
        .expect("an open job");
    assert!(
        posting.place.starts_with("Remote; León; Town 0; Town 1;"),
        "{}",
        posting.place
    );
    assert!(posting.place.contains("; +"), "{}", posting.place);
}
