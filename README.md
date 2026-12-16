# static-files-tower

Tower `Service` for embedding `static-files` resources.

## Usage

```toml
[dependencies]
tower = "0.5"
static-files = "0.3.1"
static-files-tower = "0.5"

[build-dependencies]
static-files = "0.3.1"
```

```rust, ignore
use static_files_tower::ResourceFiles;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

let service = ResourceFiles::new("/", generate());
```

## Version compatibility

- Crate version tracks the `tower` line (`0.5.x` for `tower` `0.5.x`).
- `static-files` API lines are separate Cargo features: default `static-files-03`, optional legacy `static-files-02`.
- Adding a new `static-files` compatibility line is an additive feature; changing the default or removing a line is a breaking version change.
- Supports `do_not_resolve_defaults()`, `resolve_not_found_to(...)`, and `resolve_not_found_to_root()` with ETag/conditional request handling.
