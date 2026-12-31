use std::time::{Duration, Instant};

use serde_json::json;
use viewwire_sdk::{
    LayerId, PointerEvent, PointerPhase, Props, SceneGraphApp, SceneProxy, Text, hex, rect,
};

use super::*;
use crate::service::Started;

#[test]
fn a_spec_is_checked_before_it_is_on_the_home_screen() {
    let good = json!({"name": "Tip Calculator", "icon": "%", "color": "#2f6fde", "hosts": ["api.open-meteo.com"]});
    let spec = AppSpec::parse(&good, &["Calendar"]).unwrap();
    assert_eq!(spec.name, "Tip Calculator");
    assert_eq!(spec.color, 0x2f6fde);
    assert_eq!(spec.hosts, ["api.open-meteo.com"]);
    // Symbols drawn as text, which are not emoji, are icons.
    for icon in ["\u{2713}", "\u{2605}", "\u{263e}", "Tc"] {
        let args = json!({"name": "Tips", "icon": icon, "color": "#2f6fde"});
        assert!(AppSpec::parse(&args, &[]).is_ok(), "{icon}");
    }
    let bad = [
        (
            json!({"name": "", "icon": "%", "color": "#2f6fde"}),
            "the name",
        ),
        (
            json!({"name": "A very long name of an app", "icon": "%", "color": "#2f6fde"}),
            "the name",
        ),
        (
            json!({"name": "Ti\u{202e}p", "icon": "%", "color": "#2f6fde"}),
            "the name",
        ),
        (
            json!({"name": "Settings", "icon": "%", "color": "#2f6fde"}),
            "choose another",
        ),
        (
            json!({"name": "calendar", "icon": "%", "color": "#2f6fde"}),
            "choose another",
        ),
        (
            json!({"name": "Tips", "icon": "abc", "color": "#2f6fde"}),
            "the icon",
        ),
        (
            json!({"name": "Tips", "icon": "\u{1f600}", "color": "#2f6fde"}),
            "an emoji",
        ),
        (
            json!({"name": "Tips", "icon": "\u{2600}", "color": "#2f6fde"}),
            "drawn as one",
        ),
        (
            json!({"name": "Tips", "icon": "\u{2605}\u{fe0f}", "color": "#2f6fde"}),
            "U+FE0F",
        ),
        (
            json!({"name": "Tips", "icon": "%", "color": "2f6fde"}),
            "#rrggbb",
        ),
        (
            json!({"name": "Tips", "icon": "%", "color": "#ffffff"}),
            "too light",
        ),
        (
            json!({"name": "Tips", "icon": "%", "color": "#2f6fde", "hosts": ["127.0.0.1"]}),
            "not a host",
        ),
        (
            json!({"name": "Tips", "icon": "%", "color": "#2f6fde", "hosts": ["localhost"]}),
            "not a host",
        ),
        (
            json!({"name": "Tips", "icon": "%", "color": "#2f6fde", "hosts": "a.com"}),
            "hosts is",
        ),
    ];
    for (args, expected) in bad {
        let error = AppSpec::parse(&args, &["Calendar"]).unwrap_err();
        assert!(error.contains(expected), "{args}: {error}");
    }
}

#[test]
fn a_host_is_a_name_and_never_an_address() {
    for good in ["api.open-meteo.com", "gibs.earthdata.nasa.gov", "a-b.c1.io"] {
        assert!(host_ok(good), "{good}");
    }
    for bad in [
        "localhost",
        "10.0.0.1",
        "169.254.169.254",
        "[::1]",
        "a..com",
        "-a.com",
        "a.com:8080",
        "user@a.com",
        "A.com",
        "",
    ] {
        assert!(!host_ok(bad), "{bad}");
    }
}

#[test]
fn a_generated_entry_has_no_permission_but_the_network_through_the_system() {
    let spec = AppSpec::parse(
        &json!({"name": "Tips", "icon": "%", "color": "#2f6fde"}),
        &[],
    )
    .unwrap();
    let entry = spec.entry("generated-1".to_owned(), Path::new("/tmp/x.js"));
    assert_eq!(entry.permissions, [Permission::Net]);
    assert_eq!(entry.id(), "generated-1");
    assert!(matches!(entry.kind, Kind::Generated { bundle } if bundle == "/tmp/x.js"));
}

/// An app that shows a count, which a tap adds one to.
struct Counting {
    root: Option<LayerId>,
    label: Option<LayerId>,
    count: u32,
}

impl SceneGraphApp for Counting {
    fn start(&mut self, ui: &mut SceneProxy) {
        let (width, height) = ui.viewport();
        let root = ui.create_layer(
            Props::new()
                .frame(rect(0.0, 0.0, width, height))
                .background_color(hex(0x101418)),
        );
        let label = ui.create_layer(
            Props::new()
                .frame(rect(10.0, 10.0, 200.0, 40.0))
                .text(Text::new("Count 0")),
        );
        ui.set_children(root, &[label]);
        ui.set_root(root);
        self.root = Some(root);
        self.label = Some(label);
    }

