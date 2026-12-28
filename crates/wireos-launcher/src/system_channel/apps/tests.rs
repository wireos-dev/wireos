use super::*;
use crate::registry::APPS;
use crate::system_channel::{Action, Answer, Permission, answer};

fn decoded(message: &[u8]) -> Value {
    serde_json::from_slice(message).unwrap()
}

/// Answers `message` from an app with `permissions`, as the service
/// does for the launcher app.
fn answered(permissions: &[Permission], apps: &mut Apps, message: &[u8]) -> Answer {
    answer(permissions, message, |_, action, params| {
        apps.handle(action, params)
    })
}

/// Sends `method` with `params` as the launcher app would.
fn ask(apps: &mut Apps, method: &str, params: Value) -> Answer {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    answered(&[Permission::Apps], apps, request.to_string().as_bytes())
}

/// The code of the error that `method` with `params` is answered with.
fn code(apps: &mut Apps, method: &str, params: Value) -> i64 {
    let before = apps.slot();
    let answer = ask(apps, method, params.clone());
    assert_eq!(answer.action, None, "{params}");
    assert!(answer.events.is_empty(), "{params}");
    assert_eq!(apps.slot(), before, "{params}");
    decoded(&answer.response)["error"]["code"]
        .as_i64()
        .unwrap_or_else(|| panic!("{method} {params} was not refused"))
}

fn icon() -> Value {
    json!({"x": 62, "y": 61.5, "width": 88, "height": 88})
}

fn open(apps: &mut Apps, id: &str) -> Answer {
    ask(apps, "apps.open", json!({"id": id, "icon": icon()}))
}

fn events(events: &[Vec<u8>]) -> Vec<(String, String)> {
    let named = |event: &Vec<u8>| {
        let event = decoded(event);
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        (text(&event["method"]), text(&event["params"]["id"]))
    };
    events.iter().map(named).collect()
}

/// Where the app `id` is in the registry.
fn index_of(id: &str) -> usize {
    APPS.iter()
        .position(|app| app.program == id)
        .expect("a registered app")
}

fn one(method: &str, id: &str) -> Vec<(String, String)> {
    vec![(method.to_owned(), id.to_owned())]
}

#[test]
fn the_list_has_the_registrys_apps_in_order() {
    let mut apps = Apps::new(APPS);
    let answer = ask(&mut apps, "apps.list", json!({}));
    assert_eq!(answer.action, None);
    let listed = decoded(&answer.response);
    assert_eq!(
        (&listed["jsonrpc"], &listed["id"]),
        (&json!("2.0"), &json!(1))
    );
    assert_eq!(
        listed["result"]["apps"],
        json!([
            {"id": "calculator", "name": "Calculator", "color": "#ff9f0a",
             "face": ["+", "\u{2212}", "\u{d7}", "\u{f7}"]},
            {"id": "cards", "name": "Cards", "color": "#3d5a80", "face": ["3D"], "folder": "Demo"},
            {"id": "controls", "name": "Controls", "color": "#5e5ce6", "face": ["\u{2261}"],
             "folder": "Demo"},
            {"id": "list", "name": "List", "color": "#30a2c7", "face": ["\u{2195}"],
             "folder": "Demo"},
            {"id": "ghostty", "name": "Terminal", "color": "#3b4252", "face": [">_"]},
        ])
    );
    // No app is open, and the list says so by saying nothing.
    assert_eq!(listed["result"].as_object().unwrap().len(), 1);
}

/// The launcher app's tests draw the home screen for the apps in
/// `apps/launcher/test/apps.json`, a list of their own, so that they do
/// not depend on the registry's apps or their order, which a user is to
/// change. Its entries have the fields this list's have, an app out of
/// a folder and an app in one alike.
#[test]
fn the_launcher_apps_tests_have_a_list_of_the_registrys_shape() {
    let fixture = include_str!("../../../../../apps/launcher/test/apps.json");
    let fixture: Value = serde_json::from_str(fixture).unwrap();
    let mut apps = Apps::new(APPS);
    let listed = decoded(&ask(&mut apps, "apps.list", json!({})).response);
    let shapes = |list: &Value| {
        let mut shapes: Vec<Vec<String>> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|app| app.as_object().unwrap().keys().cloned().collect())
            .collect();
        shapes.sort();
        shapes.dedup();
        shapes
    };
    assert_eq!(shapes(&fixture), shapes(&listed["result"]["apps"]));
}

