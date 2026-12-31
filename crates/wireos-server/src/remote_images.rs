//! Images that the demo apps show but the repository does not hold: the
//! server downloads each from where it is published, scales it down to the
//! width it needs, and serves it at a path of its own.
//!
//! A display downloads images only from the origin its session came from
//! (design decision 9), so an image published elsewhere has to come
//! through this server. Each image is prepared once, when the server
//! starts, and kept in memory; a request that comes before it is ready
//! waits for it. If it cannot be prepared, requests get 502 Bad Gateway,
//! the display draws the background color instead, and the first request
//! after [`RETRY_AFTER`] tries again; requests until then get the failure
//! at once instead of each waiting for a download of its own.
//!
//! Each original is pinned by its SHA-256: a download with another hash is
//! refused. A verified original is kept in the [`DiskCache`], if there is
//! one, and read from there at the next start, verified again, instead of
//! downloaded. The original is kept, not the scaled image, so that the
//! pinned hash covers exactly the bytes the decoder parses, and nothing
//! the cache holds is served without being decoded and encoded again
//! here; scaling takes about a second.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use image::codecs::jpeg::JpegEncoder;
use tokio::sync::Mutex;

use crate::disk_cache::{DiskCache, sha256_hex};

/// An image published on another server.
pub struct RemoteImage {
    /// Where this server serves it, such as `/images/fuji.jpg`.
    pub path: &'static str,
    /// Where it is downloaded from.
    pub source: &'static str,
    /// The SHA-256 of what is downloaded, in lowercase hexadecimal.
    pub sha256: &'static str,
    /// It is scaled down to at most this many pixels wide.
    pub max_width: u32,
}

/// Mount Fuji over Lake Kawaguchi, with reeds in front, a photo by
/// Justin Chuang under CC BY 4.0
/// (<https://creativecommons.org/licenses/by/4.0/>), published in the
/// `media` repository, whose README credits it. The original is 8192 by
/// 5464 pixels, 7,360,839 bytes, its metadata removed; 6016 wide covers a
/// 6K screen. Its SHA-256 was computed with `sha256sum` from a download
/// of `source` on 2026-12-31. The file is never replaced there: a new
/// photo gets a new name in `media`, and its own hash here.
pub const FUJI: RemoteImage = RemoteImage {
    path: wireos_launcher::BACKGROUND_IMAGE,
    source: "https://raw.githubusercontent.com/wireos-dev/media/main/launcher-background-fuji.jpg",
    sha256: "4d980c5c49f2195718782dd6f05517c084ce07bf22e26ff453c66c23a1c47296",
    max_width: 6016,
};

/// Every image the server serves: the launcher's background.
pub const IMAGES: &[&RemoteImage] = &[&FUJI];

/// Largest download accepted, and largest file read from the cache, in
/// bytes.
const MAX_DOWNLOAD: usize = 64 << 20;
/// Largest image accepted, in pixels on each side, so that decoding stays
/// within a bounded amount of memory.
const MAX_SOURCE_SIDE: u32 = 16384;
const JPEG_QUALITY: u8 = 88;
/// How long a browser may keep an image without asking again.
const CACHE_SECONDS: u32 = 24 * 60 * 60;
/// Sent to the servers images come from, which ask automated clients to say
/// what they are.
const USER_AGENT: &str = "wireos-server (+https://github.com/wireos-dev/wireos)";

/// How long after a failed download requests get the failure without
/// downloading again.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// Where an image stands.
enum Slot {
    NotTried,
    Ready(Arc<Vec<u8>>),
    Failed { error: String, at: Instant },
}

/// Each image by path.
type Ready = HashMap<&'static str, Mutex<Slot>>;

/// The images, downloaded on demand and kept once ready.
#[derive(Clone)]
pub struct RemoteImages {
    client: reqwest::Client,
    ready: Arc<Ready>,
    /// Where the originals are kept between starts, if anywhere.
    cache: Option<DiskCache>,
}

