use super::*;
use crate::launcher::APPS;
use crate::system_channel::{Answer, Permission, answer};

fn decoded(message: &[u8]) -> Value {
    serde_json::from_slice(message).unwrap()
}

/// Sends `method` with `params` as the launcher app would.
fn ask(apps: &mut Apps, method: &str, params: Value) -> Answer {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    answer(&[Permission::Apps], apps, request.to_string().as_bytes())
}

fn icon() -> Value {
    json!({"x": 62, "y": 61.5, "width": 88, "height": 88})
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
        ])
    );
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
        let answer = answer(&[], &mut apps, request(method).as_bytes());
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
        let answer = answer(&[Permission::Apps], &mut apps, request(method).as_bytes());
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
        let answer = answer(&[Permission::Apps], &mut apps, message);
        let response = decoded(&answer.response);
        assert!(response["error"]["code"].is_i64(), "{response}");
        assert_eq!((answer.action, apps.slot()), (None, None));
    }
}
