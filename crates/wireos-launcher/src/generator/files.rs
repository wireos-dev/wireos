//! The sources of the app a model is writing: a few TypeScript files,
//! kept here, bounded and checked, and written into the build's
//! directory when it builds.
//!
//! What the model writes is untrusted: a path is one name in `src/`,
//! and the sources together are small, so that no path leads outside
//! the directory and no build is given more than a person would write
//! for a small app.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// The most files an app may have.
pub const MAX_FILES: usize = 12;
/// The longest file, in bytes: well within one message of the agent's
/// channel, which carries it.
pub const MAX_FILE_BYTES: usize = 24 * 1024;
/// The most bytes of all the files together.
pub const MAX_TOTAL_BYTES: usize = 128 * 1024;
/// The file the build starts from.
pub const ENTRY: &str = "src/main.ts";

/// The app's sources, by path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Files {
    files: BTreeMap<String, String>,
}

/// Whether `path` may name a source: `src/`, then a name of lowercase
/// letters, digits, and hyphens that starts with a letter, and `.ts`
/// or `.tsx`.
pub fn path_ok(path: &str) -> bool {
    let Some(name) = path.strip_prefix("src/") else {
        return false;
    };
    let Some(stem) = name
        .strip_suffix(".ts")
        .or_else(|| name.strip_suffix(".tsx"))
    else {
        return false;
    };
    let mut bytes = stem.bytes();
    stem.len() <= 40
        && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

impl Files {
    pub fn new() -> Files {
        Files::default()
    }

    /// Writes `text` to `path`, in place of what it held, if the path
    /// may name a source and the sources stay within their bounds.
    pub fn write(&mut self, path: &str, text: &str) -> Result<(), String> {
        if !path_ok(path) {
            return Err(format!(
                "{path} is not a source's path: write src/NAME.ts, or .tsx, with a name of \
                 lowercase letters, digits, and hyphens"
            ));
        }
        if text.len() > MAX_FILE_BYTES {
            return Err(format!(
                "{path} is {} bytes; a file holds at most {MAX_FILE_BYTES}: split it",
                text.len()
            ));
        }
        if !self.files.contains_key(path) && self.files.len() >= MAX_FILES {
            return Err(format!("an app has at most {MAX_FILES} files"));
        }
        let others: usize = (self.files.iter())
            .filter(|(name, _)| name.as_str() != path)
            .map(|(_, text)| text.len())
            .sum();
        if others + text.len() > MAX_TOTAL_BYTES {
            return Err(format!(
                "the files would be {} bytes together; an app has at most {MAX_TOTAL_BYTES}",
                others + text.len()
            ));
        }
        self.files.insert(path.to_owned(), text.to_owned());
        Ok(())
    }

    /// Replaces the one place in `path` that holds `old` with `new`.
    pub fn replace(&mut self, path: &str, old: &str, new: &str) -> Result<(), String> {
        let text = self.read(path)?;
        if old.is_empty() {
            return Err("the text to replace is empty".to_owned());
        }
        match text.matches(old).count() {
            1 => {}
            0 => return Err(format!("{path} does not hold the text to replace")),
            count => {
                return Err(format!(
                    "{path} holds the text to replace {count} times: give more of it"
                ));
            }
        }
        let replaced = text.replacen(old, new, 1);
        self.write(path, &replaced)
    }

    /// What `path` holds.
    pub fn read(&self, path: &str) -> Result<&str, String> {
        (self.files.get(path).map(String::as_str)).ok_or_else(|| format!("there is no {path}"))
    }

    /// Removes `path`.
    pub fn delete(&mut self, path: &str) -> Result<(), String> {
        self.files
            .remove(path)
            .map(|_| ())
            .ok_or_else(|| format!("there is no {path}"))
    }

    /// The paths and sizes of the files.
    pub fn list(&self) -> Vec<(&str, usize)> {
        (self.files.iter())
            .map(|(path, text)| (path.as_str(), text.len()))
            .collect()
    }

    /// Writes every file into `dir`, which is the build's `src`, emptied
    /// first. Each file is created anew, so that nothing the build left
    /// can redirect it.
    pub fn write_into(&self, dir: &Path) -> io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::create_dir(dir)?;
        for (path, text) in &self.files {
            let name = path.strip_prefix("src/").unwrap_or(path);
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o444)
                .open(dir.join(name))?;
            io::Write::write_all(&mut file, text.as_bytes())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_one_name_in_src() {
        for good in ["src/main.ts", "src/timer-view.ts", "src/a1.tsx"] {
            assert!(path_ok(good), "{good}");
        }
        for bad in [
            "main.ts",
            "src/../main.ts",
            "src/a/b.ts",
            "/src/main.ts",
            "src/Main.ts",
            "src/1.ts",
            "src/main.js",
            "src/.ts",
            "src/main.ts\0",
            "src/ma in.ts",
            "src/main.d.ts",
            &format!("src/{}.ts", "a".repeat(41)),
        ] {
            assert!(!path_ok(bad), "{bad:?}");
        }
    }

    #[test]
    fn the_sources_stay_within_their_bounds() {
        let mut files = Files::new();
        files.write(ENTRY, "x").unwrap();
        let big = "x".repeat(MAX_FILE_BYTES + 1);
        assert!(
            files
                .write("src/big.ts", &big)
                .unwrap_err()
                .contains("at most")
        );
        for at in 1..MAX_FILES {
            files.write(&format!("src/f{at}.ts"), "y").unwrap();
        }
        let error = files.write("src/one-more.ts", "z").unwrap_err();
        assert!(error.contains("at most 12 files"), "{error}");
        // Rewriting a file that is there is not one more.
        files.write("src/f1.ts", "w").unwrap();
        let mut files = Files::new();
        let full = "x".repeat(MAX_FILE_BYTES);
        for at in 0..MAX_TOTAL_BYTES / MAX_FILE_BYTES {
            files.write(&format!("src/f{at}.ts"), &full).unwrap();
        }
        let error = files.write("src/last.ts", &full).unwrap_err();
        assert!(error.contains("together"), "{error}");
    }

    #[test]
    fn a_replacement_needs_one_place_that_holds_the_text() {
        let mut files = Files::new();
        files.write(ENTRY, "let a = 1;\nlet b = 1;\n").unwrap();
        assert!(
            files
                .replace(ENTRY, "= 1", "= 2")
                .unwrap_err()
                .contains("2 times")
        );
        assert!(
            files
                .replace(ENTRY, "c", "d")
                .unwrap_err()
                .contains("does not hold")
        );
        files.replace(ENTRY, "a = 1", "a = 3").unwrap();
        assert_eq!(files.read(ENTRY).unwrap(), "let a = 3;\nlet b = 1;\n");
        assert!(files.replace("src/none.ts", "a", "b").is_err());
    }

    #[test]
    fn the_files_are_written_into_a_directory_emptied_first() {
        let dir = std::env::temp_dir().join(format!("wireos-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("left.ts"), "old").unwrap();
        let mut files = Files::new();
        files.write(ENTRY, "main").unwrap();
        files.write("src/view.tsx", "view").unwrap();
        files.write_into(&dir).unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["main.ts", "view.tsx"]);
        assert_eq!(
            std::fs::read_to_string(dir.join("main.ts")).unwrap(),
            "main"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