impl RemoteImages {
    pub fn new(images: &[&'static RemoteImage], cache: Option<DiskCache>) -> RemoteImages {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(60))
            .build()
            .expect("an HTTP client");
        let ready = images
            .iter()
            .map(|image| (image.path, Mutex::new(Slot::NotTried)))
            .collect();
        RemoteImages {
            client,
            ready: Arc::new(ready),
            cache,
        }
    }

    /// Routes that serve `images`, which must be those given to
    /// [`RemoteImages::new`].
    pub fn routes(&self, images: &[&'static RemoteImage]) -> Router {
        images.iter().fold(Router::new(), |router, &image| {
            let this = self.clone();
            router.route(
                image.path,
                get(move || async move { this.respond(image).await }),
            )
        })
    }

    /// Starts downloading every image in the background, so that the first
    /// display does not wait.
    pub fn prefetch(&self, images: &[&'static RemoteImage]) {
        for &image in images {
            let this = self.clone();
            tokio::spawn(async move {
                if let Err(error) = this.get(image).await {
                    eprintln!("cannot prepare {}: {error}", image.path);
                }
            });
        }
    }

    async fn respond(&self, image: &'static RemoteImage) -> Response {
        match self.get(image).await {
            Ok(bytes) => (
                [
                    (header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg")),
                    (
                        header::CACHE_CONTROL,
                        HeaderValue::from_str(&format!("public, max-age={CACHE_SECONDS}"))
                            .expect("a valid header"),
                    ),
                ],
                bytes.as_ref().clone(),
            )
                .into_response(),
            Err(error) => (StatusCode::BAD_GATEWAY, error).into_response(),
        }
    }

    /// The image, ready to serve: downloaded and scaled the first time, and
    /// again after a failure once [`RETRY_AFTER`] has passed.
    pub async fn get(&self, image: &'static RemoteImage) -> Result<Arc<Vec<u8>>, String> {
        let slot = self
            .ready
            .get(image.path)
            .ok_or_else(|| format!("{} is not a known image", image.path))?;
        // Held while downloading, so that requests in the meantime wait
        // instead of downloading again.
        let mut slot = slot.lock().await;
        match &*slot {
            Slot::Ready(bytes) => return Ok(bytes.clone()),
            Slot::Failed { error, at } if at.elapsed() < RETRY_AFTER => return Err(error.clone()),
            _ => {}
        }
        let (scaled, from) = match self.prepare(image).await {
            Ok(prepared) => prepared,
            Err(error) => {
                *slot = Slot::Failed {
                    error: error.clone(),
                    at: Instant::now(),
                };
                return Err(error);
            }
        };
        println!(
            "Prepared {} from {from} ({} bytes)",
            image.path,
            scaled.len()
        );
        let bytes = Arc::new(scaled);
        *slot = Slot::Ready(bytes.clone());
        Ok(bytes)
    }

    /// The image scaled, and where its original came from.
    async fn prepare(&self, image: &'static RemoteImage) -> Result<(Vec<u8>, String), String> {
        let (original, from) = self.original(image).await?;
        let max_width = image.max_width;
        let scaled = tokio::task::spawn_blocking(move || scale_down(&original, max_width))
            .await
            .map_err(|error| format!("scaling failed: {error}"))??;
        Ok((scaled, from))
    }

    /// The original, with its pinned hash: from the cache if it holds it,
    /// else downloaded and then kept there.
    async fn original(&self, image: &'static RemoteImage) -> Result<(Vec<u8>, String), String> {
        if let Some(cache) = &self.cache {
            let reading = cache.clone();
            let read =
                tokio::task::spawn_blocking(move || reading.read(image.sha256, MAX_DOWNLOAD))
                    .await
                    .map_err(|error| format!("reading the cache failed: {error}"))?;
            match read {
                Ok(Some(bytes)) => {
                    let from = format!("the cache, {}", cache.path(image.sha256).display());
                    return Ok((bytes, from));
                }
                Ok(None) => {}
                Err(why) => eprintln!("{why}; downloading {} again", image.source),
            }
        }
        let downloaded = self.download(image.source).await?;
        let found = sha256_hex(&downloaded);
        if found != image.sha256 {
            return Err(format!(
                "refused {}: its SHA-256 is {found}, not the pinned {}",
                image.source, image.sha256
            ));
        }
        let Some(cache) = self.cache.clone() else {
            return Ok((downloaded, image.source.to_owned()));
        };
        let hash = image.sha256;
        let (downloaded, kept, path) = tokio::task::spawn_blocking(move || {
            let kept = cache.write(hash, &downloaded);
            (downloaded, kept, cache.path(hash))
        })
        .await
        .map_err(|error| format!("writing the cache failed: {error}"))?;
        match kept {
            Ok(()) => println!("Kept {} in {}", image.source, path.display()),
            Err(error) => eprintln!(
                "warning: cannot keep {} in {}, so it is downloaded again at the next start: {error}",
                image.source,
                path.display()
            ),
        }
        Ok((downloaded, image.source.to_owned()))
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut response = self
            .client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| format!("cannot download {url}: {error}"))?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| format!("cannot download {url}: {error}"))?
        {
            if bytes.len() + chunk.len() > MAX_DOWNLOAD {
                return Err(format!("{url} is larger than {MAX_DOWNLOAD} bytes"));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(bytes)
    }
}

/// `bytes`, an image, as a JPEG at most `max_width` pixels wide, keeping its
/// aspect ratio. Smaller images keep their size. Re-encoding even those
/// means that only what this server made is ever served.
pub fn scale_down(bytes: &[u8], max_width: u32) -> Result<Vec<u8>, String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_SIDE);
    limits.max_image_height = Some(MAX_SOURCE_SIDE);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| format!("cannot decode: {error}"))?;
    let scaled = if decoded.width() > max_width {
        let height = (u64::from(decoded.height()) * u64::from(max_width)
            / u64::from(decoded.width()))
        .max(1) as u32;
        // An area average in integers: resize_exact would first make a
        // float image as wide as the original, some 600 MB for a 9363-pixel
        // photo.
        decoded.thumbnail_exact(max_width, height)
    } else {
        decoded
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(&scaled.to_rgb8())
        .map_err(|error| format!("cannot encode: {error}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::disk_cache::tests::TempDir;

    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        let pixels = image::RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 90)
            .encode_image(&pixels)
            .unwrap();
        out
    }

    fn size(bytes: &[u8]) -> (u32, u32) {
        let decoded = image::load_from_memory(bytes).unwrap();
        (decoded.width(), decoded.height())
    }

    #[test]
    fn large_images_are_scaled_down_keeping_their_shape() {
        assert_eq!(size(&scale_down(&jpeg(300, 200), 120).unwrap()), (120, 80));
        // Smaller ones keep their size.
        assert_eq!(size(&scale_down(&jpeg(100, 50), 120).unwrap()), (100, 50));
    }

    #[test]
    fn what_is_not_an_image_is_refused() {
        assert!(scale_down(b"<html>not found</html>", 120).is_err());
    }

    #[test]
    fn a_thin_image_keeps_at_least_one_pixel_of_height() {
        assert_eq!(size(&scale_down(&jpeg(2000, 1), 100).unwrap()), (100, 1));
    }

    #[test]
    fn an_image_wider_than_a_source_may_be_is_refused() {
        let error = scale_down(&jpeg(MAX_SOURCE_SIDE + 1, 1), 120).unwrap_err();
        assert!(error.contains("cannot decode"), "{error}");
    }

    /// A server that publishes `body`, or fails without one, at one
    /// path, and counts the requests; and the URL of that path.
    async fn publish(body: Option<Vec<u8>>) -> (&'static str, Arc<AtomicUsize>) {
        let downloads = Arc::new(AtomicUsize::new(0));
        let counter = downloads.clone();
        let published = Router::new().route(
            "/galaxy.jpg",
            get(move || {
                counter.fetch_add(1, Ordering::SeqCst);
                let body = body.clone();
                async move { body.ok_or(StatusCode::SERVICE_UNAVAILABLE) }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, published).await });
        let source = Box::leak(format!("http://{address}/galaxy.jpg").into_boxed_str());
        (source, downloads)
    }

    /// An image at `source` pinned to `sha256`, served at a path of its own.
    fn pinned(source: &'static str, sha256: String) -> &'static RemoteImage {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = format!("/images/{}.jpg", NEXT.fetch_add(1, Ordering::SeqCst));
        Box::leak(Box::new(RemoteImage {
            path: Box::leak(path.into_boxed_str()),
            source,
            sha256: Box::leak(sha256.into_boxed_str()),
            max_width: 200,
        }))
    }

    #[test]
    fn every_pinned_hash_is_a_sha_256() {
        for image in IMAGES {
            assert_eq!(image.sha256.len(), 64, "{}", image.path);
            assert!(
                image
                    .sha256
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            );
        }
    }

    #[tokio::test]
    async fn an_image_is_downloaded_once_and_then_served_from_memory() {
        let original = jpeg(400, 300);
        let (source, downloads) = publish(Some(original.clone())).await;
        let image = pinned(source, sha256_hex(&original));
        let images = RemoteImages::new(&[image], None);
        let first = images.get(image).await.unwrap();
        let second = images.get(image).await.unwrap();
        assert_eq!(size(&first), (200, 150));
        assert_eq!(first, second);
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_image_is_served_as_a_jpeg_kept_a_day_and_a_failure_as_a_bad_gateway() {
        let original = jpeg(40, 30);
        let (source, _) = publish(Some(original.clone())).await;
        let image = pinned(source, sha256_hex(&original));
        let images = RemoteImages::new(&[image], None);
        let response = images.respond(image).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            format!("public, max-age={CACHE_SECONDS}").as_str()
        );

        let (down, _) = publish(None).await;
        let failing = pinned(down, sha256_hex(&original));
        let images = RemoteImages::new(&[failing], None);
        assert_eq!(
            images.respond(failing).await.status(),
            StatusCode::BAD_GATEWAY
        );
        // An image it was not made with is not fetched at all.
        let error = images.get(image).await.unwrap_err();
        assert!(error.contains("not a known image"), "{error}");
    }

    #[tokio::test]
    async fn a_download_whose_hash_differs_from_the_pinned_one_is_refused() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        // A valid image, but not the one pinned.
        let (source, _) = publish(Some(jpeg(400, 300))).await;
        let image = pinned(source, sha256_hex(b"the pinned photo"));
        let images = RemoteImages::new(&[image], Some(cache.clone()));
        let error = images.get(image).await.unwrap_err();
        assert!(error.contains("not the pinned"), "{error}");
        // Nor is it kept.
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn the_next_start_reads_the_cache_and_downloads_nothing() {
        let temp = TempDir::new();
        let original = jpeg(400, 300);
        let (source, downloads) = publish(Some(original.clone())).await;
        let image = pinned(source, sha256_hex(&original));
        let first = RemoteImages::new(&[image], Some(DiskCache::open(&temp.0).unwrap()));
        let served = first.get(image).await.unwrap();
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
        let cache = DiskCache::open(&temp.0).unwrap();
        assert_eq!(fs::read(cache.path(image.sha256)).unwrap(), original);

        // A new server, as after a restart.
        let second = RemoteImages::new(&[image], Some(cache));
        assert_eq!(second.get(image).await.unwrap(), served);
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_cached_photo_serves_while_its_source_is_down() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let original = jpeg(400, 300);
        let hash = sha256_hex(&original);
        cache.write(&hash, &original).unwrap();
        let (source, downloads) = publish(None).await;
        let image = pinned(source, hash);
        let images = RemoteImages::new(&[image], Some(cache));
        assert_eq!(size(&images.get(image).await.unwrap()), (200, 150));
        assert_eq!(downloads.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_corrupted_cache_is_discarded_and_the_photo_downloaded_again() {
        let temp = TempDir::new();
        let cache = DiskCache::open(&temp.0).unwrap();
        let original = jpeg(400, 300);
        let hash = sha256_hex(&original);
        // Another image under the photo's name: valid, but not the photo.
        fs::write(cache.path(&hash), jpeg(300, 300)).unwrap();
        let (source, downloads) = publish(Some(original.clone())).await;
        let image = pinned(source, hash);
        let images = RemoteImages::new(&[image], Some(cache.clone()));
        assert_eq!(size(&images.get(image).await.unwrap()), (200, 150));
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
        // And what was downloaded replaced it.
        assert_eq!(fs::read(cache.path(image.sha256)).unwrap(), original);
    }

    #[tokio::test]
    async fn a_failed_download_is_tried_again_only_after_a_while() {
        let (source, downloads) = publish(None).await;
        let image = pinned(source, sha256_hex(b"anything"));
        let images = RemoteImages::new(&[image], None);
        assert!(images.get(image).await.is_err());
        // Right after, the failure is answered without downloading.
        assert!(images.get(image).await.is_err());
        assert_eq!(downloads.load(Ordering::SeqCst), 1);
        // Once the wait is over, the next request downloads again.
        if let Slot::Failed { at, .. } = &mut *images.ready[image.path].lock().await {
            *at -= RETRY_AFTER;
        }
        assert!(images.get(image).await.is_err());
        assert_eq!(downloads.load(Ordering::SeqCst), 2);
    }
}
