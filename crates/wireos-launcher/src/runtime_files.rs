//! The files of the machine that a generated app's runtime needs to
//! start, and nothing else: its ELF interpreter and the shared libraries
//! that the interpreter loads for it.
//!
//! An app a model wrote sees these, bound one by one, in place of the
//! machine's `/usr`: no shell, no other program, no setuid file, and no
//! library that its runtime does not load (design decision 37).
//!
//! The list is resolved on the machine the app runs on, when it is first
//! needed, by the one program that decides it: the runtime's own
//! interpreter, asked with `--list`, as `ldd` asks it. Nothing of the
//! build machine is recorded, so a kit installed elsewhere, on another
//! distribution, binds what that machine's loader loads. The
//! interpreter only maps the libraries and prints where they are; it
//! runs none of the runtime's code, and the runtime is the kit's, which
//! is trusted.

use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::SystemTime;

/// What `runtime` needs of the machine to start: absolute paths, as the
/// kernel and the interpreter open them, sorted and without repeats.
/// Kept for as long as the file is unchanged.
pub fn needed(runtime: &Path) -> io::Result<Vec<PathBuf>> {
    type Key = (PathBuf, Option<SystemTime>);
    static KNOWN: Mutex<Option<HashMap<Key, Vec<PathBuf>>>> = Mutex::new(None);
    let key = (
        runtime.to_path_buf(),
        std::fs::metadata(runtime)?.modified().ok(),
    );
    if let Some(files) = KNOWN.lock().unwrap().get_or_insert_default().get(&key) {
        return Ok(files.clone());
    }
    let files = resolve(runtime)?;
    KNOWN
        .lock()
        .unwrap()
        .get_or_insert_default()
        .insert(key, files.clone());
    Ok(files)
}

fn resolve(runtime: &Path) -> io::Result<Vec<PathBuf>> {
    let interpreter = interpreter(&mut std::fs::File::open(runtime)?)?;
    // With no environment, as in the sandbox: no LD_LIBRARY_PATH or
    // LD_PRELOAD of the launcher's changes what is found.
    let output = Command::new(&interpreter)
        .arg("--list")
        .arg(runtime)
        .env_clear()
        .output()
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "cannot ask {} for the libraries: {error}",
                    interpreter.display()
                ),
            )
        })?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "{} --list {} failed: {}",
            interpreter.display(),
            runtime.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let mut files = listed(&String::from_utf8_lossy(&output.stdout))?;
    files.push(interpreter);
    files.sort();
    files.dedup();
    Ok(files)
}

/// The path in the `PT_INTERP` header of a 64-bit little-endian ELF
/// file, the program that the kernel starts it with.
fn interpreter(file: &mut (impl Read + Seek)) -> io::Result<PathBuf> {
    let invalid = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_owned());
    let mut header = [0u8; 64];
    file.read_exact(&mut header)?;
    if header[..4] != *b"\x7fELF" || header[4] != 2 || header[5] != 1 {
        return Err(invalid(
            "the runtime is not a 64-bit little-endian ELF file",
        ));
    }
    let u16_at = |bytes: &[u8], at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u64_at =
        |bytes: &[u8], at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
    let (offset, size, count) = (
        u64_at(&header, 0x20),
        usize::from(u16_at(&header, 0x36)),
        usize::from(u16_at(&header, 0x38)),
    );
    if size < 56 {
        return Err(invalid("the runtime's program headers are too small"));
    }
    let mut headers = vec![0u8; size * count];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut headers)?;
    const PT_INTERP: u32 = 3;
    const MAX_PATH: u64 = 4096;
    for entry in headers.chunks_exact(size) {
        if u32::from_le_bytes(entry[..4].try_into().unwrap()) != PT_INTERP {
            continue;
        }
        let (at, length) = (u64_at(entry, 8), u64_at(entry, 32));
        if length == 0 || length > MAX_PATH {
            return Err(invalid("the runtime's interpreter has no path"));
        }
        let mut path = vec![0u8; length as usize];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut path)?;
        let path = path.split(|&byte| byte == 0).next().unwrap_or_default();
        let path = PathBuf::from(String::from_utf8_lossy(path).into_owned());
        return absolute(path);
    }
    Err(invalid(
        "the runtime has no interpreter: a static program is not expected",
    ))
}

