//! An app that comes as a container image: a directory with a root file
//! system of its own, which the `linux-ports` repository exports.
//!
//! ```text
//! images/REPOSITORY/NAME/rootfs/          the root file system, read-only
//! images/REPOSITORY/NAME/manifest.toml    the program, and the user it runs as
//! ```
//!
//! `REPOSITORY/NAME` is how a port is named outside its repository, such
//! as `linux-ports/st`, so that two repositories can each have a port of
//! one name.
//!
//! The launcher service starts the program of such an app with that root
//! file system as `/`, in place of the machine's `/usr`; see
//! [`Sandbox::image_command`](crate::Sandbox::image_command). What is in
//! the image is not trusted, and neither is the manifest: nothing of the
//! image is run or followed outside the sandbox, and a manifest that is
//! not exactly as expected starts nothing.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The longest manifest that is read. One of `linux-ports` is under
/// 1 KiB.
const MAX_MANIFEST_LENGTH: u64 = 64 * 1024;

/// What the launcher service needs of an image's `manifest.toml`.
#[derive(Debug, PartialEq, Eq)]
pub struct Manifest {
    /// The path of the program in the image.
    pub program: String,
    /// The user and the group the program runs as in the sandbox.
    pub uid: u32,
    pub gid: u32,
    /// The home directory of that user in the image, which is all that
    /// the app can write.
    pub home: String,
}

impl Manifest {
    /// Reads a manifest for the image `name`.
    ///
    /// The file is `key = "value"` lines, blank lines, and comments, as
    /// `linux-ports` writes it and reads it with a shell script: it is
    /// not parsed as TOML, so that both read every file the same way.
    /// Keys the launcher service does not use are allowed, for what the
    /// file records of where the image came from, but every line must
    /// have that form, and no key may be given twice.
    pub fn parse(text: &str, name: &str) -> Result<Manifest, String> {
        let mut values: Vec<(&str, &str)> = Vec::new();
        for (index, line) in text.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = key_and_value(line)
                .ok_or_else(|| format!("line {} is not of the form key = \"value\"", index + 1))?;
            if values.iter().any(|(other, _)| *other == key) {
                return Err(format!("{key} is given twice"));
            }
            values.push((key, value));
        }
        let value = |key: &str| {
            let found = values.iter().find(|(other, _)| *other == key);
            found.map(|(_, value)| *value).ok_or(format!("no {key}"))
        };
        if value("name")? != name {
            return Err(format!("it is the manifest of {}", value("name")?));
        }
        Ok(Manifest {
            program: path_inside(value("program")?, "program")?,
            uid: id(value("uid")?, "uid")?,
            gid: id(value("gid")?, "gid")?,
            home: path_inside(value("home")?, "home")?,
        })
    }

    /// Reads the manifest of the image in `dir`, whose name is `name`.
    /// The file must be a regular file, not a symbolic link, which could
    /// name any file of the machine.
    pub fn read(dir: &Path, name: &str) -> io::Result<Manifest> {
        let path = dir.join("manifest.toml");
        let invalid = |why: String| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {why}", path.display()),
            )
        };
        let metadata = fs::symlink_metadata(&path).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", path.display()))
        })?;
        if !metadata.is_file() {
            return Err(invalid("not a regular file".to_owned()));
        }
        if metadata.len() > MAX_MANIFEST_LENGTH {
            return Err(invalid("too long".to_owned()));
        }
        let text = fs::read_to_string(&path).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", path.display()))
        })?;
        Manifest::parse(&text, name).map_err(invalid)
    }
}

/// The key and the value of a line `key = "value"`, with exactly that
/// spacing: a key of lower-case letters, digits, and `_`, and a value
/// with no quote, no backslash, and no control character, so that it
/// means the same to every reader.
fn key_and_value(line: &str) -> Option<(&str, &str)> {
    let (key, rest) = line.split_once(" = \"")?;
    let value = rest.strip_suffix('"')?;
    let key_ok = !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
    let value_ok = !value
        .chars()
        .any(|character| character == '"' || character == '\\' || character.is_control());
    (key_ok && value_ok).then_some((key, value))
}

/// A user or group ID: decimal digits and nothing else. Root is refused:
/// the sandbox would give it no capability, and no image has reason to
/// ask for it.
fn id(value: &str, key: &str) -> Result<u32, String> {
    let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    match value.parse::<u32>() {
        Ok(id) if digits && id != 0 && !value.starts_with('0') => Ok(id),
        _ => Err(format!("{key} is not the ID of a user other than root")),
    }
}

