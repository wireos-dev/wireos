//! Reading declarations from the files that come with the apps.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use serde_json::json;

use super::load::{self, IMAGE_DECLARATION};
use super::{Kind, MODEL, SYSTEM, Store, system_declaration};

/// A directory that is removed with the value.
struct Dir(PathBuf);

impl Dir {
    fn new(test: &str) -> Dir {
        let dir =
            std::env::temp_dir().join(format!("wireos-settings-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const NOTES: &str = r#"{"app": "notes", "settings": [
    {"key": "fontSize", "title": "Text Size", "type": "integer", "minimum": 12, "maximum": 28, "default": 16}
]}"#;

#[test]
fn a_programs_declaration_is_read_and_a_missing_one_is_none() {
    let dir = Dir::new("program");
    let path = dir.0.join("notes.json");
    assert_eq!(load::program(&path, "notes").unwrap(), None);
    fs::write(&path, NOTES).unwrap();
    let declaration = load::program(&path, "notes").unwrap().unwrap();
    assert_eq!(declaration.settings[0].key, "fontSize");
}

#[test]
fn a_malformed_declaration_is_refused_with_its_path_and_the_app_has_none() {
    let dir = Dir::new("malformed");
    let path = dir.0.join("notes.json");
    fs::write(&path, r#"{"app": "notes", "settings": [{"key": "x"}]}"#).unwrap();
    let error = load::program(&path, "notes").unwrap_err();
    assert!(error.starts_with(&path.display().to_string()), "{error}");
    assert!(error.ends_with("setting 1: x: no title"), "{error}");
    assert_eq!(load::logged(load::program(&path, "notes")), None);
    // Too long.
    fs::write(&path, " ".repeat(40 * 1024)).unwrap();
    assert!(
        load::program(&path, "notes")
            .unwrap_err()
            .contains("longer than")
    );
    // A link, which could name any file of the machine.
    fs::remove_file(&path).unwrap();
    let real = dir.0.join("real.json");
    fs::write(&real, NOTES).unwrap();
    symlink(&real, &path).unwrap();
    assert!(
        load::program(&path, "notes")
            .unwrap_err()
            .ends_with("not a regular file")
    );
}

#[test]
fn a_program_may_not_declare_a_choice_from_a_directory_or_an_adapter() {
    let dir = Dir::new("program-port");
    let path = dir.0.join("notes.json");
    let from = json!({"app": "notes", "settings": [
        {"key": "theme", "title": "Theme", "type": "string", "enumFrom": "/usr/share", "default": ""}
    ]});
    fs::write(&path, from.to_string()).unwrap();
    assert!(
        load::program(&path, "notes")
            .unwrap_err()
            .contains("enumFrom is for a port")
    );
    let adapted = json!({"app": "notes", "settings": [], "adapter":
        {"file": "/home/app/config", "format": "key-value", "names": {}}});
    fs::write(&path, adapted.to_string()).unwrap();
    assert!(
        load::program(&path, "notes")
            .unwrap_err()
            .contains("an adapter is for a port")
    );
}

/// An image of `linux-ports/ghostty` with themes and a declaration.
fn image(dir: &Dir) -> PathBuf {
    let image = dir.0.join("linux-ports/ghostty");
    let themes = image.join("rootfs/usr/share/ghostty/themes");
    fs::create_dir_all(&themes).unwrap();
    for name in ["Nord", "Dracula", "iTerm2 Solarized Dark", ".hidden"] {
        fs::write(themes.join(name), "background = #000000\n").unwrap();
    }
    fs::create_dir(themes.join("a directory")).unwrap();
    symlink("/etc/passwd", themes.join("passwd")).unwrap();
    let declaration = json!({"app": "linux-ports/ghostty", "settings": [
        {"key": "fontSize", "title": "Font Size", "type": "integer", "minimum": 8, "maximum": 32, "default": 15},
        {"key": "theme", "title": "Theme", "type": "string", "enumFrom": "/usr/share/ghostty/themes",
         "enumDefaultTitle": "Ghostty's Colors", "default": ""}
    ], "adapter": {"file": "/home/app/.config/ghostty/config", "format": "key-value",
                   "names": {"fontSize": "font-size", "theme": "theme"}}});
    fs::write(image.join(IMAGE_DECLARATION), declaration.to_string()).unwrap();
    image.join("rootfs")
}

#[test]
fn a_ports_choices_are_the_regular_files_of_the_directory_in_its_image() {
    let dir = Dir::new("image");
    let rootfs = image(&dir);
    let declaration = load::image(&rootfs, "linux-ports/ghostty")
        .unwrap()
        .unwrap();
    let theme = declaration.setting("theme").unwrap();
    let Kind::Choice { values, .. } = &theme.kind else {
        panic!("a choice");
    };
    // "" first, Ghostty's own colors; no hidden file, directory, or link.
    assert_eq!(values, &["", "Dracula", "Nord", "iTerm2 Solarized Dark"]);
    assert!(declaration.adapter.is_some());
    // An image without a declaration has no settings.
    fs::remove_file(rootfs.parent().unwrap().join(IMAGE_DECLARATION)).unwrap();
    assert_eq!(load::image(&rootfs, "linux-ports/ghostty").unwrap(), None);
}

#[test]
fn a_directory_of_choices_that_is_or_passes_through_a_link_is_refused() {
    let dir = Dir::new("image-link");
    let rootfs = image(&dir);
    let share = rootfs.join("usr/share");
    fs::rename(&share, rootfs.join("usr/elsewhere")).unwrap();
    symlink(rootfs.join("usr/elsewhere"), &share).unwrap();
    let error = load::image(&rootfs, "linux-ports/ghostty").unwrap_err();
    assert!(
        error.ends_with("theme: /usr/share/ghostty/themes: not a directory"),
        "{error}"
    );
    assert!(load::names_in(&rootfs, "/usr/missing").is_err());
}

#[test]
fn at_most_4096_choices_are_read_from_a_directory() {
    let dir = Dir::new("many");
    let many = dir.0.join("many");
    fs::create_dir(&many).unwrap();
    for index in 0..4096 {
        fs::write(many.join(format!("t{index}")), "").unwrap();
    }
    assert_eq!(load::names_in(&dir.0, "/many").unwrap().len(), 4096);
    fs::write(many.join("one more"), "").unwrap();
    assert_eq!(
        load::names_in(&dir.0, "/many").unwrap_err(),
        "more than 4096 files"
    );
}

#[test]
fn a_name_that_cannot_be_shown_is_not_a_choice() {
    let dir = Dir::new("names");
    let names = dir.0.join("names");
    fs::create_dir(&names).unwrap();
    for name in ["plain", "with\nnewline", "tab\there", &"x".repeat(65)] {
        fs::write(names.join(name), "").unwrap();
    }
    assert_eq!(load::names_in(&dir.0, "/names").unwrap(), ["plain"]);
}

#[test]
fn the_system_declares_only_the_model() {
    let system = system_declaration();
    assert_eq!(system.app, SYSTEM);
    // The text size was declared in 0.8.0 and removed: no app followed it.
    assert!(system.setting("textSize").is_none());
    assert_eq!(system.settings.len(), 1);
}

#[test]
fn the_system_declares_the_model_each_choice_an_openrouter_id_with_a_title() {
    let system = system_declaration();
    let model = system.setting(MODEL).unwrap();
    assert_eq!(model.default, json!("deepseek/deepseek-v4.1-flash"));
    let Kind::Choice { values, titles, .. } = &model.kind else {
        panic!("the model is a choice: {:?}", model.kind);
    };
    assert_eq!(values[0], "deepseek/deepseek-v4.1-flash");
    assert!(values.contains(&"openai/gpt-6-luna".to_owned()));
    assert!(values.contains(&"anthropic/claude-sonnet-5.6".to_owned()));
    assert!(values.contains(&"anthropic/claude-opus-5.6".to_owned()));
    assert!(values.contains(&"anthropic/claude-fable-5.2".to_owned()));
    let titles = titles.as_ref().expect("titles");
    assert_eq!(titles.len(), values.len());
    assert_eq!(titles[0], "DeepSeek V4.1 Flash");
    // Every ID is OpenRouter's form, the provider and the model.
    for value in values {
        let (provider, name) = value.split_once('/').expect("provider/model");
        assert!(!provider.is_empty() && !name.is_empty(), "{value}");
    }
    // What a demo offers is among the choices, the default first.
    assert_eq!(super::DEMO_MODELS[0], model.default);
    for offered in super::DEMO_MODELS {
        assert!(values.contains(&offered.to_owned()), "{offered}");
    }
}

#[test]
fn a_model_that_is_no_longer_a_choice_reads_as_the_default() {
    // A model the user chose under an earlier declaration, which a later
    // one dropped, as one tried in an experiment may be.
    let mut store = super::SqliteStore::in_memory().unwrap();
    store
        .set(SYSTEM, MODEL, &json!("deepseek/deepseek-v4.1-flash-1214"))
        .unwrap();
    let settings = super::Settings::new(vec![system_declaration()], Box::new(store));
    assert_eq!(
        settings.value(SYSTEM, MODEL),
        Some(json!("deepseek/deepseek-v4.1-flash"))
    );
    assert!(!settings.is_set(SYSTEM, MODEL));
}
