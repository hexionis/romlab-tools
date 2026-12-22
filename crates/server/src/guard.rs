//! Sunucuyu koruyan iki sınır: kişi başına istek hızı ve aynı anda çalışan iş.

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use romlab_core::{Env, Lang};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;

const PER_MINUTE: u32 = 120;

pub struct Guard {
    slots: Arc<Semaphore>,
    seen: Mutex<(Instant, HashMap<IpAddr, u32>)>,
}

impl Default for Guard {
    fn default() -> Self {
        let cpus = std::thread::available_parallelism().map_or(2, |n| n.get());
        Guard { slots: Arc::new(Semaphore::new(cpus)), seen: Mutex::new((Instant::now(), HashMap::new())) }
    }
}

pub enum Failure {
    Busy,
    Crashed,
    Tool(String),
}

impl Guard {
    fn allow(&self, ip: IpAddr) -> bool {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if seen.0.elapsed() > Duration::from_secs(60) {
            *seen = (Instant::now(), HashMap::new());
        }
        let n = seen.1.entry(ip).or_default();
        *n += 1;
        *n <= PER_MINUTE
    }

    /// Aracı ayrı iş parçacığında çalıştırır; panik bütün sunucuyu etkilemez.
    pub async fn run<T: Send + 'static>(
        &self,
        lang: Lang,
        job: impl FnOnce(&Env) -> Result<T, String> + Send + 'static,
    ) -> Result<T, Failure> {
        let wait = tokio::time::timeout(Duration::from_secs(3), self.slots.clone().acquire_owned());
        let Ok(Ok(permit)) = wait.await else { return Err(Failure::Busy) };
        tokio::task::spawn_blocking(move || {
            // İstemci vazgeçse bile yer, iş gerçekten bitene kadar dolu sayılır.
            let _permit = permit;
            let mut entropy = vec![0; 32];
            getrandom::fill(&mut entropy).map_err(|_| Failure::Crashed)?;
            let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
            job(&Env { now_ms, entropy, lang }).map_err(Failure::Tool)
        })
        .await
        .unwrap_or(Err(Failure::Crashed))
    }
}

/// Cloudflare arkasındaki gerçek adres. IPv6'da kişi başına /64 sayılır.
fn client(headers: &HeaderMap, peer: IpAddr) -> IpAddr {
    let ip = headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok()?.parse().ok())
        .unwrap_or(peer)
        .to_canonical();
    match ip {
        IpAddr::V6(a) => IpAddr::V6((u128::from(a) & !u128::from(u64::MAX)).into()),
        v4 => v4,
    }
}

pub async fn limit(
    State(guard): State<Arc<Guard>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    if guard.allow(client(req.headers(), peer.ip())) {
        return next.run(req).await;
    }
    let body = r#"{"error":"rate limit: 120 requests per minute"}"#;
    let headers = [(header::RETRY_AFTER, "60"), (header::CONTENT_TYPE, "application/json")];
    (StatusCode::TOO_MANY_REQUESTS, headers, body).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_each_visitor_separately() {
        let g = Guard::default();
        let (a, b) = ([1, 1, 1, 1].into(), [2, 2, 2, 2].into());
        assert!((0..PER_MINUTE).all(|_| g.allow(a)));
        assert!(!g.allow(a) && g.allow(b));
    }

    #[test]
    fn finds_real_visitor() {
        let peer = [10, 0, 0, 1].into();
        let mut h = HeaderMap::new();
        assert_eq!(client(&h, peer), peer);
        h.insert("cf-connecting-ip", "2001:db8:1:2:3::4".parse().unwrap());
        assert_eq!(client(&h, peer).to_string(), "2001:db8:1:2::");
    }

    #[tokio::test]
    async fn a_crash_stays_contained() {
        let g = Guard::default();
        assert!(matches!(g.run::<()>(Lang::En, |_| panic!("deneme")).await, Err(Failure::Crashed)));
        assert!(g.run(Lang::En, |_| Ok(1)).await.is_ok());
    }
}
