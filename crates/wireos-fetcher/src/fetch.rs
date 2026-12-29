//! One fetch: a GET over HTTPS, of a host that resolves to public
//! addresses only, which are the ones connected to, so that a name
//! cannot resolve to a public address when checked and a private one
//! when connected to. Redirects are followed here, each checked as the
//! first URL was. No cookie, credential, or header of the app's is sent.

use std::io::{Cursor, Read};
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::Duration;

use image::{ImageFormat, ImageReader, Limits};
use reqwest::Url;
use reqwest::blocking::Client;

use crate::address::is_public;

/// The most bytes of a text: what fits, with the rest of a response, in
/// one message of the system channel, 64 KiB.
pub const MAX_TEXT_BYTES: usize = 48 * 1024;
/// The most bytes of a picture as it is fetched, and pixels on a side.
pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_IMAGE_SIDE: u32 = 4096;
/// The most memory decoding a picture may take.
const MAX_DECODE_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_REDIRECTS: usize = 5;
pub const TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_URL_LENGTH: usize = 2048;

/// What may be fetched besides public HTTPS hosts: in tests, a server
/// of the test's on the loopback, over HTTP.
#[derive(Clone, Copy, Debug, Default)]
pub struct Policy {
    pub loopback: bool,
}

/// What a fetch gives: its status, its body, and its type, if it says.
#[derive(Debug)]
pub struct Body {
    pub status: u16,
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
}

/// A picture, re-encoded as PNG: nothing of the file that was fetched
/// is served, only its pixels.
#[derive(Debug)]
pub struct Picture {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// The host of `url` and the addresses to connect to, if `url` may be
/// fetched.
pub fn check(url: &Url, policy: Policy) -> Result<(String, Vec<SocketAddr>), String> {
    let loopback_http = policy.loopback && url.scheme() == "http";
    if url.scheme() != "https" && !loopback_http {
        return Err(format!(
            "only https URLs can be fetched, not {}",
            url.scheme()
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("a URL with a user name or password cannot be fetched".into());
    }
    let host = url.host_str().ok_or("the URL has no host")?.to_owned();
    let port = url.port_or_known_default().ok_or("the URL has no port")?;
    if port != 443 && !policy.loopback {
        return Err(format!("only port 443 can be reached, not {port}"));
    }
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let addresses: Vec<SocketAddr> = (bare, port)
        .to_socket_addrs()
        .map_err(|error| format!("{host} cannot be found: {error}"))?
        .collect();
    if addresses.is_empty() {
        return Err(format!("{host} cannot be found"));
    }
    let allowed = |address: &SocketAddr| {
        is_public(address.ip()) || (policy.loopback && address.ip().is_loopback())
    };
    // A name with one address that is not public is refused whole: it
    // was made to reach inside.
    if let Some(inside) = addresses.iter().find(|address| !allowed(address)) {
        return Err(format!(
            "{host} is not on the public internet ({}), and cannot be reached",
            inside.ip()
        ));
    }
    Ok((host, addresses))
}

/// Fetches `url`, following redirects, with at most `limit` bytes of
/// body.
pub fn fetch(url: &str, limit: usize, policy: Policy) -> Result<Body, String> {
    if url.len() > MAX_URL_LENGTH {
        return Err(format!("a URL is at most {MAX_URL_LENGTH} characters"));
    }
    let mut url = Url::parse(url).map_err(|error| format!("not a URL: {error}"))?;
    for _ in 0..=MAX_REDIRECTS {
        let (host, addresses) = check(&url, policy)?;
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(TIMEOUT)
            .no_proxy()
            .user_agent("WireOS")
            .resolve_to_addrs(&host, &addresses)
            .build()
            .map_err(|error| format!("cannot fetch: {error}"))?;
        let mut response = client
            .get(url.clone())
            .send()
            .map_err(|error| format!("{host} cannot be reached: {}", plain(error)))?;
        let status = response.status();
        if status.is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| format!("{host} redirected nowhere"))?;
            url = url
                .join(location)
                .map_err(|_| format!("{host} redirected to what is not a URL"))?;
            continue;
        }
        if response
            .content_length()
            .is_some_and(|length| length > limit as u64)
        {
            return Err(format!("{host} answered with more than {limit} bytes"));
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let mut bytes = Vec::new();
        response
            .by_ref()
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("{host} stopped answering: {error}"))?;
        if bytes.len() > limit {
            return Err(format!("{host} answered with more than {limit} bytes"));
        }
        return Ok(Body {
            status: status.as_u16(),
            bytes,
            content_type,
        });
    }
    Err(format!("more than {MAX_REDIRECTS} redirects"))
}

/// The error without the URL, which the app knows.
fn plain(error: reqwest::Error) -> String {
    if error.is_timeout() {
        return format!("no answer within {} s", TIMEOUT.as_secs());
    }
    error.without_url().to_string()
}

/// `bytes` as a picture, if they are a PNG, JPEG, GIF, or WebP no larger
/// than [`MAX_IMAGE_SIDE`] on a side, re-encoded as PNG.
pub fn picture(bytes: &[u8]) -> Result<Picture, String> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "not a picture".to_owned())?;
    match reader.format() {
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::WebP) => {}
        _ => return Err("not a PNG, JPEG, GIF, or WebP picture".into()),
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE);
    limits.max_image_height = Some(MAX_IMAGE_SIDE);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    let mut reader = reader;
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| format!("the picture cannot be read: {error}"))?;
    let mut png = Vec::new();
    decoded
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|error| format!("the picture cannot be kept: {error}"))?;
    Ok(Picture {
        png,
        width: decoded.width(),
        height: decoded.height(),
    })
}

#[cfg(test)]
mod tests;
