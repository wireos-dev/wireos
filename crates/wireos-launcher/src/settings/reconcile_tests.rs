//! What an app reads when its declaration changes from one version to the
//! next, with what the user set under the earlier one in the store: the
//! table of `docs/unified-settings.md`, "When a declaration changes".

use serde_json::{Value, json};

use super::{Change, Declaration, Settings};

/// The declaration of `notes` with `settings`.
fn version(settings: Value) -> Declaration {
    Declaration::parse(
        &json!({"app": "notes", "settings": settings}).to_string(),
        "notes",
    )
    .unwrap()
}

fn size(minimum: i64, maximum: i64, default: i64) -> Value {
    json!({"key": "fontSize", "title": "Text Size", "type": "integer",
           "minimum": minimum, "maximum": maximum, "default": default})
}

/// Settings of `first`, with `key` set to `value`, then upgraded to
/// `then`.
fn upgraded(first: Value, key: &str, value: Value, then: Value) -> Settings {
    let mut settings = Settings::in_memory(vec![version(first)]);
    settings.set("notes", key, &value).unwrap();
    settings.redeclare(vec![version(then)]);
    settings
}

fn read(settings: &Settings, key: &str) -> Option<Value> {
    settings.value("notes", key)
}

#[test]
fn a_setting_that_was_added_reads_as_its_default() {
    let flag =
        json!({"key": "spellCheck", "title": "Spelling", "type": "boolean", "default": true});
    let settings = upgraded(
        json!([size(12, 28, 16)]),
        "fontSize",
        json!(20),
        json!([size(12, 28, 16), flag]),
    );
    assert_eq!(read(&settings, "spellCheck"), Some(json!(true)));
    assert_eq!(read(&settings, "fontSize"), Some(json!(20)));
    assert!(!settings.is_set("notes", "spellCheck"));
}

#[test]
fn a_setting_that_was_removed_is_kept_unseen_and_returns_when_declared_again() {
    let flag =
        json!({"key": "spellCheck", "title": "Spelling", "type": "boolean", "default": true});
    let mut settings = upgraded(
        json!([size(12, 28, 16), flag.clone()]),
        "spellCheck",
        json!(false),
        json!([size(12, 28, 16)]),
    );
    assert_eq!(read(&settings, "spellCheck"), None);
    let values = settings.values("notes").unwrap();
    assert_eq!(values.keys().collect::<Vec<_>>(), ["fontSize"]);
    // Nor can it be set or reset while it is not declared.
    assert!(settings.set("notes", "spellCheck", &json!(true)).is_err());
    assert!(settings.reset("notes", "spellCheck").is_err());
    // Restoring the defaults leaves it too.
    assert_eq!(settings.reset_app("notes").unwrap(), []);
    settings.redeclare(vec![version(json!([size(12, 28, 16), flag]))]);
    assert_eq!(read(&settings, "spellCheck"), Some(json!(false)));
    assert!(settings.is_set("notes", "spellCheck"));
}

#[test]
fn a_number_is_clamped_into_new_bounds_not_reset() {
    let settings = upgraded(
        json!([size(12, 32, 16)]),
        "fontSize",
        json!(30),
        json!([size(12, 28, 16)]),
    );
    assert_eq!(read(&settings, "fontSize"), Some(json!(28)));
    assert!(settings.is_set("notes", "fontSize"));
    let settings = upgraded(
        json!([size(8, 32, 16)]),
        "fontSize",
        json!(9),
        json!([size(12, 28, 16)]),
    );
    assert_eq!(read(&settings, "fontSize"), Some(json!(12)));
}

#[test]
fn the_stored_number_is_untouched_so_going_back_restores_it() {
    let mut settings = upgraded(
        json!([size(12, 32, 16)]),
        "fontSize",
        json!(30),
        json!([size(12, 28, 16)]),
    );
    assert_eq!(read(&settings, "fontSize"), Some(json!(28)));
    settings.redeclare(vec![version(json!([size(12, 32, 16)]))]);
    assert_eq!(read(&settings, "fontSize"), Some(json!(30)));
}

