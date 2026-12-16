use hyper::{server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use static_files_tower::ResourceFiles;
use tower::Service;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let bind = std::env::var("BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    println!("Listening on http://{bind}");
    let files = ResourceFiles::new("/", generate()).resolve_not_found_to_root();

    loop {
        let (stream, _) = listener.accept().await?;
        let io = TokioIo::new(stream);
        let files = files.clone();
        tokio::spawn(async move {
            let service = service_fn(move |req| {
                let mut files = files.clone();
                async move { files.call(req).await }
            });
            if let Err(err) = http1::Builder::new().serve_connection(io, service).await {
                eprintln!("connection error: {err}");
            }
        });
    }
}
