# static-files-tower

[Tower](https://docs.rs/tower/0.5/tower/) [`Service`](https://docs.rs/tower/0.5/tower/trait.Service.html) integration for embedding and serving [`static-files`](https://docs.rs/static-files/0.3.3/static_files/) resources.

## Features

- Embeds static resources in the executable through `static-files` and `build.rs`.
- Implements [`tower::Service<http::Request<B>>`](https://docs.rs/tower/0.5/tower/trait.Service.html) for any request body type `B`.
- Returns [`http::Response<Full<Bytes>>`](https://docs.rs/http/latest/http/response/struct.Response.html) with an infallible error type, ready for Tower layers and hyper.
- ETag/conditional request handling, `GET`/`HEAD`, index resolution, and SPA fallback.
- Explicit `static-files` 0.2/0.3 compatibility features.

## Installation

```toml
[dependencies]
tower = "0.5"
static-files = "0.3.3"
static-files-tower = "0.5"

[build-dependencies]
static-files = "0.3.3"
```

Legacy `static-files` 0.2 feature selection:

```toml
static-files-tower = { version = "0.5", default-features = false, features = ["static-files-02"] }
```

## Quick start

Add `build.rs`:

```rust, no_run
use static_files::resource_dir;

fn main() -> std::io::Result<()> {
    resource_dir("./static").build()
}
```

Create the service in `src/main.rs` and pass it to your Tower/hyper stack:

```rust, ignore
use static_files_tower::ResourceFiles;
use tower::ServiceExt;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

let service = ResourceFiles::new("/", generate()).resolve_not_found_to_root();

let response = service
    .oneshot(http::Request::builder().uri("/").body(())?)
    .await
    .expect("infallible");
```

## Runnable example

The complete hyper server example is in [`examples/demo`](https://github.com/kilork/static-files-tower/tree/main/examples/demo):

```bash
cd examples/demo
cargo run
```

It listens on `http://127.0.0.1:8080` (override with `BIND`):

```bash
curl -i http://127.0.0.1:8080/
curl -i http://127.0.0.1:8080/app.js
curl -i http://127.0.0.1:8080/missing-page   # SPA fallback
curl -i -X POST http://127.0.0.1:8080/       # 405 Method Not Allowed
```

## Configuration and behavior

- `ResourceFiles::new(path, generate())` mounts the service at `path`.
- `.do_not_resolve_defaults()` disables resolving directories to `index.html`.
- `.resolve_not_found_to("app.html")` sets a custom fallback; `.resolve_not_found_to_root()` uses `index.html`.
- Responses include `Content-Type` and `ETag`; conditional requests produce `304` or `412`.
- Unsupported methods return `405` with `Allow: GET, HEAD`; malformed paths return `400`.

## Version compatibility

- Crate version tracks the [`tower`](https://docs.rs/tower/0.5/tower/) line (`0.5.x` for [`tower`](https://docs.rs/tower/0.5/tower/) `0.5.x`).
- Default feature: `static-files-03`; optional legacy feature: `static-files-02`.
- New incompatible `static-files` lines are additive features; changing the default or removing a line is a breaking crate version change.

## License

Dual-licensed under `MIT` or the [Unlicense](http://unlicense.org/).
