use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::thread;

use image::{ImageFormat, RgbImage};

use super::*;

const STRICT: Policy = Policy { loopback: false };
const LOOPBACK: Policy = Policy { loopback: true };

/// A server on the loopback that answers each connection with what
/// `answer` gives for the path asked for, and the URL it is at.
fn serve(answer: impl Fn(&str) -> Vec<u8> + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            // The headers, which the tests do not read.
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                line.clear();
            }
            let path = first.split(' ').nth(1).unwrap_or("/").to_owned();
            let _ = stream.write_all(&answer(&path));
        }
    });
    url
}

fn ok(body: &[u8]) -> Vec<u8> {
    let mut response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(body);
    response
}

fn redirect(to: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
    )
    .into_bytes()
}

#[test]
fn loopback_private_and_metadata_hosts_and_plain_http_are_refused() {
    for url in [
        "http://example.com/",
        "https://127.0.0.1/",
        "https://localhost/",
        "https://169.254.169.254/latest/meta-data/",
        "https://10.0.0.1/",
        "https://[::1]/",
        "https://user:secret@example.com/",
        "https://example.com:8443/",
        "file:///etc/passwd",
    ] {
        assert!(fetch(url, 1024, STRICT).is_err(), "{url} is refused");
    }
    let error = fetch("https://127.0.0.1/", 1024, STRICT).unwrap_err();
    assert!(error.contains("not on the public internet"), "{error}");
}

#[test]
fn a_text_is_fetched_with_its_status_and_type() {
    let url = serve(|_| ok(b"{\"temperature\":12}"));
    let body = fetch(&format!("{url}/v1/forecast"), 1024, LOOPBACK).unwrap();
    assert_eq!(body.status, 200);
    assert_eq!(body.bytes, b"{\"temperature\":12}");
    assert_eq!(body.content_type.as_deref(), Some("text/plain"));
}

#[test]
fn a_body_over_the_limit_is_refused_whether_or_not_its_length_is_said() {
    let url = serve(|path| {
        if path == "/said" {
            ok(&[b'x'; 2000])
        } else {
            let mut response = b"HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n".to_vec();
            response.extend_from_slice(&[b'x'; 2000]);
            response
        }
    });
    for path in ["/said", "/unsaid"] {
        let error = fetch(&format!("{url}{path}"), 1000, LOOPBACK).unwrap_err();
        assert!(error.contains("more than 1000 bytes"), "{path}: {error}");
    }
}

#[test]
fn redirects_are_followed_and_each_is_checked() {
    let url = serve(|path| match path {
        "/moved" => redirect("/here"),
        "/here" => ok(b"here"),
        "/inside" => redirect("http://169.254.169.254/latest/meta-data/"),
        "/private" => redirect("http://192.168.1.1/"),
        _ => redirect("/loop"),
    });
    let body = fetch(&format!("{url}/moved"), 1024, LOOPBACK).unwrap();
    assert_eq!(body.bytes, b"here");
    for path in ["/inside", "/private"] {
        let error = fetch(&format!("{url}{path}"), 1024, LOOPBACK).unwrap_err();
        assert!(
            error.contains("not on the public internet"),
            "{path}: {error}"
        );
    }
    let error = fetch(&format!("{url}/loop"), 1024, LOOPBACK).unwrap_err();
    assert!(error.contains("redirects"), "{error}");
}

fn encoded(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Vec::new();
    RgbImage::new(width, height)
        .write_to(&mut Cursor::new(&mut bytes), format)
        .unwrap();
    bytes
}

#[test]
fn a_picture_is_re_encoded_as_png_with_its_size() {
    let picture = picture(&encoded(32, 16, ImageFormat::Jpeg)).unwrap();
    assert_eq!((picture.width, picture.height), (32, 16));
    assert!(picture.png.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn what_is_not_a_picture_and_a_picture_too_large_are_refused() {
    assert!(picture(b"<html>not a picture</html>").is_err());
    let error = picture(&encoded(MAX_IMAGE_SIDE + 1, 1, ImageFormat::Png)).unwrap_err();
    assert!(error.contains("cannot be read"), "{error}");
}