#[test]
fn the_list_says_which_app_is_open_or_closing() {
    let mut apps = Apps::new(APPS);
    let open_app = |apps: &mut Apps| {
        let listed = decoded(&ask(apps, "apps.list", json!({})).response);
        listed["result"]["open"].clone()
    };
    open(&mut apps, "cards");
    assert_eq!(
        open_app(&mut apps),
        json!({"id": "cards", "closing": false})
    );
    apps.closing().unwrap();
    assert_eq!(open_app(&mut apps), json!({"id": "cards", "closing": true}));
    apps.closed().unwrap();
    assert_eq!(open_app(&mut apps), Value::Null);
}

#[test]
fn an_app_opens_closes_and_is_gone() {
    let mut apps = Apps::new(APPS);
    let answer = open(&mut apps, "cards");
    assert_eq!(decoded(&answer.response)["result"], json!({}));
    let at = rect(62.0, 61.5, 88.0, 88.0);
    assert_eq!(
        answer.action,
        Some(Action::Open {
            index: index_of("cards"),
            icon: at
        })
    );
    assert_eq!(events(&answer.events), one("apps.opened", "cards"));
    assert_eq!(apps.slot(), Some((1, false)));

    // Only one app is open at a time.
    assert_eq!(
        code(
            &mut apps,
            "apps.open",
            json!({"id": "list", "icon": icon()})
        ),
        -32000
    );
    // The app that is open is not opened twice: asking for it again is
    // answered as done, with no event, and says where its icon is.
    let again = open(&mut apps, "cards");
    assert_eq!(decoded(&again.response)["result"], json!({}));
    assert_eq!(
        again.action,
        Some(Action::SetIcon {
            index: index_of("cards"),
            icon: at
        })
    );
    assert!(again.events.is_empty());
    assert_eq!(apps.slot(), Some((1, false)));
    // Nothing is gone before it has closed.
    assert_eq!(apps.closed(), None);
    assert_eq!(apps.reopened(), None);

    let closing = apps.closing().unwrap();
    assert_eq!(events(&[closing]), one("apps.closing", "cards"));
    assert_eq!(apps.closing(), None, "it closes once");
    let closed = apps.closed().unwrap();
    assert_eq!(events(&[closed]), one("apps.closed", "cards"));
    assert_eq!(apps.slot(), None);
    assert_eq!((apps.closing(), apps.closed()), (None, None));
}

#[test]
fn an_app_that_is_closing_gives_way_or_opens_again() {
    let mut apps = Apps::new(APPS);
    open(&mut apps, "cards");
    apps.closing().unwrap();
    let reopened = apps.reopened().unwrap();
    assert_eq!(events(&[reopened]), one("apps.opened", "cards"));
    assert_eq!(apps.slot(), Some((1, false)));

    apps.closing().unwrap();
    let answer = open(&mut apps, "calculator");
    assert_eq!(
        events(&answer.events),
        [
            one("apps.closed", "cards"),
            one("apps.opened", "calculator")
        ]
        .concat()
    );
    assert_eq!(apps.slot(), Some((0, false)));
}

#[test]
fn opening_apps_too_often_is_refused() {
    let mut apps = Apps::new(APPS);
    for _ in 0..MAX_OPENS {
        assert!(open(&mut apps, "cards").action.is_some());
        apps.closing().unwrap();
    }
    // Refused whether an app is closing or none is there, and the
    // closing app stays.
    let params = json!({"id": "list", "icon": icon()});
    assert_eq!(code(&mut apps, "apps.open", params.clone()), -32001);
    apps.closed().unwrap();
    assert_eq!(code(&mut apps, "apps.open", params), -32001);
    // The rest is answered as ever.
    assert!(decoded(&ask(&mut apps, "apps.list", json!({})).response)["result"].is_object());
}

#[test]
fn the_icon_of_the_app_in_the_slot_can_be_moved() {
    let mut apps = Apps::new(APPS);
    let moved = json!({"id": "list", "icon": {"x": -5, "y": 0, "width": 1, "height": 100000}});
    assert_eq!(code(&mut apps, "apps.setIcon", moved.clone()), -32000);
    open(&mut apps, "list");
    let answer = ask(&mut apps, "apps.setIcon", moved.clone());
    assert_eq!(decoded(&answer.response)["result"], json!({}));
    let icon = rect(-5.0, 0.0, 1.0, 100_000.0);
    assert_eq!(
        answer.action,
        Some(Action::SetIcon {
            index: index_of("list"),
            icon
        })
    );
    assert!(answer.events.is_empty());
    // Another app's icon is not this one's, but a closing app's is.
    let other = json!({"id": "cards", "icon": icon_of(&moved)});
    assert_eq!(code(&mut apps, "apps.setIcon", other), -32000);
    apps.closing().unwrap();
    assert!(ask(&mut apps, "apps.setIcon", moved).action.is_some());
}