#[test]
fn a_number_moves_to_the_nearest_step_of_a_new_step() {
    let stepped = |step: f64, minimum: f64| {
        json!([{"key": "length", "title": "Length", "type": "number",
                "minimum": minimum, "maximum": 120, "step": step, "default": minimum}])
    };
    let settings = upgraded(stepped(5.0, 0.0), "length", json!(35), stepped(15.0, 0.0));
    // 35 is 2.33 steps of 15: 30.
    assert_eq!(read(&settings, "length"), Some(json!(30.0)));
    let settings = upgraded(stepped(5.0, 0.0), "length", json!(40), stepped(15.0, 0.0));
    // 40 is 2.67 steps: 45.
    assert_eq!(read(&settings, "length"), Some(json!(45.0)));
    // Steps are counted from the minimum.
    let settings = upgraded(stepped(5.0, 0.0), "length", json!(20), stepped(10.0, 5.0));
    assert_eq!(read(&settings, "length"), Some(json!(25.0)));
    // A step past the maximum is a step back within it.
    let settings = upgraded(stepped(5.0, 0.0), "length", json!(120), stepped(50.0, 0.0));
    assert_eq!(read(&settings, "length"), Some(json!(100.0)));
}

#[test]
fn an_integer_stays_a_whole_number_when_it_is_clamped_and_stepped() {
    let stepped = json!([{"key": "fontSize", "title": "Size", "type": "integer",
                          "minimum": 12, "maximum": 28, "step": 4, "default": 16}]);
    let settings = upgraded(
        json!([size(8, 40, 16)]),
        "fontSize",
        json!(19),
        stepped.clone(),
    );
    assert_eq!(read(&settings, "fontSize"), Some(json!(20)));
    assert!(read(&settings, "fontSize").unwrap().is_i64());
    let settings = upgraded(json!([size(8, 40, 16)]), "fontSize", json!(40), stepped);
    assert_eq!(read(&settings, "fontSize"), Some(json!(28)));
}

#[test]
fn a_choice_that_was_taken_away_reads_as_the_default_and_is_kept() {
    let starts = |values: Value| json!([{"key": "start", "title": "Start", "type": "string", "enum": values, "default": "title"}]);
    let mut settings = upgraded(
        starts(json!(["title", "heading", "body"])),
        "start",
        json!("body"),
        starts(json!(["title", "heading"])),
    );
    assert_eq!(read(&settings, "start"), Some(json!("title")));
    assert!(!settings.is_set("notes", "start"));
    settings.redeclare(vec![version(starts(json!(["title", "heading", "body"])))]);
    assert_eq!(read(&settings, "start"), Some(json!("body")));
}

#[test]
fn a_string_longer_than_a_new_max_length_reads_as_the_default_and_is_kept() {
    let field = |most: u64| json!([{"key": "signature", "title": "Signature", "type": "string", "maxLength": most, "default": ""}]);
    let mut settings = upgraded(field(20), "signature", json!("Best regards"), field(4));
    assert_eq!(read(&settings, "signature"), Some(json!("")));
    settings.redeclare(vec![version(field(20))]);
    assert_eq!(read(&settings, "signature"), Some(json!("Best regards")));
    // Characters are counted, not bytes.
    let settings = upgraded(field(20), "signature", json!("ééé"), field(3));
    assert_eq!(read(&settings, "signature"), Some(json!("ééé")));
}

#[test]
fn a_setting_whose_type_changed_reads_as_the_default_and_is_kept() {
    let as_kind = |kind: &str, default: Value| json!([{"key": "start", "title": "Start", "type": kind, "default": default}]);
    let mut settings = upgraded(
        as_kind("boolean", json!(false)),
        "start",
        json!(true),
        as_kind("string", json!("title")),
    );
    assert_eq!(read(&settings, "start"), Some(json!("title")));
    settings.redeclare(vec![version(as_kind("boolean", json!(false)))]);
    assert_eq!(read(&settings, "start"), Some(json!(true)));
    // A number that was not whole, under an integer: another type.
    let settings = upgraded(
        as_kind("number", json!(1)),
        "start",
        json!(2.5),
        as_kind("integer", json!(1)),
    );
    assert_eq!(read(&settings, "start"), Some(json!(1)));
    assert!(!settings.is_set("notes", "start"));
    // A whole number under a number stays.
    let settings = upgraded(
        as_kind("integer", json!(1)),
        "start",
        json!(3),
        as_kind("number", json!(1)),
    );
    assert_eq!(read(&settings, "start"), Some(json!(3.0)));
    // A number, under a string.
    let settings = upgraded(
        as_kind("integer", json!(1)),
        "start",
        json!(3),
        as_kind("string", json!("")),
    );
    assert_eq!(read(&settings, "start"), Some(json!("")));
}

