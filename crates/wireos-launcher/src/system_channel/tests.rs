use super::*;

fn parsed(message: &str) -> Result<Request, (Option<i64>, Failure)> {
    parse(message.as_bytes())
}

/// The `id` and the code that `message` is answered with.
fn refused(message: &str) -> (Option<i64>, i32) {
    let (id, failure) = parsed(message).expect_err(message);
    (id, failure.code)
}

fn decoded(message: &[u8]) -> Value {
    serde_json::from_slice(message).unwrap()
}

#[test]
fn a_request_is_parsed() {
    let request = parsed(
        r#"{"jsonrpc": "2.0", "id": 7, "method": "apps.open", "params": {"id": "calculator"}}"#,
    )
    .unwrap();
    assert_eq!(request.id, 7);
    assert_eq!(request.method, "apps.open");
    assert_eq!(request.params["id"], "calculator");
    // Parameters may be left out, and an id may be negative.
    let request = parsed(r#"{"jsonrpc": "2.0", "id": -1, "method": "apps.list"}"#).unwrap();
    assert_eq!((request.id, request.params.len()), (-1, 0));
}

#[test]
fn what_is_not_json_is_a_parse_error() {
    let deep = "[".repeat(100_000);
    for message in [
        "",
        "{",
        "nonsense",
        "{\"jsonrpc\": \"2.0\", \"id\": 1, \"method\": \"apps.list\"} trailing",
        r#"{"jsonrpc": "2.0", "id": NaN, "method": "apps.list"}"#,
        r#"{"jsonrpc": "2.0", "id": Infinity, "method": "apps.list"}"#,
        r#"{"jsonrpc": "2.0", "id": 1e999, "method": "apps.list"}"#,
        r#"{'jsonrpc': '2.0'}"#,
        &deep,
    ] {
        assert_eq!(refused(message), (None, PARSE_ERROR), "{message:.40}");
    }
    assert_eq!(parse(&[0xff, 0xfe, 0x00]).unwrap_err().1.code, PARSE_ERROR);
    assert_eq!(parse(b"\"\xc3\x28\"").unwrap_err().1.code, PARSE_ERROR);
}

#[test]
fn json_that_is_not_a_request_is_an_invalid_request() {
    for message in [
        "null",
        "1",
        "\"apps.list\"",
        "[]",
        // A batch.
        r#"[{"jsonrpc": "2.0", "id": 1, "method": "apps.list"}]"#,
        "{}",
        r#"{"id": 1, "method": "apps.list"}"#,
        r#"{"jsonrpc": "1.0", "id": 1, "method": "apps.list"}"#,
        r#"{"jsonrpc": 2.0, "id": 1, "method": "apps.list"}"#,
        r#"{"jsonrpc": "2.0", "id": 1}"#,
        r#"{"jsonrpc": "2.0", "id": 1, "method": 5}"#,
        r#"{"jsonrpc": "2.0", "id": 1, "method": null}"#,
        // A response, which an app has nothing to give.
        r#"{"jsonrpc": "2.0", "id": 1, "result": {}}"#,
    ] {
        assert_eq!(refused(message).1, INVALID_REQUEST, "{message}");
    }
    // The answer carries the id where the message had a usable one.
    assert_eq!(refused(r#"{"jsonrpc": "2.0", "id": 4}"#).0, Some(4));
    assert_eq!(refused(r#"{"id": 4, "method": "apps.list"}"#).0, Some(4));
}

#[test]
fn an_id_must_be_a_whole_number() {
    for id in [
        "null",
        "\"1\"",
        "1.5",
        "1.0",
        "1e3",
        "true",
        "[1]",
        "{}",
        "9007199254740992",
        "-9007199254740992",
        "18446744073709551616",
        "123456789012345678901234567890",
    ] {
        let message = format!(r#"{{"jsonrpc": "2.0", "id": {id}, "method": "apps.list"}}"#);
        assert_eq!(refused(&message), (None, INVALID_REQUEST), "{id}");
    }
    // A notification, which an app does not send.
    let notification = r#"{"jsonrpc": "2.0", "method": "apps.list"}"#;
    assert_eq!(refused(notification), (None, INVALID_REQUEST));
    let largest = r#"{"jsonrpc": "2.0", "id": 9007199254740991, "method": "apps.list"}"#;
    assert_eq!(parsed(largest).unwrap().id, MAX_ID);
}

#[test]
fn parameters_must_be_given_by_name() {
    for params in ["[]", "[1, 2]", "null", "\"id\"", "5", "false"] {
        let message =
            format!(r#"{{"jsonrpc": "2.0", "id": 3, "method": "apps.open", "params": {params}}}"#);
        assert_eq!(refused(&message), (Some(3), INVALID_PARAMS), "{params}");
    }
}

#[test]
fn responses_and_events_are_json_rpc() {
    assert_eq!(
        decoded(&result(1, json!({}))),
        json!({"jsonrpc": "2.0", "id": 1, "result": {}})
    );
    let failure = Failure::new(REFUSED, "apps.open: an app is open already");
    assert_eq!(
        decoded(&error(Some(2), &failure)),
        json!({"jsonrpc": "2.0", "id": 2, "error": {
            "code": -32000, "message": "apps.open: an app is open already"}})
    );
    // Without a usable id, the answer's is null.
    let answer = decoded(&error(None, &Failure::new(PARSE_ERROR, "not JSON")));
    assert_eq!(answer["id"], Value::Null);
    let event = decoded(&event("apps.closing", json!({"id": "calculator"})));
    assert_eq!(
        event,
        json!({"jsonrpc": "2.0", "method": "apps.closing", "params": {"id": "calculator"}})
    );
    assert!(event.get("id").is_none());
}