/// A path in the image: absolute, below `/`, of components made of
/// letters, digits, and `+`, `.`, `_`, `-`, none of them `.` or `..`.
/// bubblewrap is given it as it is, so it must not be able to name
/// anything outside the root file system or be taken for an option.
fn path_inside(value: &str, key: &str) -> Result<String, String> {
    let component_ok = |component: &str| {
        !component.is_empty()
            && component != "."
            && component != ".."
            && component
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+._-".contains(&byte))
    };
    let ok = value
        .strip_prefix('/')
        .is_some_and(|rest| rest.split('/').all(component_ok));
    if ok {
        Ok(value.to_owned())
    } else {
        Err(format!("{key} is not an absolute path inside the image"))
    }
}

/// An image, found and read: what [`Sandbox::image_command`] starts.
///
/// [`Sandbox::image_command`]: crate::Sandbox::image_command
#[derive(Debug)]
pub struct Image {
    /// The root file system, absolute and resolved.
    pub rootfs: PathBuf,
    pub manifest: Manifest,
}

impl Image {
    /// Finds the image of the port `port`, named `REPOSITORY/NAME`, in
    /// `images`, the directory of images.
    ///
    /// The image's directory is made absolute and resolved, so that the
    /// sandbox has the same root whatever happens to a symbolic link
    /// later. `rootfs` in it must be a directory itself, not a symbolic
    /// link: an image must not be able to name another directory of the
    /// machine as its root.
    pub fn find(images: &Path, port: &str) -> io::Result<Image> {
        let part_ok = |part: &str| {
            let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"+._-".contains(&byte);
            part.bytes().all(plain) && !part.is_empty() && !part.starts_with('.')
        };
        let Some((repository, name)) = port
            .split_once('/')
            .filter(|(repository, name)| part_ok(repository) && part_ok(name))
        else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{port} does not name a port as REPOSITORY/NAME"),
            ));
        };
        let described = |error: io::Error, path: &Path| {
            io::Error::new(error.kind(), format!("{}: {error}", path.display()))
        };
        let dir = images.join(repository).join(name);
        let dir = dir.canonicalize().map_err(|error| described(error, &dir))?;
        let manifest = Manifest::read(&dir, name)?;
        let rootfs = dir.join("rootfs");
        let metadata = fs::symlink_metadata(&rootfs).map_err(|error| described(error, &rootfs))?;
        if !metadata.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: not a directory", rootfs.display()),
            ));
        }
        Ok(Image { rootfs, manifest })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A manifest as `linux-ports` writes one.
    const WRITTEN: &str = "\
name = \"st\"
program = \"/usr/bin/st\"
commit = \"fdaadd5b1e1bc900769b3c38031c0a658e5cd4da\"
uid = \"1000\"
gid = \"1000\"
home = \"/home/app\"
debian = \"docker.io/library/debian:trixie-slim@sha256:faa19aad\"
snapshot = \"20261218T000000Z\"
";

    fn with(key: &str, value: &str) -> String {
        let replaced: Vec<String> = WRITTEN
            .lines()
            .map(|line| match line.strip_prefix(key) {
                Some(rest) if rest.starts_with(" = ") => format!("{key} = \"{value}\""),
                _ => line.to_owned(),
            })
            .collect();
        replaced.join("\n")
    }

    #[test]
    fn a_manifest_names_the_program_the_user_and_the_home_directory() {
        let manifest = Manifest::parse(WRITTEN, "st").unwrap();
        let expected = Manifest {
            program: "/usr/bin/st".to_owned(),
            uid: 1000,
            gid: 1000,
            home: "/home/app".to_owned(),
        };
        assert_eq!(manifest, expected);
        // Comments and blank lines are passed over.
        let commented = format!("# An image.\n\n{WRITTEN}");
        assert_eq!(Manifest::parse(&commented, "st").unwrap(), expected);
    }

    #[test]
    fn a_manifest_of_another_image_or_without_a_key_is_refused() {
        let error = Manifest::parse(WRITTEN, "other").unwrap_err();
        assert_eq!(error, "it is the manifest of st");
        for key in ["name", "program", "uid", "gid", "home"] {
            let without: Vec<&str> = WRITTEN
                .lines()
                .filter(|line| !line.starts_with(key))
                .collect();
            let error = Manifest::parse(&without.join("\n"), "st").unwrap_err();
            assert_eq!(error, format!("no {key}"));
        }
        let twice = format!("{WRITTEN}uid = \"1000\"\n");
        assert_eq!(
            Manifest::parse(&twice, "st").unwrap_err(),
            "uid is given twice"
        );
    }

    #[test]
    fn a_line_of_another_form_is_refused() {
        for line in [
            "uid=\"1000\"",
            "uid = 1000",
            "uid = '1000'",
            " uid = \"1000\"",
            "uid = \"1000\" ",
            "uid = \"10\"00\"",
            "uid = \"10\\n00\"",
            "Uid = \"1000\"",
            " = \"1000\"",
            "[image]",
            "uid = \"1000\" # the user",
            "uid = \"10\t00\"",
        ] {
            let text = format!("{line}\n{WRITTEN}");
            let error = Manifest::parse(&text, "st").expect_err(line);
            assert_eq!(error, "line 1 is not of the form key = \"value\"");
        }
    }

    #[test]
    fn a_program_or_a_home_directory_that_could_leave_the_image_is_refused() {
        for path in [
            "",
            "/",
            "usr/bin/st",
            "/usr/../st",
            "/..",
            "/usr/./st",
            "/usr//st",
            "/usr/bin/",
            "/usr/bin/st -x",
            "/usr/bin/$st",
            "--bind",
        ] {
            for key in ["program", "home"] {
                let error = Manifest::parse(&with(key, path), "st").expect_err(path);
                assert_eq!(
                    error,
                    format!("{key} is not an absolute path inside the image")
                );
            }
        }
    }

    #[test]
    fn a_user_that_is_root_or_not_a_number_is_refused() {
        for value in ["", "0", "-1", "+1", "01000", "1000 ", "app", "4294967296"] {
            for key in ["uid", "gid"] {
                let error = Manifest::parse(&with(key, value), "st").expect_err(value);
                assert_eq!(
                    error,
                    format!("{key} is not the ID of a user other than root")
                );
            }
        }
        let manifest = Manifest::parse(&with("uid", "4294967295"), "st").unwrap();
        assert_eq!(manifest.uid, u32::MAX);
    }

    /// A directory of images that is removed with the value.
    struct Images(PathBuf);

    impl Images {
        fn new(test: &str) -> Images {
            let dir =
                std::env::temp_dir().join(format!("wireos-launcher-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("ports/st/rootfs")).unwrap();
            fs::write(dir.join("ports/st/manifest.toml"), WRITTEN).unwrap();
            Images(dir)
        }
    }

    impl Drop for Images {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_image_is_found_by_its_name_with_its_root_resolved() {
        let images = Images::new("found");
        let image = Image::find(&images.0, "ports/st").unwrap();
        assert_eq!(image.manifest.program, "/usr/bin/st");
        assert_eq!(
            image.rootfs,
            images.0.canonicalize().unwrap().join("ports/st/rootfs")
        );
        // By a relative path too.
        let relative = images.0.join("ports/..");
        let found = Image::find(&relative, "ports/st").unwrap();
        assert_eq!(found.rootfs, image.rootfs);
    }

    #[test]
    fn a_port_is_named_with_its_repository() {
        let images = Images::new("named");
        for port in [
            "st",
            "ports",
            "/st",
            "ports/",
            "ports/st/rootfs",
            "../st",
            "ports/..",
        ] {
            let error = Image::find(&images.0, port).expect_err(port);
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(
                error.to_string(),
                format!("{port} does not name a port as REPOSITORY/NAME")
            );
        }
    }

    #[test]
    fn an_image_that_is_missing_or_incomplete_is_an_error_that_names_the_file() {
        let images = Images::new("incomplete");
        let error = Image::find(&images.0, "ports/none").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.to_string().contains("ports/none"), "{error}");

        fs::write(images.0.join("ports/st/manifest.toml"), "name = \"st\"\n").unwrap();
        let error = Image::find(&images.0, "ports/st").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        let said = error.to_string();
        assert!(said.ends_with("st/manifest.toml: no program"), "{said}");

        fs::remove_file(images.0.join("ports/st/manifest.toml")).unwrap();
        let error = Image::find(&images.0, "ports/st").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.to_string().contains("manifest.toml"), "{error}");
    }

    #[test]
    fn a_manifest_or_a_root_that_is_a_symbolic_link_is_refused() {
        use std::os::unix::fs::symlink;
        let images = Images::new("links");
        let dir = images.0.join("ports/st");
        fs::rename(dir.join("manifest.toml"), dir.join("real.toml")).unwrap();
        symlink(dir.join("real.toml"), dir.join("manifest.toml")).unwrap();
        let error = Image::find(&images.0, "ports/st").unwrap_err().to_string();
        assert!(
            error.ends_with("manifest.toml: not a regular file"),
            "{error}"
        );

        fs::remove_file(dir.join("manifest.toml")).unwrap();
        fs::rename(dir.join("real.toml"), dir.join("manifest.toml")).unwrap();
        fs::remove_dir(dir.join("rootfs")).unwrap();
        symlink("/", dir.join("rootfs")).unwrap();
        let error = Image::find(&images.0, "ports/st").unwrap_err().to_string();
        assert!(error.ends_with("rootfs: not a directory"), "{error}");
    }
}
