//! Reading the declarations that come with the apps, as the launcher
//! service starts:
//!
//! - of a program, `settings/PROGRAM.json` beside the directory of apps,
//!   which its repository's `scripts/build.sh DIR` put in
//!   `DIR/settings` (design decision 10);
//! - of a port, `settings.json` in its image's directory, beside
//!   `manifest.toml`, which the repository of ports copied from the
//!   port's recipe.
//!
//! An app without the file has no settings. One whose file is malformed
//! is said in the log and has no settings either, and runs. Nothing of an
//! image is followed outside it: neither the file nor a directory whose
//! names are an `enumFrom` may be or pass through a symbolic link.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use super::declaration::{
    Declaration, Kind, MAX_DECLARATION_LENGTH, MAX_ENUM_FROM_VALUES, MAX_TITLE_CHARS,
};
use super::value::string_ok;

/// The name of a port's declaration in its image's directory.
pub const IMAGE_DECLARATION: &str = "settings.json";

/// The text of the file at `path`, if there is one: it must be a regular
/// file, not a symbolic link, of at most [`MAX_DECLARATION_LENGTH`]
/// bytes.
pub fn read_file(path: &Path) -> Result<Option<String>, String> {
    let described = |error: io::Error| format!("{}: {error}", path.display());
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(described(error)),
    };
    if !metadata.is_file() {
        return Err(format!("{}: not a regular file", path.display()));
    }
    let mut text = String::new();
    let file = fs::File::open(path).map_err(described)?;
    // One byte more than is allowed, to know a file that grew.
    file.take(MAX_DECLARATION_LENGTH + 1)
        .read_to_string(&mut text)
        .map_err(described)?;
    if text.len() as u64 > MAX_DECLARATION_LENGTH {
        return Err(format!(
            "{}: longer than {MAX_DECLARATION_LENGTH} bytes",
            path.display()
        ));
    }
    Ok(Some(text))
}

/// The declaration of `app` in the file at `path`, if it has one that is
/// valid. A choice read from a directory is refused: a program has no
/// image to read it from.
pub fn program(path: &Path, app: &str) -> Result<Option<Declaration>, String> {
    let Some(text) = read_file(path)? else {
        return Ok(None);
    };
    let declaration =
        Declaration::parse(&text, app).map_err(|why| format!("{}: {why}", path.display()))?;
    let from =
        |setting: &&super::Setting| matches!(&setting.kind, Kind::Choice { from: Some(_), .. });
    if let Some(setting) = declaration.settings.iter().find(from) {
        return Err(format!(
            "{}: {}: enumFrom is for a port, whose image has the directory",
            path.display(),
            setting.key
        ));
    }
    if declaration.adapter.is_some() {
        return Err(format!("{}: an adapter is for a port", path.display()));
    }
    Ok(Some(declaration))
}

/// The declaration of the port `app` in the image whose root file system
/// is `rootfs`, with the choices of each `enumFrom` read from the image.
pub fn image(rootfs: &Path, app: &str) -> Result<Option<Declaration>, String> {
    let path = rootfs.parent().map_or_else(
        || PathBuf::from(IMAGE_DECLARATION),
        |dir| dir.join(IMAGE_DECLARATION),
    );
    let Some(text) = read_file(&path)? else {
        return Ok(None);
    };
    let mut declaration =
        Declaration::parse(&text, app).map_err(|why| format!("{}: {why}", path.display()))?;
    for setting in &mut declaration.settings {
        if let Kind::Choice {
            values,
            from: Some(from),
            ..
        } = &mut setting.kind
        {
            let names = names_in(rootfs, from)
                .map_err(|why| format!("{}: {}: {why}", path.display(), setting.key))?;
            values.extend(names);
        }
    }
    Ok(Some(declaration))
}

/// The names of the regular files in the directory `inside` of the root
/// file system `rootfs`, sorted: each that can be a choice, at most
/// [`MAX_ENUM_FROM_VALUES`]. Neither the directory nor any directory on
/// the way to it may be a symbolic link, and a file that is one is not
/// listed, so nothing outside the image is read.
pub fn names_in(rootfs: &Path, inside: &str) -> Result<Vec<String>, String> {
    let mut dir = rootfs.to_owned();
    for component in inside.split('/').filter(|component| !component.is_empty()) {
        dir.push(component);
        let metadata = fs::symlink_metadata(&dir).map_err(|error| format!("{inside}: {error}"))?;
        if !metadata.is_dir() {
            return Err(format!("{inside}: not a directory"));
        }
    }
    let entries = fs::read_dir(&dir).map_err(|error| format!("{inside}: {error}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("{inside}: {error}"))?;
        // The type of the entry itself: a symbolic link is not followed.
        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let shown =
            !name.starts_with('.') && name.chars().count() <= MAX_TITLE_CHARS && string_ok(&name);
        if is_file && shown {
            names.push(name);
        }
    }
    names.sort();
    if names.len() > MAX_ENUM_FROM_VALUES {
        return Err(format!("more than {MAX_ENUM_FROM_VALUES} files"));
    }
    Ok(names)
}

/// The declaration, if any, by `read`, and a line in the log if it is
/// malformed: the app then has no settings, and runs.
pub fn logged(read: Result<Option<Declaration>, String>) -> Option<Declaration> {
    read.unwrap_or_else(|why| {
        eprintln!("settings: refused the declaration {why}");
        None
    })
}