#[test]
fn a_new_default_is_read_only_by_a_user_who_did_not_set_it() {
    let mut never = Settings::in_memory(vec![version(json!([size(12, 28, 16)]))]);
    never.redeclare(vec![version(json!([size(12, 28, 18)]))]);
    assert_eq!(read(&never, "fontSize"), Some(json!(18)));
    // One who set it, even to the old default, keeps what they set.
    let settings = upgraded(
        json!([size(12, 28, 16)]),
        "fontSize",
        json!(16),
        json!([size(12, 28, 18)]),
    );
    assert_eq!(read(&settings, "fontSize"), Some(json!(16)));
    let settings = upgraded(
        json!([size(12, 28, 16)]),
        "fontSize",
        json!(22),
        json!([size(12, 28, 18)]),
    );
    assert_eq!(read(&settings, "fontSize"), Some(json!(22)));
}

#[test]
fn setting_replaces_and_resetting_removes() {
    let mut settings = Settings::in_memory(vec![version(json!([size(12, 28, 16)]))]);
    let change = settings.set("notes", "fontSize", &json!(20)).unwrap();
    assert_eq!(
        change,
        Some(Change {
            app: "notes".to_owned(),
            key: "fontSize".to_owned(),
            value: json!(20)
        })
    );
    // The same value again changes nothing an app reads.
    assert_eq!(settings.set("notes", "fontSize", &json!(20)).unwrap(), None);
    settings.set("notes", "fontSize", &json!(24)).unwrap();
    assert_eq!(read(&settings, "fontSize"), Some(json!(24)));
    let reset = settings.reset("notes", "fontSize").unwrap().unwrap();
    assert_eq!(reset.value, json!(16));
    assert!(!settings.is_set("notes", "fontSize"));
    // Removed: a new default is read after it.
    settings.redeclare(vec![version(json!([size(12, 28, 14)]))]);
    assert_eq!(read(&settings, "fontSize"), Some(json!(14)));
    assert_eq!(settings.reset("notes", "fontSize").unwrap(), None);
}

#[test]
fn restoring_defaults_resets_every_setting_of_the_app_and_no_other() {
    let flag =
        json!({"key": "spellCheck", "title": "Spelling", "type": "boolean", "default": true});
    let mut settings = Settings::in_memory(vec![
        version(json!([size(12, 28, 16), flag])),
        Declaration::parse(
            &json!({"app": "calendar", "settings": [size(12, 28, 16)]}).to_string(),
            "calendar",
        )
        .unwrap(),
    ]);
    settings.set("notes", "fontSize", &json!(20)).unwrap();
    settings.set("notes", "spellCheck", &json!(false)).unwrap();
    settings.set("calendar", "fontSize", &json!(22)).unwrap();
    let changes = settings.reset_app("notes").unwrap();
    let keys: Vec<&str> = changes.iter().map(|change| change.key.as_str()).collect();
    assert_eq!(keys, ["fontSize", "spellCheck"]);
    assert_eq!(read(&settings, "fontSize"), Some(json!(16)));
    assert_eq!(read(&settings, "spellCheck"), Some(json!(true)));
    assert_eq!(settings.value("calendar", "fontSize"), Some(json!(22)));
    assert!(settings.reset_app("reminders").is_err());
}

#[test]
fn a_value_out_of_bounds_or_of_another_type_is_refused_when_set() {
    let mut settings = Settings::in_memory(vec![version(json!([
        size(12, 28, 16),
        {"key": "length", "title": "Length", "type": "number", "minimum": 0, "maximum": 2, "step": 0.1, "default": 1},
        {"key": "start", "title": "Start", "type": "string", "enum": ["title", "body"], "default": "title"},
        {"key": "name", "title": "Name", "type": "string", "maxLength": 8, "default": ""},
        {"key": "on", "title": "On", "type": "boolean", "default": true},
    ]))]);
    let refused = |settings: &mut Settings, key: &str, value: Value| {
        settings
            .set("notes", key, &value)
            .expect_err(&format!("{key} = {value}"))
    };
    assert_eq!(
        refused(&mut settings, "fontSize", json!(29)),
        "fontSize: more than the maximum"
    );
    assert_eq!(
        refused(&mut settings, "fontSize", json!(11)),
        "fontSize: less than the minimum"
    );
    assert_eq!(
        refused(&mut settings, "fontSize", json!(16.5)),
        "fontSize: not a whole number"
    );
    assert_eq!(
        refused(&mut settings, "fontSize", json!("16")),
        "fontSize: not a whole number"
    );
    assert_eq!(
        refused(&mut settings, "length", json!(0.15)),
        "length: not a whole number of steps"
    );
    // 0.3 is not exactly three steps of 0.1 in binary; it is taken as them.
    assert!(settings.set("notes", "length", &json!(0.3)).is_ok());
    assert_eq!(
        refused(&mut settings, "start", json!("heading")),
        "start: not one of the choices"
    );
    assert_eq!(
        refused(&mut settings, "name", json!("123456789")),
        "name: longer than its maxLength"
    );
    assert_eq!(refused(&mut settings, "on", json!(1)), "on: not a boolean");
    assert_eq!(
        refused(&mut settings, "on", json!(null)),
        "on: not a boolean"
    );
    assert_eq!(
        refused(&mut settings, "other", json!(1)),
        "notes has no setting other"
    );
    assert!(settings.set("calendar", "fontSize", &json!(16)).is_err());
    assert_eq!(read(&settings, "fontSize"), Some(json!(16)));
}