fn icon_of(params: &Value) -> Value {
    params["icon"].clone()
}

#[test]
fn parameters_of_the_wrong_type_or_out_of_range_are_refused() {
    let mut apps = Apps::new(APPS);
    for id in [
        json!(null),
        json!(0),
        json!(["calculator"]),
        json!({"id": "calculator"}),
        json!(""),
        json!("Calculator"),
        json!("calculator "),
        json!("launcher"),
        json!("../calculator"),
        json!("x".repeat(10_000)),
    ] {
        let params = json!({"id": id, "icon": icon()});
        assert_eq!(code(&mut apps, "apps.open", params.clone()), -32602);
        assert_eq!(code(&mut apps, "apps.setIcon", params), -32602);
    }
    for icon in [
        json!(null),
        json!("62,62,88,88"),
        json!([62, 62, 88, 88]),
        json!({}),
        json!({"x": 62, "y": 62, "width": 88}),
        json!({"x": "62", "y": 62, "width": 88, "height": 88}),
        json!({"x": "NaN", "y": 62, "width": 88, "height": 88}),
        json!({"x": null, "y": 62, "width": 88, "height": 88}),
        json!({"x": 62, "y": [62], "width": 88, "height": 88}),
        json!({"x": 62, "y": 62, "width": 0, "height": 88}),
        json!({"x": 62, "y": 62, "width": 88, "height": -88}),
        json!({"x": 62, "y": 62, "width": 0.5, "height": 88}),
        json!({"x": 100000.5, "y": 62, "width": 88, "height": 88}),
        json!({"x": 62, "y": -1e30, "width": 88, "height": 88}),
        json!({"x": 62, "y": 62, "width": 1e308, "height": 88}),
        json!({"x": 62, "y": 62, "width": 88, "height": u64::MAX}),
        json!({"x": true, "y": 62, "width": 88, "height": 88}),
    ] {
        let params = json!({"id": "calculator", "icon": icon});
        assert_eq!(code(&mut apps, "apps.open", params.clone()), -32602);
        assert_eq!(code(&mut apps, "apps.setIcon", params), -32602);
    }
    assert_eq!(code(&mut apps, "apps.open", json!({})), -32602);
    assert_eq!(
        code(&mut apps, "apps.open", json!({"icon": icon()})),
        -32602
    );
    // Parameters the method does not have are ignored.
    let extra = json!({"id": "calculator", "icon": icon(), "again": true});
    assert!(ask(&mut apps, "apps.open", extra).action.is_some());
}

#[test]
fn a_method_that_does_not_exist_and_one_not_permitted_are_not_told_apart() {
    let request = |method: &str| {
        json!({"jsonrpc": "2.0", "id": 9, "method": method, "params": {"id": "cards", "icon": icon()}})
            .to_string()
    };
    let mut apps = Apps::new(APPS);
    let mut refusals = Vec::new();
    for method in ["apps.open", "apps.list", "apps.setIcon"] {
        let answer = answered(&[], &mut apps, request(method).as_bytes());
        assert_eq!((answer.action, apps.slot()), (None, None), "{method}");
        refusals.push(answer.response);
    }
    for method in [
        "apps.close",
        "apps.",
        "apps",
        "apps.open.now",
        "apps.Open",
        "APPS.open",
        " apps.open",
        "storage.read",
        ".open",
        "",
        ".",
    ] {
        let answer = answered(&[Permission::Apps], &mut apps, request(method).as_bytes());
        assert_eq!((answer.action, apps.slot()), (None, None), "{method}");
        refusals.push(answer.response);
    }
    let first = decoded(&refusals[0]);
    assert_eq!(first["error"]["code"], -32601);
    assert_eq!(first["id"], 9);
    assert!(refusals.iter().all(|refusal| *refusal == refusals[0]));
}

#[test]
fn garbage_is_answered_and_changes_nothing() {
    let mut apps = Apps::new(APPS);
    for message in [&b"\xff\xfe"[..], b"", b"[]", b"{\"id\": 1}", b"null"] {
        let answer = answered(&[Permission::Apps], &mut apps, message);
        let response = decoded(&answer.response);
        assert!(response["error"]["code"].is_i64(), "{response}");
        assert_eq!((answer.action, apps.slot()), (None, None));
    }
}