/// The files that the interpreter's `--list` printed: one line each,
/// `name => /path (0x…)` or `/path (0x…)`; the vDSO, which the kernel
/// maps and is no file, has no path.
fn listed(said: &str) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for line in said.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let found = line.split_once(" => ").map_or(line, |(_, found)| found);
        if found.starts_with("not found") {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("the runtime needs a library the machine has not: {line}"),
            ));
        }
        let path = found.split_once(" (").map_or(found, |(path, _)| path);
        if path.contains('/') {
            files.push(absolute(PathBuf::from(path))?);
        }
    }
    Ok(files)
}

/// `path`, if it is absolute and names no parent, so that it is bound
/// where the loader opens it and nowhere else.
fn absolute(path: PathBuf) -> io::Result<PathBuf> {
    let plain = path.is_absolute()
        && path
            .components()
            .all(|part| !matches!(part, std::path::Component::ParentDir));
    if plain {
        Ok(path)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} is not an absolute path", path.display()),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loaders_list_gives_each_library_and_the_interpreter() {
        let said = "\tlinux-vdso.so.1 (0x00007ffd)\n\
            \tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x00007f60)\n\
            \t/lib64/ld-linux-x86-64.so.2 (0x00007f61)\n\
            \tlibm.so.6 => /usr/lib/libm.so.6 (0x00007f62)\n";
        assert_eq!(
            listed(said).unwrap(),
            [
                "/lib/x86_64-linux-gnu/libc.so.6",
                "/lib64/ld-linux-x86-64.so.2",
                "/usr/lib/libm.so.6"
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn a_missing_library_or_a_relative_path_is_refused() {
        let missing = listed("\tlibfoo.so.1 => not found\n").unwrap_err();
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);
        assert!(listed("\tlibc.so.6 => lib/libc.so.6 (0x1)\n").is_err());
        assert!(listed("\tlibc.so.6 => /lib/../etc/x (0x1)\n").is_err());
    }

    /// A minimal ELF file: the header, and one program header of type
    /// `kind` that points at `path`.
    fn elf(kind: u32, path: &[u8]) -> Vec<u8> {
        let mut file = vec![0u8; 64 + 56];
        file[..6].copy_from_slice(b"\x7fELF\x02\x01");
        file[0x20..0x28].copy_from_slice(&64u64.to_le_bytes());
        file[0x36..0x38].copy_from_slice(&56u16.to_le_bytes());
        file[0x38..0x3a].copy_from_slice(&1u16.to_le_bytes());
        file[64..68].copy_from_slice(&kind.to_le_bytes());
        file[72..80].copy_from_slice(&120u64.to_le_bytes());
        file[96..104].copy_from_slice(&(path.len() as u64).to_le_bytes());
        file.extend_from_slice(path);
        file
    }

    #[test]
    fn the_interpreter_is_read_from_the_elf_header() {
        let file = elf(3, b"/lib/ld-musl-x86_64.so.1\0");
        assert_eq!(
            interpreter(&mut io::Cursor::new(file)).unwrap(),
            Path::new("/lib/ld-musl-x86_64.so.1")
        );
        assert!(interpreter(&mut io::Cursor::new(elf(1, b"/x\0"))).is_err());
        assert!(interpreter(&mut io::Cursor::new(elf(3, b"ld.so\0"))).is_err());
        assert!(interpreter(&mut io::Cursor::new(b"#!/bin/sh\n".repeat(20))).is_err());
    }

    /// On this machine, the kit's Bun, where make-world.sh built it.
    #[test]
    fn the_kits_runtime_needs_its_interpreter_and_libc_and_no_program() {
        let bun = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/generator/bin/bun");
        if !bun.is_file() {
            eprintln!("skipped: no generator kit in out/generator");
            return;
        }
        let files = needed(&bun).unwrap();
        assert!(
            files.iter().any(|file| file.ends_with("libc.so.6")),
            "{files:?}"
        );
        assert!(files.iter().all(|file| file.is_file()), "{files:?}");
        assert!(
            files
                .iter()
                .all(|file| file.file_name().unwrap().to_string_lossy().contains(".so")),
            "{files:?}"
        );
        assert_eq!(needed(&bun).unwrap(), files);
    }
}
