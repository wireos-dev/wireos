//! A directory where the server keeps what it downloaded, so that a
//! restart need not download it again: in an installation, the
//! `CacheDirectory=` that systemd makes, `/var/cache/wireos`; in
//! development, `out/cache`. No app's sandbox binds either.
//!
//! Nothing read from it is trusted. Each file is named for the SHA-256
//! of what it must hold, a hash that the code pins, and is used only if
//! what it holds has that hash; any other is removed, and the caller
//! downloads again. So whoever can write the directory, the server's own
//! user, can make the server download again, and nothing else.
//!
//! A file is written to a new temporary file beside it, synced, and
//! renamed over it, so that a crash leaves either the old file or the
//! new one, never a part. Neither the temporary file nor the file read
//! is opened through a symbolic link.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use aws_lc_rs::digest;

/// What the name of every file this code writes begins with, followed by
/// the SHA-256 of what it holds in hexadecimal.
const PREFIX: &str = "sha256-";
/// What a temporary file's name ends with; it begins with a dot and
/// [`PREFIX`].
const TEMP_SUFFIX: &str = ".tmp";

/// The SHA-256 of `bytes`, in lowercase hexadecimal.
pub fn sha256_hex(bytes: &[u8]) -> String {
    digest::digest(&digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Whether `hash` is a SHA-256 in lowercase hexadecimal, which is all a
/// file's name is made of besides [`PREFIX`].
fn is_sha256_hex(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The directory, checked to be this user's alone to write.
#[derive(Clone, Debug)]
pub struct DiskCache {
    dir: PathBuf,
}

impl DiskCache {
    /// The cache in `dir`, which is made, with mode 700, if it is not
    /// there; its parent must be. Refused if it is not a directory, a
    /// symbolic link included, is another user's, or others may write to
    /// it.
    pub fn open(dir: &Path) -> Result<DiskCache, String> {
        match fs::DirBuilder::new().mode(0o700).create(dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(format!("cannot make {}: {error}", dir.display())),
        }
        let metadata = fs::symlink_metadata(dir)
            .map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
        if !metadata.is_dir() {
            return Err(format!("{} is not a directory", dir.display()));
        }
        // SAFETY: geteuid has no preconditions and cannot fail.
        let me = unsafe { libc::geteuid() };
        if metadata.uid() != me {
            return Err(format!("{} is another user's", dir.display()));
        }
        if metadata.mode() & 0o022 != 0 {
            return Err(format!(
                "others may write to {}, whose mode is {:o}",
                dir.display(),
                metadata.mode() & 0o777
            ));
        }
        Ok(DiskCache {
            dir: dir.to_owned(),
        })
    }

    /// Where the file that must hold what has the SHA-256 `sha256` is.
    pub fn path(&self, sha256: &str) -> PathBuf {
        self.dir.join(format!("{PREFIX}{sha256}"))
    }

    /// What the file of `sha256` holds, or `None` if there is none. A file
    /// that is not a regular file, is larger than `max` bytes, cannot be
    /// read, or does not have that hash is removed, and the error says
    /// why.
    pub fn read(&self, sha256: &str, max: usize) -> Result<Option<Vec<u8>>, String> {
        let path = self.path(sha256);
        let discard = |why: String| {
            let _ = fs::remove_file(&path);
            Err(format!("discarded {}: {why}", path.display()))
        };
        // O_NONBLOCK, so that a FIFO put there cannot keep the open
        // waiting; it changes nothing for a regular file.
        let file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path);
        let file = match file {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return discard(format!("cannot open it: {error}")),
        };
        match file.metadata() {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return discard("it is not a regular file".to_owned()),
            Err(error) => return discard(format!("cannot read it: {error}")),
        }
        let mut bytes = Vec::new();
        if let Err(error) = file.take(max as u64 + 1).read_to_end(&mut bytes) {
            return discard(format!("cannot read it: {error}"));
        }
        if bytes.len() > max {
            return discard(format!("it is larger than {max} bytes"));
        }
        let found = sha256_hex(&bytes);
        if found != sha256 {
            return discard(format!("its SHA-256 is {found}"));
        }
        Ok(Some(bytes))
    }

    /// Keeps `bytes`, whose SHA-256 is `sha256`, in the file of that hash,
    /// replacing what is there in one rename. The file has mode 600.
    pub fn write(&self, sha256: &str, bytes: &[u8]) -> io::Result<()> {
        if !is_sha256_hex(sha256) || sha256_hex(bytes) != sha256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the bytes do not have the SHA-256 given",
            ));
        }
        // Named for this process as well, so that two servers that share
        // the directory never write the same temporary file.
        let temp = self.dir.join(format!(
            ".{PREFIX}{sha256}.{}{TEMP_SUFFIX}",
            std::process::id()
        ));
        let _ = fs::remove_file(&temp);
        let written = (|| {
            // create_new is O_EXCL, which fails on a symbolic link
            // already; O_NOFOLLOW says so twice.
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&temp)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            // rename replaces a symbolic link at the path, never follows it.
            fs::rename(&temp, self.path(sha256))?;
            // The rename itself is durable once the directory is synced.
            File::open(&self.dir)?.sync_all()
        })();
        if written.is_err() {
            let _ = fs::remove_file(&temp);
        }
        written
    }

    /// Removes the files this code wrote, by their names, but those of
    /// the hashes in `keep`: the photos no longer pinned, and temporary
    /// files a crash left. Anything else in the directory is left alone.
    /// Returns the names removed.
    pub fn remove_stale(&self, keep: &[&str]) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut removed = Vec::new();
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let stale = if let Some(hash) = name.strip_prefix(PREFIX) {
                is_sha256_hex(hash) && !keep.contains(&hash)
            } else {
                name.strip_prefix('.')
                    .and_then(|rest| rest.strip_prefix(PREFIX))
                    .is_some_and(|rest| rest.ends_with(TEMP_SUFFIX))
            };
            if stale && fs::remove_file(entry.path()).is_ok() {
                removed.push(name);
            }
        }
        removed.sort();
        removed
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A new empty directory under the system's temporary directory,
    /// removed when dropped.
    pub(crate) struct TempDir(pub PathBuf);

    impl TempDir {
        pub(crate) fn new() -> TempDir {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "wireos-server-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Larger than any test writes.
    const MAX: usize = 1 << 20;

    #[test]
    fn the_hash_is_sha_256() {
        // The SHA-256 of "abc", from FIPS 180-2, appendix B.1.
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn what_is_written_is_read_back_and_nothing_else_is_left() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let hash = sha256_hex(b"photo");
        assert_eq!(cache.read(&hash, MAX), Ok(None));
        cache.write(&hash, b"photo").unwrap();
        assert_eq!(cache.read(&hash, MAX), Ok(Some(b"photo".to_vec())));
        // No temporary file is left beside it.
        assert_eq!(names(&temp.0), [format!("sha256-{hash}")]);
        let mode = fs::metadata(cache.path(&hash)).unwrap().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn a_write_that_fails_leaves_no_partial_file() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let hash = sha256_hex(b"photo");
        // A directory that is not empty in its place makes the rename fail
        // after the temporary file was written.
        fs::create_dir(cache.path(&hash)).unwrap();
        fs::write(cache.path(&hash).join("inside"), b"").unwrap();
        assert!(cache.write(&hash, b"photo").is_err());
        assert_eq!(names(&temp.0), [format!("sha256-{hash}")]);
    }

    #[test]
    fn bytes_of_another_hash_are_not_written() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let hash = sha256_hex(b"photo");
        assert!(cache.write(&hash, b"something else").is_err());
        assert!(cache.write("../escape", b"photo").is_err());
        assert!(names(&temp.0).is_empty());
    }

    #[test]
    fn a_file_whose_hash_differs_is_removed() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let hash = sha256_hex(b"photo");
        cache.write(&hash, b"photo").unwrap();
        // Rewritten, as by another process of the same user.
        fs::write(cache.path(&hash), b"phot0").unwrap();
        let error = cache.read(&hash, MAX).unwrap_err();
        assert!(error.contains("its SHA-256 is"), "{error}");
        assert!(!cache.path(&hash).exists());
        // Truncated, as by a crash in a writer that did not rename.
        fs::write(cache.path(&hash), b"pho").unwrap();
        assert!(cache.read(&hash, MAX).is_err());
        assert!(!cache.path(&hash).exists());
        // Too large is refused before it is hashed.
        fs::write(cache.path(&hash), b"photo").unwrap();
        assert!(cache.read(&hash, 4).unwrap_err().contains("larger"));
    }

    #[test]
    fn a_symbolic_link_is_neither_read_nor_written_through() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let hash = sha256_hex(b"photo");
        // A file elsewhere that holds the right bytes, and a link to it.
        let elsewhere = TempDir::new();
        let target = elsewhere.0.join("target");
        fs::write(&target, b"photo").unwrap();
        std::os::unix::fs::symlink(&target, cache.path(&hash)).unwrap();
        assert!(cache.read(&hash, MAX).is_err());
        // The link is removed, not what it points to.
        assert!(fs::symlink_metadata(cache.path(&hash)).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"photo");

        // Writing replaces a link with a file, and leaves its target be.
        std::os::unix::fs::symlink(&target, cache.path(&hash)).unwrap();
        fs::write(&target, b"untouched").unwrap();
        cache.write(&hash, b"photo").unwrap();
        assert!(fs::symlink_metadata(cache.path(&hash)).unwrap().is_file());
        assert_eq!(fs::read(&target).unwrap(), b"untouched");

        // A link where the temporary file goes is not written through.
        let temp_path = temp.0.join(format!(
            ".sha256-{hash}.{}{TEMP_SUFFIX}",
            std::process::id()
        ));
        fs::remove_file(cache.path(&hash)).unwrap();
        std::os::unix::fs::symlink(&target, &temp_path).unwrap();
        cache.write(&hash, b"photo").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"untouched");
        assert_eq!(cache.read(&hash, MAX), Ok(Some(b"photo".to_vec())));
    }

    #[test]
    fn a_fifo_does_not_block_the_read() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let hash = sha256_hex(b"photo");
        let path = std::ffi::CString::new(cache.path(&hash).into_os_string().into_encoded_bytes())
            .unwrap();
        // SAFETY: path is a valid NUL-terminated string.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        assert!(
            cache
                .read(&hash, MAX)
                .unwrap_err()
                .contains("not a regular file")
        );
    }

    #[test]
    fn a_directory_that_others_may_write_or_a_link_is_refused() {
        let temp = TempDir::new();
        // Made, with mode 700, when it is not there.
        let made = temp.0.join("cache");
        DiskCache::open(&made).unwrap();
        assert_eq!(fs::metadata(&made).unwrap().mode() & 0o777, 0o700);

        fs::set_permissions(&made, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(
            DiskCache::open(&made)
                .unwrap_err()
                .contains("others may write")
        );
        fs::set_permissions(&made, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(DiskCache::open(&made).is_ok());

        let link = temp.0.join("link");
        std::os::unix::fs::symlink(&made, &link).unwrap();
        assert!(
            DiskCache::open(&link)
                .unwrap_err()
                .contains("not a directory")
        );
        let file = temp.0.join("file");
        fs::write(&file, b"").unwrap();
        assert!(DiskCache::open(&file).is_err());
    }

    #[test]
    fn only_what_this_code_wrote_and_no_longer_needs_is_removed() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let kept = sha256_hex(b"new photo");
        let old = sha256_hex(b"old photo");
        cache.write(&kept, b"new photo").unwrap();
        cache.write(&old, b"old photo").unwrap();
        let left_by_crash = format!(".sha256-{kept}.12345{TEMP_SUFFIX}");
        fs::write(temp.0.join(&left_by_crash), b"new ph").unwrap();
        for other in ["notes.txt", "sha256-not-a-hash", ".hidden"] {
            fs::write(temp.0.join(other), b"").unwrap();
        }
        let removed = cache.remove_stale(&[&kept]);
        assert_eq!(removed, [left_by_crash, format!("sha256-{old}")]);
        assert_eq!(
            names(&temp.0),
            [
                ".hidden".to_owned(),
                "notes.txt".to_owned(),
                format!("sha256-{kept}"),
                "sha256-not-a-hash".to_owned(),
            ]
        );
    }
}