#[test]
fn a_string_with_a_newline_or_a_control_character_is_refused_when_set() {
    let mut settings = Settings::in_memory(vec![version(json!([
        {"key": "name", "title": "Name", "type": "string", "default": ""},
    ]))]);
    for value in [
        "a\nb",
        "a\rb",
        "tab\t",
        "nul\0",
        "esc\u{1b}[2J",
        "del\u{7f}",
        "c1\u{85}",
        "ls\u{2028}",
    ] {
        let error = settings.set("notes", "name", &json!(value)).unwrap_err();
        assert_eq!(error, "name: it has a control character", "{value:?}");
    }
    let long = "x".repeat(1025);
    assert_eq!(
        settings.set("notes", "name", &json!(long)).unwrap_err(),
        "name: longer than 1024 bytes"
    );
    assert!(
        settings
            .set("notes", "name", &json!("x".repeat(1024)))
            .is_ok()
    );
    assert!(
        settings
            .set("notes", "name", &json!("Ünïcödé, quotes \" and \\"))
            .is_ok()
    );
}

/// SplitMix64, for the declarations of the next test, from a fixed seed
/// so that a failure is the same on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }

    /// A number of `scale`, whole or not, negative or not.
    fn number(&mut self, scale: u64, whole: bool) -> f64 {
        let number = self.below(2 * scale) as f64 - scale as f64;
        if whole { number } else { number / 8.0 }
    }
}

/// A number setting `fontSize` with random bounds and step, each left out
/// now and then, and a default that they admit.
fn random_number(random: &mut Random) -> Value {
    let integer = random.below(2) == 0;
    let minimum = (random.below(4) > 0).then(|| random.number(100, integer));
    let maximum =
        (random.below(4) > 0).then(|| minimum.unwrap_or(0.0) + random.number(100, integer).abs());
    let step = (random.below(2) == 0).then(|| {
        let step = random.number(10, integer).abs();
        if step == 0.0 { 1.0 } else { step }
    });
    // The minimum, or zero, is always a whole number of steps from where
    // the steps start.
    let default = minimum.unwrap_or(0.0);
    // A whole number in JSON is written without a fraction.
    let written = |number: f64| {
        if integer {
            json!(number as i64)
        } else {
            json!(number)
        }
    };
    let mut setting = json!({"key": "fontSize", "title": "Size", "default": written(default),
        "type": if integer { "integer" } else { "number" }});
    for (name, bound) in [("minimum", minimum), ("maximum", maximum), ("step", step)] {
        if let Some(bound) = bound {
            setting[name] = written(bound);
        }
    }
    setting
}

/// Whatever number was stored, and however the declaration changed since,
/// the app reads a value that the declaration it has now admits, and
/// that reads as itself once it is set.
#[test]
fn what_is_read_after_any_change_of_bounds_is_admitted_by_them() {
    /// Picked: many pairs of declarations, in well under a second.
    const CASES: usize = 2_000;
    let mut random = Random(0x5e77_1495);
    let any = json!({"key": "fontSize", "title": "Size", "type": "number", "default": 0});
    for case in 0..CASES {
        let then = random_number(&mut random);
        let text = json!({"app": "notes", "settings": [then]}).to_string();
        let declaration = Declaration::parse(&text, "notes")
            .unwrap_or_else(|why| panic!("case {case}: {text}: {why}"));
        let stored = match random.below(3) {
            0 => json!(random.number(1_000, true) as i64),
            1 => json!(random.number(1_000, false)),
            _ => json!(u64::MAX),
        };
        let mut settings = Settings::in_memory(vec![version(json!([any]))]);
        settings.set("notes", "fontSize", &stored).unwrap();
        settings.redeclare(vec![declaration]);
        let seen = read(&settings, "fontSize").unwrap();
        settings
            .set("notes", "fontSize", &seen)
            .unwrap_or_else(|why| panic!("case {case}: {then} read {stored} as {seen}: {why}"));
        assert_eq!(
            read(&settings, "fontSize"),
            Some(seen),
            "case {case}: {then}"
        );
    }
}