    fn pointer(&mut self, ui: &mut SceneProxy, event: &PointerEvent) {
        if event.phase == PointerPhase::Up {
            self.count += 1;
            let text = Text::new(&format!("Count {}", self.count));
            ui.set(self.label.expect("started"), Props::new().text(text));
        }
    }
}

/// Builds with shell commands that write a bundle, and starts the
/// counting app for any entry.
struct FakeStart {
    fail_check: bool,
}

impl Start for FakeStart {
    fn start(&mut self, _entry: &RegisteredApp) -> io::Result<Started> {
        Ok(Started {
            app: Box::new(Counting {
                root: None,
                label: None,
                count: 0,
            }),
            system: None,
            log: None,
        })
    }

    fn build_step(&mut self, src: &Path, out: &Path, step: BuildStep) -> io::Result<Step> {
        let mut command = std::process::Command::new("sh");
        let script = match step {
            BuildStep::TypeCheck if self.fail_check => {
                "echo 'src/main.ts(1,7): error TS2322: no'; exit 2".to_owned()
            }
            BuildStep::TypeCheck => format!("test -f {}/main.ts", src.display()),
            BuildStep::Bundle => format!("cp {0}/main.ts {1}/app.js", src.display(), out.display()),
        };
        command.args(["-c", &script]);
        Ok(Step {
            name: if step == BuildStep::TypeCheck {
                "tsc"
            } else {
                "bun build"
            },
            command,
            cgroup: None,
        })
    }
}

