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
/// The most replacements one `edit_file` makes. Picked to hold a change
/// that runs through a whole file, such as a size used in many places:
/// in the traces of `docs/experiments/round-cap.md` such a change took up to 8 edits, one a round. Each replacement
/// searches a file of at most `MAX_FILE_BYTES`, so the bound keeps one
/// call's work small.
pub const MAX_EDITS: usize = 32;
/// How much of a text a refused replacement quotes, in bytes, from
/// where the file and the text to replace part: picked to show a line
/// or two of code, enough to see a missing blank line or another
/// spelling, while the refusal stays short.
const PARTING_QUOTE: usize = 120;
/// The shortest start of a text to replace, in bytes, that a refusal
/// says the file holds: picked so that a start that occurs anywhere,
/// such as a bracket and spaces, is not taken for the place meant.
const PARTING_LEAST: usize = 16;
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

    /// Makes `edits`, each a text and what replaces it, in order, each
    /// on what the ones before it left: each text must occur exactly
    /// once in the file as it stands then. If one does not, or the file
    /// would be out of its bounds, nothing is written.
    pub fn edit(&mut self, path: &str, edits: &[(&str, &str)]) -> Result<(), String> {
        let mut text = self.read(path)?.to_owned();
        if edits.is_empty() || edits.len() > MAX_EDITS {
            return Err(format!(
                "an edit_file makes 1 to {MAX_EDITS} replacements, not {}",
                edits.len()
            ));
        }
        let count = edits.len();
        for (at, (old, new)) in edits.iter().enumerate() {
            // Which replacement failed, when there are several.
            let which = if count == 1 {
                String::new()
            } else {
                format!("replacement {} of {count}: ", at + 1)
            };
            if old.is_empty() {
                return Err(format!(
                    "{which}the text to replace is empty; nothing was changed"
                ));
            }
            // Neither can be larger than a file; refused before the search.
            if old.len() > MAX_FILE_BYTES || new.len() > MAX_FILE_BYTES {
                return Err(format!(
                    "{which}a text is longer than a file's {MAX_FILE_BYTES} bytes; nothing was \
                     changed"
                ));
            }
            match text.matches(old).count() {
                1 => {}
                0 => {
                    return Err(format!(
                        "{which}{path} does not hold the text to replace{}; nothing was changed",
                        parting(&text, old)
                    ));
                }
                times => {
                    return Err(format!(
                        "{which}{path} holds the text to replace {times} times: give more of \
                         it; nothing was changed"
                    ));
                }
            }
            text = text.replacen(old, new, 1);
        }
        self.write(path, &text)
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

/// Where `text` and `old`, which it does not hold, part: the line of
/// `text` where the longest start of `old` that it holds ends, and what
/// each has from there; or nothing if that start is too short to say.
fn parting(text: &str, old: &str) -> String {
    // A longer start is held only if a shorter one is: the longest is
    // found by halving, over the ends of `old`'s characters.
    let ends: Vec<usize> = (old.char_indices().map(|(at, _)| at).skip(1))
        .chain([old.len()])
        .collect();
    let held = ends.partition_point(|&end| text.contains(&old[..end]));
    let Some(&end) = held.checked_sub(1).and_then(|last| ends.get(last)) else {
        return String::new();
    };
    if end < PARTING_LEAST {
        return String::new();
    }
    let at = text.find(&old[..end]).unwrap_or(0) + end;
    let line = text[..at].matches('\n').count() + 1;
    let quote = |rest: &str| -> String {
        let mut cut = rest.len().min(PARTING_QUOTE);
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        format!("{:?}", &rest[..cut])
    };
    format!(
        ": it holds its first {end} bytes, to line {line}, then {} where old_text has {}",
        quote(&text[at..]),
        quote(&old[end..])
    )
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
        let mut files = Files::default();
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
        let mut files = Files::default();
        let full = "x".repeat(MAX_FILE_BYTES);
        for at in 0..MAX_TOTAL_BYTES / MAX_FILE_BYTES {
            files.write(&format!("src/f{at}.ts"), &full).unwrap();
        }
        let error = files.write("src/last.ts", &full).unwrap_err();
        assert!(error.contains("together"), "{error}");
    }

    #[test]
    fn a_replacement_needs_one_place_that_holds_the_text() {
        let mut files = Files::default();
        files.write(ENTRY, "let a = 1;\nlet b = 1;\n").unwrap();
        let error = files.edit(ENTRY, &[("= 1", "= 2")]).unwrap_err();
        assert!(error.contains("2 times"), "{error}");
        let error = files.edit(ENTRY, &[("c", "d")]).unwrap_err();
        assert!(error.contains("does not hold"), "{error}");
        assert!(files.edit(ENTRY, &[("", "d")]).is_err());
        files.edit(ENTRY, &[("a = 1", "a = 3")]).unwrap();
        assert_eq!(files.read(ENTRY).unwrap(), "let a = 3;\nlet b = 1;\n");
        assert!(files.edit("src/none.ts", &[("a", "b")]).is_err());
    }

    #[test]
    fn several_replacements_apply_in_order_or_not_at_all() {
        let mut files = Files::default();
        let before = "const W = 360;\nconst H = 640;\nlet a = W;\n";
        files.write(ENTRY, before).unwrap();
        // Each applies to what the one before left: the second finds the
        // text the first wrote.
        files
            .edit(
                ENTRY,
                &[
                    ("W = 360", "W = 700"),
                    ("700", "720"),
                    ("let a = W;", "let a = H;"),
                ],
            )
            .unwrap();
        assert_eq!(
            files.read(ENTRY).unwrap(),
            "const W = 720;\nconst H = 640;\nlet a = H;\n"
        );
        // One that does not apply leaves the file as it was, and says
        // which it was.
        let kept = files.read(ENTRY).unwrap().to_owned();
        let error = files
            .edit(ENTRY, &[("W = 720", "W = 1"), ("nowhere", "x")])
            .unwrap_err();
        assert!(error.starts_with("replacement 2 of 2:"), "{error}");
        assert!(error.contains("nothing was changed"), "{error}");
        assert_eq!(files.read(ENTRY).unwrap(), kept);
        // A text that an earlier replacement made twice is refused.
        let error = files
            .edit(ENTRY, &[("640", "720"), ("720", "1")])
            .unwrap_err();
        assert!(error.contains("2 times"), "{error}");
        assert_eq!(files.read(ENTRY).unwrap(), kept);
    }

    #[test]
    fn a_text_not_held_is_shown_where_it_parts_from_the_file() {
        let file = "const ACCENT = hex(1);\n\n\nfunction tapArea() {\n  return 1;\n}\n";
        let old = "const ACCENT = hex(1);\n\nconst PRIMARY = {";
        assert_eq!(
            parting(file, old),
            ": it holds its first 24 bytes, to line 3, then \"\\nfunction tapArea() {\\n  \
             return 1;\\n}\\n\" where old_text has \"const PRIMARY = {\""
        );
        // A start too short to tell the place says nothing.
        assert_eq!(parting(file, "const ACCENT = 2"), "");
        assert_eq!(parting(file, "x"), "");
        // The quotes are bounded, and cut between characters.
        let long = format!("{}\n{}", "a".repeat(20), "京".repeat(100));
        let said = parting(&long, &format!("{}\nb", "a".repeat(20)));
        assert!(said.len() < 2 * PARTING_QUOTE + 100, "{said}");
        assert!(said.contains("then \"京"), "{said}");
        let mut files = Files::default();
        files.write(ENTRY, file).unwrap();
        let error = files.edit(ENTRY, &[(old, "")]).unwrap_err();
        assert!(error.contains("to line 3"), "{error}");
        assert!(error.ends_with("nothing was changed"), "{error}");
    }

    #[test]
    fn an_edit_stays_within_its_bounds() {
        let mut files = Files::default();
        files.write(ENTRY, "x").unwrap();
        assert!(files.edit(ENTRY, &[]).unwrap_err().contains("1 to"));
        let many = vec![("x", "x"); MAX_EDITS + 1];
        let error = files.edit(ENTRY, &many).unwrap_err();
        assert!(error.contains(&format!("not {}", MAX_EDITS + 1)), "{error}");
        files.edit(ENTRY, &vec![("x", "x"); MAX_EDITS]).unwrap();
        // A text longer than a file is refused before it is searched for.
        let long = "x".repeat(MAX_FILE_BYTES + 1);
        assert!(
            files
                .edit(ENTRY, &[(&long, "y")])
                .unwrap_err()
                .contains("longer")
        );
        assert!(
            files
                .edit(ENTRY, &[("x", &long)])
                .unwrap_err()
                .contains("longer")
        );
        // Replacements that each fit but together make the file too
        // large write nothing.
        let half = "y".repeat(MAX_FILE_BYTES / 2 + 1);
        let error = files
            .edit(ENTRY, &[("x", &format!("{half}x")), ("x", &half)])
            .unwrap_err();
        assert!(error.contains("at most"), "{error}");
        assert_eq!(files.read(ENTRY).unwrap(), "x");
    }

    #[test]
    fn the_files_are_written_into_a_directory_emptied_first() {
        let dir = std::env::temp_dir().join(format!("wireos-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("left.ts"), "old").unwrap();
        let mut files = Files::default();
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
