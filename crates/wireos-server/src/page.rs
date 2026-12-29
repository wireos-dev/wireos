//! The web display's page, with the system's title.
//!
//! ViewWire's `index.html` is the page of any system built on it, and its
//! `<title>` names none. The server serves it with WireOS's own, which a
//! browser shows on the tab and in its history: "WireOS Demo" for a
//! public demo, so that its tab is told from an installation's, and
//! "WireOS" otherwise. Every other file is served as it is.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

/// The title of the page of a public demo.
pub const DEMO_TITLE: &str = "WireOS Demo";
/// The title of the page otherwise.
pub const TITLE: &str = "WireOS";

/// Where the page is read from and what it is titled.
pub struct Page {
    path: PathBuf,
    title: &'static str,
}

impl Page {
    pub fn new(web_dir: &Path, demo: bool) -> Self {
        Self {
            path: web_dir.join("index.html"),
            title: if demo { DEMO_TITLE } else { TITLE },
        }
    }
}

/// `html` with the text of its first `<title>` element replaced by
/// `title`, or as it is if it has none. `title` is a constant of this
/// module, so it needs no escaping.
pub fn retitled(html: &str, title: &str) -> String {
    let Some(start) = html.find("<title>").map(|at| at + "<title>".len()) else {
        return html.to_owned();
    };
    let Some(length) = html[start..].find("</title>") else {
        return html.to_owned();
    };
    format!("{}{title}{}", &html[..start], &html[start + length..])
}

/// Serves the page. It is read on each request, as the other files are,
/// since the display is rebuilt often during development, and never
/// cached by the browser, for the same reason.
pub async fn serve(State(page): State<Arc<Page>>) -> Response {
    match tokio::fs::read_to_string(&page.path).await {
        Ok(html) => (
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/html; charset=utf-8"),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
            ],
            retitled(&html, page.title),
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_title() {
        let html = "<head>\n  <title>ViewWire demo</title>\n</head>";
        assert_eq!(
            retitled(html, DEMO_TITLE),
            "<head>\n  <title>WireOS Demo</title>\n</head>"
        );
    }

    #[test]
    fn replaces_only_the_first_title() {
        let html = "<title>a</title><svg><title>b</title></svg>";
        assert_eq!(
            retitled(html, TITLE),
            "<title>WireOS</title><svg><title>b</title></svg>"
        );
    }

    #[test]
    fn leaves_a_page_without_a_title() {
        assert_eq!(retitled("<p>x</p>", TITLE), "<p>x</p>");
        assert_eq!(retitled("<title>open", TITLE), "<title>open");
    }

    #[test]
    fn titles_by_whether_it_is_a_demo() {
        let dir = Path::new("web");
        assert_eq!(Page::new(dir, true).title, DEMO_TITLE);
        assert_eq!(Page::new(dir, false).title, TITLE);
        assert_eq!(Page::new(dir, false).path, Path::new("web/index.html"));
    }

    #[tokio::test]
    async fn serves_the_page_retitled_and_uncached() {
        let dir = std::env::temp_dir().join(format!("wireos-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<title>ViewWire demo</title>").unwrap();
        let response = serve(State(Arc::new(Page::new(&dir, true)))).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-cache");
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/html; charset=utf-8"
        );
        let body = axum::body::to_bytes(response.into_body(), 1 << 16)
            .await
            .unwrap();
        assert_eq!(&body[..], b"<title>WireOS Demo</title>");

        std::fs::remove_dir_all(&dir).unwrap();
        let response = serve(State(Arc::new(Page::new(&dir, true)))).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
