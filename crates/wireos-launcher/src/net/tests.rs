use std::time::{Duration, Instant};

use serde_json::json;

use super::*;

fn params(url: &str, kind: &str) -> Map<String, Value> {
    json!({"url": url, "as": kind}).as_object().unwrap().clone()
}

fn fetch(url: &str) -> Fetch {
    parse_fetch(&params(url, "text")).unwrap()
}

fn hosts() -> Vec<String> {
    vec![
        "api.open-meteo.com".into(),
        "gibs.earthdata.nasa.gov".into(),
    ]
}

#[test]
fn only_https_urls_of_host_names_on_port_443_are_taken() {
    let taken = fetch("https://API.open-meteo.com:443/v1/forecast?latitude=37.62");
    assert_eq!(taken.host, "api.open-meteo.com");
    assert_eq!(taken.kind, "text");
    for url in [
        "http://api.open-meteo.com/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://user:pw@api.open-meteo.com/",
        "https://api.open-meteo.com:8080/",
        "https://localhost/",
        "https://api.open-meteo.com/a b",
        "ftp://example.com/",
    ] {
        assert!(parse_fetch(&params(url, "text")).is_err(), "{url}");
    }
    assert!(parse_fetch(&params("https://api.open-meteo.com/", "video")).is_err());
    let long = format!("https://api.open-meteo.com/{}", "a".repeat(MAX_URL_LENGTH));
    assert!(parse_fetch(&params(&long, "text")).is_err());
}

#[test]
fn a_host_is_asked_about_once_and_the_answer_is_kept_for_the_session() {
    let mut net = Net::default();
    let now = Instant::now();
    let first = fetch("https://api.open-meteo.com/v1/forecast");
    assert_eq!(net.decide(3, &hosts(), &first, true, now), Decision::Ask);
    net.asking.push_back(Waiting {
        index: 3,
        id: 1,
        fetch: first.clone(),
    });
    net.asking.push_back(Waiting {
        index: 3,
        id: 2,
        fetch: first.clone(),
    });
    let answered = net.answer(true);
    assert_eq!(answered.iter().map(|w| w.id).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(net.decide(3, &hosts(), &first, true, now), Decision::Fetch);
    // Kept apps are not asked, but what was allowed holds for them.
    assert_eq!(net.decide(3, &hosts(), &first, false, now), Decision::Fetch);
    // Another app is asked for itself.
    assert_eq!(net.decide(4, &hosts(), &first, true, now), Decision::Ask);
}

#[test]
fn a_refused_host_stays_refused_and_an_undeclared_one_is_never_asked_about() {
    let mut net = Net::default();
    let now = Instant::now();
    let gibs = fetch("https://gibs.earthdata.nasa.gov/wms");
    assert_eq!(net.decide(1, &hosts(), &gibs, true, now), Decision::Ask);
    net.asking.push_back(Waiting {
        index: 1,
        id: 1,
        fetch: gibs.clone(),
    });
    net.answer(false);
    assert!(
        matches!(net.decide(1, &hosts(), &gibs, true, now), Decision::Refuse(why) if why.contains("did not allow"))
    );
    let other = fetch("https://evil.example.com/");
    assert!(
        matches!(net.decide(1, &hosts(), &other, true, now), Decision::Refuse(why) if why.contains("not a host this app declared"))
    );
    // Not in front, and never asked: refused, not asked.
    let meteo = fetch("https://api.open-meteo.com/");
    assert!(matches!(
        net.decide(1, &hosts(), &meteo, false, now),
        Decision::Refuse(_)
    ));
}

#[test]
fn fetches_are_limited_at_once_and_in_a_minute() {
    let mut net = Net::default();
    let now = Instant::now();
    let meteo = fetch("https://api.open-meteo.com/");
    net.asking.push_back(Waiting {
        index: 0,
        id: 0,
        fetch: meteo.clone(),
    });
    net.answer(true);
    for id in 0..MAX_PENDING_PER_APP {
        assert_eq!(net.decide(0, &hosts(), &meteo, true, now), Decision::Fetch);
        net.start(Waiting {
            index: 0,
            id: id as i64,
            fetch: meteo.clone(),
        });
    }
    assert!(
        matches!(net.decide(0, &hosts(), &meteo, true, now), Decision::Refuse(why) if why.contains("at once"))
    );
    net.fetching.clear();
    for _ in MAX_PENDING_PER_APP..MAX_PER_MINUTE {
        assert_eq!(net.decide(0, &hosts(), &meteo, true, now), Decision::Fetch);
    }
    assert!(
        matches!(net.decide(0, &hosts(), &meteo, true, now), Decision::Refuse(why) if why.contains("a minute"))
    );
    let later = now + Duration::from_secs(61);
    assert_eq!(
        net.decide(0, &hosts(), &meteo, true, later),
        Decision::Fetch
    );
}

#[test]
fn an_app_replaced_at_its_place_loses_what_it_was_allowed() {
    let mut net = Net::default();
    let now = Instant::now();
    let meteo = fetch("https://api.open-meteo.com/");
    net.asking.push_back(Waiting {
        index: 2,
        id: 0,
        fetch: meteo.clone(),
    });
    net.answer(true);
    net.start(Waiting {
        index: 2,
        id: 5,
        fetch: meteo.clone(),
    });
    net.forget(2);
    assert!(net.fetching.is_empty());
    assert_eq!(net.decide(2, &hosts(), &meteo, true, now), Decision::Ask);
}
