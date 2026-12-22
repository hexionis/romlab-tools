//! tools.romlab.dev sunucusu: hazır sayfalar, API ve MCP tek süreçte.

mod api;
mod assets;
mod guard;
mod mcp;
mod pages;

use axum::{Router, middleware};
use std::io::{Read, Write};
use std::net::{Ipv6Addr, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;
use tower_http::timeout::TimeoutLayer;

fn port() -> u16 {
    std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080)
}

/// Sitenin dışarıdan görünen adresi (kopyalanan örneklerde kullanılır).
fn origin() -> String {
    let url = std::env::var("PUBLIC_URL").unwrap_or("https://tools.romlab.dev".into());
    url.trim_end_matches('/').to_string()
}

fn main() {
    // İmajda curl yok; Docker sağlık denetimini aynı dosya yapar.
    if std::env::args().nth(1).as_deref() == Some("health") {
        std::process::exit(if healthy() { 0 } else { 1 });
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("çalışma ortamı")
        .block_on(serve());
}

async fn serve() {
    let dist = std::env::var("DIST").unwrap_or("dist".into());
    let site = Arc::new(assets::Site::build(dist.as_ref(), &origin()));
    let guard = Arc::new(guard::Guard::default());
    let app = Router::new()
        .merge(api::router(guard.clone()))
        .merge(mcp::router(guard, &origin()))
        .fallback(move |req| assets::serve(site.clone(), req))
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::GATEWAY_TIMEOUT,
            Duration::from_secs(20),
        ))
        .layer(middleware::map_response(assets::security_headers));

    let addr = SocketAddr::from((Ipv6Addr::UNSPECIFIED, port()));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("port açılamadı");
    println!("romlab-tools {} · http://localhost:{}", env!("CARGO_PKG_VERSION"), port());
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(stop())
        .await
        .expect("sunucu durdu");
}

/// Yeni sürüm yayınlanırken süren istekler yarıda kesilmesin.
async fn stop() {
    let mut term =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("sinyal dinleyici");
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

fn healthy() -> bool {
    let go = || -> std::io::Result<String> {
        let mut s = TcpStream::connect(("localhost", port()))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut out = String::new();
        s.read_to_string(&mut out)?;
        Ok(out)
    };
    go().is_ok_and(|r| r.starts_with("HTTP/1.0 200") || r.starts_with("HTTP/1.1 200"))
}
