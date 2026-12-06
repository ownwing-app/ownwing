//! The client's address, believed only from the proxy. Caddy (or the install's own proxy, behind
//! `compose.proxy.yaml`) sets `X-Real-IP` to the address it saw; anyone else on the stack's network
//! (an extension, a compromised service) or a request that reaches an app directly could set it too.
//! So `X-Real-IP` counts only when the connection comes from the proxy: the host `OWNWING_PROXY_HOST`
//! names (`caddy` in compose.yaml; the install's own proxy's container name behind it), resolved in
//! DNS and asked again every half minute (a container gets a new address when it restarts). From
//! anyone else, and whenever the name doesn't resolve, the connection's own address counts.
//!
//! [`layer`] is the axum middleware every server puts in front of its routes: it rewrites
//! `X-Real-IP` to the client's address (or removes it when the connection's isn't known) and adds a
//! [`Client`] to the request's extensions. Serve with `into_make_service_with_connect_info::<SocketAddr>()`.
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::Next;
use axum::response::Response;
use http::{HeaderMap, HeaderValue};

/// The variable naming the proxy (compose.yaml passes it to every server that reads addresses).
pub const ENV: &str = "OWNWING_PROXY_HOST";
pub const REAL_IP: &str = "x-real-ip";
/// What a proxy adds: a request carrying any of these came from outside, or says it did.
const FORWARDING: [&str; 5] = ["x-forwarded-for", "x-real-ip", "forwarded", "x-forwarded-host", "x-forwarded-proto"];
/// How long an answer from DNS is kept.
const FRESH: Duration = Duration::from_secs(30);
/// A peer that sends `X-Real-IP` but isn't among the proxy's addresses asks DNS again, at most this often
/// (the proxy restarted with a new address).
const RETRY: Duration = Duration::from_secs(2);
/// The longest a request waits for DNS; no answer: nobody is the proxy.
const WAIT: Duration = Duration::from_secs(1);

/// Who sent a request, as [`layer`] found it (in the request's extensions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Client {
    /// The client's address: the proxy's `X-Real-IP`, else the connection's; none when the
    /// connection's isn't known (a test calling the router directly).
    pub ip: Option<IpAddr>,
    /// It came from outside the stack's network: through the proxy, or it says so (it carries a
    /// forwarded address). The routes only the stack's own services may use refuse it.
    pub forwarded: bool,
}

enum Target {
    /// No proxy named: nobody's `X-Real-IP` is believed.
    Nobody,
    /// An address, as given.
    Address(IpAddr),
    /// A host name, resolved in DNS.
    Name(String),
}

#[derive(Default)]
struct Known {
    addrs: Vec<IpAddr>,
    at: Option<Instant>,
}

/// The proxy in front of the server.
pub struct Proxy {
    target: Target,
    known: tokio::sync::Mutex<Known>,
}

impl Proxy {
    /// The proxy `OWNWING_PROXY_HOST` names (empty or unset: none).
    pub fn from_env() -> Arc<Self> {
        Arc::new(Self::new(&std::env::var(ENV).unwrap_or_default()))
    }

    /// A host name or an address; empty: none.
    pub fn new(host: &str) -> Self {
        let host = host.trim();
        let target = if host.is_empty() {
            Target::Nobody
        } else if let Ok(ip) = host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
            Target::Address(ip.to_canonical())
        } else {
            Target::Name(host.to_string())
        };
        Proxy { target, known: Default::default() }
    }

    /// No proxy: the connection's address is always the client's.
    pub fn none() -> Self {
        Self::new("")
    }

    /// Whether `peer` is the proxy. `says` (it sent `X-Real-IP`) lets an unknown peer make DNS be
    /// asked again sooner.
    async fn is_proxy(&self, peer: IpAddr, says: bool) -> bool {
        match &self.target {
            Target::Nobody => false,
            Target::Address(a) => *a == peer,
            Target::Name(name) => {
                let mut k = self.known.lock().await;
                let age = k.at.map(|t| t.elapsed());
                let stale = age.is_none_or(|a| a >= FRESH);
                let missed = says && !k.addrs.contains(&peer) && age.is_none_or(|a| a >= RETRY);
                if stale || missed {
                    k.addrs = resolve(name).await;
                    k.at = Some(Instant::now());
                }
                k.addrs.contains(&peer)
            }
        }
    }

    /// Who sent a request that came over a connection from `peer`.
    pub async fn client(&self, peer: Option<IpAddr>, headers: &HeaderMap) -> Client {
        let says_forwarded = FORWARDING.iter().any(|h| headers.contains_key(*h));
        let Some(peer) = peer.map(|p| p.to_canonical()) else { return Client { ip: None, forwarded: says_forwarded } };
        let told = headers.get(REAL_IP).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<IpAddr>().ok()).map(|ip| ip.to_canonical());
        if self.is_proxy(peer, told.is_some()).await {
            // what the proxy saw; a proxy that said nothing (or nonsense): its own address
            Client { ip: Some(told.unwrap_or(peer)), forwarded: true }
        } else {
            Client { ip: Some(peer), forwarded: says_forwarded }
        }
    }
}

async fn resolve(name: &str) -> Vec<IpAddr> {
    match tokio::time::timeout(WAIT, tokio::net::lookup_host((name, 0))).await {
        Ok(Ok(addrs)) => addrs.map(|a| a.ip().to_canonical()).collect(),
        _ => Vec::new(),
    }
}