fn wait(generator: &mut Generator, start: &mut dyn Start) -> Value {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(result) = generator.poll(start) {
            return result;
        }
        assert!(Instant::now() < deadline, "the build did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn text_of(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

#[test]
fn an_app_is_written_built_tried_and_finished() {
    let mut start = FakeStart { fail_check: false };
    let mut generator = Generator::new().unwrap();
    let call = |generator: &mut Generator, start: &mut FakeStart, tool, args: Value| {
        generator.call(start, Field::Home, tool, &args, &["Calendar"])
    };
    // Nothing to finish before a build.
    let Reply::Now(result) = call(
        &mut generator,
        &mut start,
        Tool::Finish,
        json!({"name": "C", "icon": "C", "color": "#203040"}),
    ) else {
        panic!("finish answers at once")
    };
    assert!(text_of(&result).contains("build_and_try first"));
    let Reply::Now(result) = call(
        &mut generator,
        &mut start,
        Tool::WriteFile,
        json!({"path": "src/main.ts", "content": "app"}),
    ) else {
        panic!()
    };
    assert_eq!(result["isError"], false);
    let actions = json!({"actions": [{"kind": "tap", "text": "Count 0"}, {"kind": "tap", "text": "nowhere"}]});
    assert!(matches!(
        call(&mut generator, &mut start, Tool::BuildAndTry, actions),
        Reply::Later
    ));
    assert!(generator.is_running());
    let result = wait(&mut generator, &mut start);
    let text = text_of(&result);
    assert_eq!(result["isError"], false, "{text}");
    assert!(text.contains("The app started and ran"), "{text}");
    assert!(text.contains("text \"Count 0\""), "{text}");
    assert!(text.contains("text \"Count 1\""), "{text}");
    assert!(text.contains("no text \"nowhere\" was drawn"), "{text}");
    let Reply::Finish {
        spec,
        bundle,
        replaces,
    } = call(
        &mut generator,
        &mut start,
        Tool::Finish,
        json!({"name": "Counter", "icon": "C", "color": "#203040"}),
    )
    else {
        panic!("finish puts the app on the home screen")
    };
    assert_eq!(spec.name, "Counter");
    assert_eq!(replaces, None);
    assert_eq!(std::fs::read_to_string(&bundle).unwrap(), "app");
    assert_eq!(generator.replaces(Field::Home), None);
    generator.finished(Field::Home, 9, spec, bundle);
    assert_eq!(generator.next_program(), "generated-2");
    // A change must be built again before it replaces the app.
    call(
        &mut generator,
        &mut start,
        Tool::EditFile,
        json!({"path": "src/main.ts", "old_text": "app", "new_text": "app 2"}),
    );
    let Reply::Now(result) = call(
        &mut generator,
        &mut start,
        Tool::Finish,
        json!({"name": "Counter", "icon": "C", "color": "#203040"}),
    ) else {
        panic!()
    };
    assert_eq!(result["isError"], true);
    call(&mut generator, &mut start, Tool::BuildAndTry, json!({}));
    wait(&mut generator, &mut start);
    let Reply::Finish { replaces, .. } = call(
        &mut generator,
        &mut start,
        Tool::Finish,
        json!({"name": "Counter", "icon": "C", "color": "#203040"}),
    ) else {
        panic!()
    };
    assert_eq!(replaces, Some(9));
}

#[test]
fn edit_file_makes_several_replacements_or_none() {
    let mut start = FakeStart { fail_check: false };
    let mut generator = Generator::new().unwrap();
    let mut call = |tool, args: Value| -> Value {
        match generator.call(&mut start, Field::Home, tool, &args, &[]) {
            Reply::Now(result) => result,
            _ => panic!("{tool:?} answers at once"),
        }
    };
    let read = json!({"path": "src/main.ts"});
    call(
        Tool::WriteFile,
        json!({"path": "src/main.ts", "content": "a 1\nb 1\n"}),
    );
    let result = call(
        Tool::EditFile,
        json!({"path": "src/main.ts", "edits": [
            {"old_text": "a 1", "new_text": "a 2"},
            {"old_text": "b 1", "new_text": "b 2"},
        ]}),
    );
    assert_eq!(text_of(&result), "edited src/main.ts: 2 replacements");
    assert_eq!(text_of(&call(Tool::ReadFile, read.clone())), "a 2\nb 2\n");
    // The single form still works.
    let result = call(
        Tool::EditFile,
        json!({"path": "src/main.ts", "old_text": "a 2", "new_text": "a 3"}),
    );
    assert_eq!(text_of(&result), "edited src/main.ts");
    // Refused whole: the first replacement, which applies, is not made.
    let refused = [
        json!({"path": "src/main.ts", "edits": [
            {"old_text": "a 3", "new_text": "a 4"},
            {"old_text": "c", "new_text": "d"},
        ]}),
        json!({"path": "src/main.ts", "edits": [{"old_text": "a 3"}]}),
        json!({"path": "src/main.ts", "edits": "a 3"}),
        json!({"path": "src/main.ts", "edits": []}),
        json!({"path": "src/main.ts", "edits": vec![json!({"old_text": "a", "new_text": "a"}); files::MAX_EDITS + 1]}),
        json!({"path": "src/main.ts", "old_text": "a 3", "new_text": "a 4",
               "edits": [{"old_text": "b 2", "new_text": "b 3"}]}),
        json!({"edits": [{"old_text": "a 3", "new_text": "a 4"}]}),
    ];
    for args in refused {
        let result = call(Tool::EditFile, args.clone());
        assert_eq!(result["isError"], true, "{args}");
        assert_eq!(
            text_of(&call(Tool::ReadFile, read.clone())),
            "a 3\nb 2\n",
            "{args}"
        );
    }
}

#[test]
fn the_compilers_errors_are_the_models_to_read() {
    let mut start = FakeStart { fail_check: true };
    let mut generator = Generator::new().unwrap();
    generator.call(
        &mut start,
        Field::Home,
        Tool::WriteFile,
        &json!({"path": "src/main.ts", "content": "x"}),
        &[],
    );
    generator.call(&mut start, Field::Home, Tool::BuildAndTry, &json!({}), &[]);
    let result = wait(&mut generator, &mut start);
    assert_eq!(result["isError"], true);
    assert!(text_of(&result).contains("tsc failed"));
    assert!(text_of(&result).contains("TS2322"));
    // A build that failed lets nothing be finished.
    let Reply::Now(result) = generator.call(
        &mut start,
        Field::Home,
        Tool::Finish,
        &json!({"name": "X", "icon": "X", "color": "#203040"}),
        &[],
    ) else {
        panic!()
    };
    assert_eq!(result["isError"], true);
}

#[test]
fn a_build_needs_the_entry_and_one_runs_at_a_time() {
    let mut start = FakeStart { fail_check: false };
    let mut generator = Generator::new().unwrap();
    let Reply::Now(result) =
        generator.call(&mut start, Field::Home, Tool::BuildAndTry, &json!({}), &[])
    else {
        panic!()
    };
    assert!(text_of(&result).contains("there is no src/main.ts"));
    generator.call(
        &mut start,
        Field::Home,
        Tool::WriteFile,
        &json!({"path": "src/main.ts", "content": "x"}),
        &[],
    );
    generator.call(&mut start, Field::Home, Tool::BuildAndTry, &json!({}), &[]);
    let Reply::Now(result) = generator.call(
        &mut start,
        Field::Home,
        Tool::WriteFile,
        &json!({"path": "src/main.ts", "content": "y"}),
        &[],
    ) else {
        panic!()
    };
    assert!(text_of(&result).contains("a build runs"));
    wait(&mut generator, &mut start);
}

#[test]
fn the_work_directory_is_private_and_goes_with_the_generator() {
    use std::os::unix::fs::PermissionsExt;
    let generator = Generator::new().unwrap();
    let path = generator.work.path().to_owned();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    drop(generator);
    assert!(!path.exists());
}

/// Writes `content` as the entry in `field`, builds and tries it, and
/// finishes it as Counter.
fn make(generator: &mut Generator, start: &mut FakeStart, field: Field, content: &str) -> Reply {
    let edit = json!({"path": "src/main.ts", "content": content});
    generator.call(start, field, Tool::WriteFile, &edit, &[]);
    generator.call(start, field, Tool::BuildAndTry, &json!({}), &[]);
    let result = wait(generator, start);
    assert_eq!(result["isError"], false, "{}", text_of(&result));
    let spec = json!({"name": "Counter", "icon": "C", "color": "#203040"});
    generator.call(start, field, Tool::Finish, &spec, &[])
}

#[test]
fn a_change_starts_from_the_version_that_runs_replaces_it_and_can_be_undone() {
    let mut start = FakeStart { fail_check: false };
    let mut generator = Generator::new().unwrap();
    assert!(
        !generator.begin_change(9),
        "no source of an app not made here"
    );
    let Reply::Finish { spec, bundle, .. } = make(&mut generator, &mut start, Field::Home, "v1")
    else {
        panic!("finished")
    };
    generator.finished(Field::Home, 9, spec, bundle);
    assert!(!generator.can_undo(9));

    // A change of the app starts from its files, in a field of its own.
    let change = Field::Change(9);
    assert!(generator.begin_change(9));
    assert_eq!(generator.replaces(change), Some(9));
    let read = |generator: &mut Generator, start: &mut FakeStart, field| {
        let path = json!({"path": "src/main.ts"});
        match generator.call(start, field, Tool::ReadFile, &path, &[]) {
            Reply::Now(result) => text_of(&result).to_owned(),
            _ => panic!("read at once"),
        }
    };
    assert_eq!(read(&mut generator, &mut start, change), "v1");
    // Not finished before it is built and tried, and no new app here.
    let Reply::Now(result) = generator.call(
        &mut start,
        change,
        Tool::Finish,
        &json!({"name": "Counter", "icon": "C", "color": "#203040"}),
        &[],
    ) else {
        panic!()
    };
    assert!(text_of(&result).contains("build_and_try first"));
    let Reply::Now(result) = generator.call(&mut start, change, Tool::StartNewApp, &json!({}), &[])
    else {
        panic!()
    };
    assert_eq!(result["isError"], true);
    assert!(text_of(&result).contains("home screen's field"));
    let Reply::Finish {
        spec,
        bundle,
        replaces,
    } = make(&mut generator, &mut start, change, "v2")
    else {
        panic!("finished")
    };
    assert_eq!(replaces, Some(9));
    let first = generator.running_version(9).unwrap().bundle.clone();
    assert_ne!(bundle, first, "each version has a bundle of its own");
    generator.finished(change, 9, spec, bundle.clone());
    assert_eq!(
        generator.next_program(),
        "generated-2",
        "no new app was made"
    );
    assert!(generator.can_undo(9));
    // The home screen's conversation, which made the app, follows.
    assert_eq!(read(&mut generator, &mut start, Field::Home), "v2");

    // What a change left that was not finished is dropped by the next.
    let edit = json!({"path": "src/main.ts", "content": "half"});
    generator.call(&mut start, change, Tool::WriteFile, &edit, &[]);
    assert!(generator.begin_change(9));
    assert_eq!(read(&mut generator, &mut start, change), "v2");

    // Undone: the version before, its bundle still there; once.
    let back = generator.undo(9).unwrap();
    assert_eq!(back.bundle, first);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "v1");
    assert!(!bundle.exists(), "the bundle undone is removed");
    assert_eq!(read(&mut generator, &mut start, change), "v1");
    assert_eq!(read(&mut generator, &mut start, Field::Home), "v1");
    assert!(!generator.can_undo(9));
    assert!(generator.undo(9).is_none());
}

#[test]
fn only_the_last_few_versions_are_kept() {
    let mut start = FakeStart { fail_check: false };
    let mut generator = Generator::new().unwrap();
    let mut bundles = Vec::new();
    for at in 0..MAX_VERSIONS + 2 {
        let field = if at == 0 {
            Field::Home
        } else {
            Field::Change(3)
        };
        if at > 0 {
            assert!(generator.begin_change(3));
        }
        let Reply::Finish { spec, bundle, .. } =
            make(&mut generator, &mut start, field, &format!("v{at}"))
        else {
            panic!("finished")
        };
        bundles.push(bundle.clone());
        generator.finished(field, 3, spec, bundle);
    }
    assert!(!bundles[0].exists() && !bundles[1].exists());
    assert!(bundles[2].exists());
    let mut undone = 0;
    while generator.undo(3).is_some() {
        undone += 1;
    }
    assert_eq!(undone, MAX_VERSIONS - 1);
}
