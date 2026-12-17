//! [`tower_service::Service`] implementation for [`static-files`](https://docs.rs/static-files/0.3.4/static_files/) embedded resources, compatible with [Tower](https://docs.rs/tower/0.5/tower/).
//!
//! # Compatibility
//!
//! Incompatible `static-files` releases are supported through additive Cargo
//! features (`static-files-02`, `static-files-03`, ...). The crate version
//! tracks the supported [Tower](https://docs.rs/tower/0.5/tower/) major/minor line.

mod compat;

use std::{
    convert::Infallible,
    future::Ready,
    sync::Arc,
    task::{Context, Poll},
};

use bytes::Bytes;
use http::{header, Method, Request, Response, StatusCode};
use http_body_util::Full;
use tower_service::Service;

pub use compat::{
    decide_response, if_match_matches, if_none_match_matches, normalize_path, resolve_resource,
    DefaultResourceFiles, PathError, ResourceFile, ResourceFilesCollection, ResponseDecision,
    INDEX_HTML, METHOD_NOT_ALLOWED_BODY, NOT_FOUND_BODY,
};

/// [Tower](https://docs.rs/tower/0.5/tower/) [`tower_service::Service`] serving embedded static resources.
pub struct ResourceFiles<C = DefaultResourceFiles> {
    path: String,
    files: Arc<C>,
    resolve_defaults: bool,
    not_found_resolves_to: Option<String>,
}

impl<C> Clone for ResourceFiles<C> {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            files: Arc::clone(&self.files),
            resolve_defaults: self.resolve_defaults,
            not_found_resolves_to: self.not_found_resolves_to.clone(),
        }
    }
}

impl<C> ResourceFiles<C> {
    /// Creates a service mounted at `path` (for example `/` or `/static`).
    #[must_use]
    pub fn new(path: &str, files: C) -> Self {
        Self {
            path: path.trim_end_matches('/').to_string(),
            files: Arc::new(files),
            resolve_defaults: true,
            not_found_resolves_to: None,
        }
    }

    /// Disables resolving `.../` to `.../index.html`.
    #[must_use]
    pub fn do_not_resolve_defaults(mut self) -> Self {
        self.resolve_defaults = false;
        self
    }

    /// Resolves missing resources to `path`.
    #[must_use]
    pub fn resolve_not_found_to<S: Into<String>>(mut self, path: S) -> Self {
        self.not_found_resolves_to = Some(path.into());
        self
    }

    /// Resolves missing resources to `index.html`.
    #[must_use]
    pub fn resolve_not_found_to_root(self) -> Self {
        self.resolve_not_found_to(INDEX_HTML)
    }
}

impl<C> ResourceFiles<C>
where
    C: ResourceFilesCollection,
{
    fn relative_path<'a>(&self, request_path: &'a str) -> Option<&'a str> {
        if self.path.is_empty() {
            return Some(request_path);
        }
        if request_path == self.path {
            return Some("/");
        }
        let rest = request_path.strip_prefix(&self.path)?;
        rest.starts_with('/').then_some(rest)
    }

    fn handle<B>(&self, req: &Request<B>) -> Response<Full<Bytes>> {
        let head = *req.method() == Method::HEAD;
        if *req.method() != Method::GET && !head {
            let body = if head {
                &[][..]
            } else {
                METHOD_NOT_ALLOWED_BODY
            };
            return build_response(
                StatusCode::METHOD_NOT_ALLOWED,
                body,
                Some("text/plain"),
                None,
                &[(header::ALLOW, "GET, HEAD")],
            );
        }

        let Some(request_path) = self.relative_path(req.uri().path()) else {
            return not_found(head);
        };
        let if_match = req
            .headers()
            .get(header::IF_MATCH)
            .and_then(|value| value.to_str().ok());
        let if_none_match = req
            .headers()
            .get(header::IF_NONE_MATCH)
            .and_then(|value| value.to_str().ok());

        match resolve_resource(
            self.files.as_ref(),
            request_path,
            self.resolve_defaults,
            self.not_found_resolves_to.as_deref(),
        ) {
            Ok(Some(resource)) => {
                let decision = decide_response(resource, if_match, if_none_match);
                let body = if head { &[][..] } else { decision.body };
                let status = StatusCode::from_u16(decision.status).unwrap_or(StatusCode::OK);
                build_response(
                    status,
                    body,
                    Some(decision.content_type),
                    Some(decision.etag.as_str()),
                    &[],
                )
            }
            Ok(None) => not_found(head),
            Err(_) => build_response(
                StatusCode::BAD_REQUEST,
                if head { &[][..] } else { b"Bad request" },
                Some("text/plain"),
                None,
                &[],
            ),
        }
    }
}

fn not_found(head: bool) -> Response<Full<Bytes>> {
    build_response(
        StatusCode::NOT_FOUND,
        if head { &[][..] } else { NOT_FOUND_BODY },
        Some("text/plain"),
        None,
        &[],
    )
}

fn build_response(
    status: StatusCode,
    body: &'static [u8],
    content_type: Option<&str>,
    etag: Option<&str>,
    extra_headers: &[(header::HeaderName, &str)],
) -> Response<Full<Bytes>> {
    let mut builder = Response::builder().status(status);
    if let Some(content_type) = content_type {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    if let Some(etag) = etag {
        builder = builder.header(header::ETAG, etag);
    }
    for (name, value) in extra_headers {
        builder = builder.header(name, *value);
    }
    builder
        .body(Full::new(Bytes::from_static(body)))
        .expect("valid static response")
}

impl<C, B> Service<Request<B>> for ResourceFiles<C>
where
    C: ResourceFilesCollection + Send + Sync + 'static,
{
    type Response = Response<Full<Bytes>>;
    type Error = Infallible;
    type Future = Ready<Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, req: Request<B>) -> Self::Future {
        std::future::ready(Ok(self.handle(&req)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[cfg(all(feature = "static-files-02", not(feature = "static-files-03")))]
    use static_files_02::Resource;
    #[cfg(feature = "static-files-03")]
    use static_files_03::Resource;

    fn files() -> DefaultResourceFiles {
        let mut files = DefaultResourceFiles::new();
        files.insert(
            "index.html",
            Resource {
                data: b"<h1>Hello</h1>",
                modified: 7,
                mime_type: "text/html",
            },
        );
        files
    }

    #[tokio::test]
    async fn serves_root_and_etag() {
        let service = ResourceFiles::new("/", files());
        let response = service
            .clone()
            .oneshot(Request::builder().uri("/").body(()).expect("valid request"))
            .await
            .expect("infallible");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/html"
        );
        assert_eq!(response.headers().get(header::ETAG).unwrap(), "\"e:7\"");

        let not_modified = service
            .oneshot(
                Request::builder()
                    .uri("/")
                    .header(header::IF_NONE_MATCH, "\"e:7\"")
                    .body(())
                    .expect("valid request"),
            )
            .await
            .expect("infallible");
        assert_eq!(not_modified.status(), StatusCode::NOT_MODIFIED);
    }

    #[tokio::test]
    async fn rejects_methods_and_missing_paths() {
        let service = ResourceFiles::new("/", files());
        let post = service
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/")
                    .body(())
                    .expect("valid request"),
            )
            .await
            .expect("infallible");
        assert_eq!(post.status(), StatusCode::METHOD_NOT_ALLOWED);

        let missing = service
            .oneshot(
                Request::builder()
                    .uri("/nope")
                    .body(())
                    .expect("valid request"),
            )
            .await
            .expect("infallible");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }
}