/// The middleware: `X-Real-IP` becomes the client's address (removed when it isn't known), and the
/// request carries a [`Client`]. `Router::layer(axum::middleware::from_fn_with_state(proxy, stack::proxy::layer))`.
pub async fn layer(State(proxy): State<Arc<Proxy>>, mut req: Request, next: Next) -> Response {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip());
    let client = proxy.client(peer, req.headers()).await;
    let h = req.headers_mut();
    h.remove(REAL_IP);
    if let Some(ip) = client.ip {
        h.insert(REAL_IP, HeaderValue::from_str(&ip.to_string()).expect("an address is a header value"));
    }
    req.extensions_mut().insert(client);
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::routing::get;
    use tower::ServiceExt;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[tokio::test]
    async fn believes_x_real_ip_only_from_the_proxy() {
        let p = Proxy::new("172.18.0.2");
        let real = headers(&[("x-real-ip", " 203.0.113.9 ")]);
        // the proxy: what it saw
        assert_eq!(p.client(Some(ip("172.18.0.2")), &real).await, Client { ip: Some(ip("203.0.113.9")), forwarded: true });
        // the same address over IPv6 (a dual-stack listener)
        assert_eq!(p.client(Some(ip("::ffff:172.18.0.2")), &real).await.ip, Some(ip("203.0.113.9")));
        // anyone else on the network: its own address, and it said it was forwarded
        assert_eq!(p.client(Some(ip("172.18.0.7")), &real).await, Client { ip: Some(ip("172.18.0.7")), forwarded: true });
        // a service calling directly
        assert_eq!(p.client(Some(ip("172.18.0.7")), &HeaderMap::new()).await, Client { ip: Some(ip("172.18.0.7")), forwarded: false });
        // the proxy without (or with a broken) X-Real-IP: its own address
        assert_eq!(p.client(Some(ip("172.18.0.2")), &HeaderMap::new()).await.ip, Some(ip("172.18.0.2")));
        assert_eq!(p.client(Some(ip("172.18.0.2")), &headers(&[("x-real-ip", "nope")])).await.ip, Some(ip("172.18.0.2")));
        // no connection known: no address
        assert_eq!(p.client(None, &real).await, Client { ip: None, forwarded: true });
    }

    #[tokio::test]
    async fn no_proxy_and_an_unresolvable_one_trust_nobody() {
        let real = headers(&[("x-real-ip", "203.0.113.9")]);
        for p in [Proxy::none(), Proxy::new("  "), Proxy::new("no-such-proxy.invalid")] {
            assert_eq!(p.client(Some(ip("127.0.0.1")), &real).await.ip, Some(ip("127.0.0.1")));
        }
    }

    #[tokio::test]
    async fn a_name_is_resolved() {
        // localhost resolves without a network (to 127.0.0.1 and maybe ::1)
        let p = Proxy::new("localhost");
        let real = headers(&[("x-real-ip", "198.51.100.4")]);
        assert_eq!(p.client(Some(ip("127.0.0.1")), &real).await.ip, Some(ip("198.51.100.4")));
        assert_eq!(p.client(Some(ip("127.0.0.2")), &real).await.ip, Some(ip("127.0.0.2")));
        // a peer that isn't the proxy asks DNS again at most every RETRY: still refused, still quick
        let t = Instant::now();
        for _ in 0..50 {
            assert_eq!(p.client(Some(ip("10.1.2.3")), &real).await.ip, Some(ip("10.1.2.3")));
        }
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    }

    async fn through(proxy: Proxy, peer: Option<&str>, h: &[(&'static str, &str)]) -> String {
        let app = Router::new()
            .route("/", get(|h: HeaderMap, axum::Extension(c): axum::Extension<Client>| async move { format!("{} {}", h.get(REAL_IP).map(|v| v.to_str().unwrap()).unwrap_or("-"), c.forwarded) }))
            .layer(axum::middleware::from_fn_with_state(Arc::new(proxy), layer));
        let mut b = Request::builder().uri("/");
        for (k, v) in h {
            b = b.header(*k, *v);
        }
        let mut req = b.body(Body::empty()).unwrap();
        if let Some(p) = peer {
            req.extensions_mut().insert(ConnectInfo(SocketAddr::new(ip(p), 40000)));
        }
        let res = app.oneshot(req).await.unwrap();
        String::from_utf8(axum::body::to_bytes(res.into_body(), 1024).await.unwrap().to_vec()).unwrap()
    }

    #[tokio::test]
    async fn the_middleware_rewrites_x_real_ip() {
        let forged = [("x-real-ip", "192.168.1.10")];
        assert_eq!(through(Proxy::new("10.0.0.2"), Some("10.0.0.2"), &forged).await, "192.168.1.10 true");
        assert_eq!(through(Proxy::new("10.0.0.2"), Some("10.0.0.9"), &forged).await, "10.0.0.9 true");
        assert_eq!(through(Proxy::new("10.0.0.2"), Some("10.0.0.9"), &[]).await, "10.0.0.9 false");
        assert_eq!(through(Proxy::none(), Some("10.0.0.2"), &forged).await, "10.0.0.2 true");
        // the connection unknown: the forged header is gone
        assert_eq!(through(Proxy::new("10.0.0.2"), None, &forged).await, "- true");
    }
}
