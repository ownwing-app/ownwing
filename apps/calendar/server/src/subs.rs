//! `.ics` files from outside: an import (Google Takeout, an iCloud export) and subscriptions to
//! any `.ics` address, fetched again by the server. Both are split into one object per UID, the
//! way CalDAV keeps them, each with the time zones the file carried.
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use anyhow::{Result, anyhow};
use sha2::Digest;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};

use crate::ical::{self, Comp, Prop};
use crate::model;
use crate::store::{self, Coll, Store};

/// The objects of one VCALENDAR file: (uid, its own VCALENDAR), in the file's order.
pub fn split(text: &str) -> Result<Vec<(String, Vec<Comp>)>> {
    let cals = ical::parse(text).map_err(|e| anyhow!(e))?;
    if !cals.iter().any(|c| c.name == "VCALENDAR") {
        return Err(anyhow!("no VCALENDAR"));
    }
    let tzs: Vec<Comp> = cals.iter().flat_map(|c| c.comps.iter()).filter(|c| c.name == "VTIMEZONE").cloned().collect();
    let mut order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, Vec<Comp>> = BTreeMap::new();
    for item in model::items(&cals) {
        let uid = item.text("UID").filter(|u| !u.is_empty()).unwrap_or_else(|| {
            // no UID (some exports): one from its content, the same every time
            let h = sha2::Sha256::digest(ical::write(std::slice::from_ref(item)).as_bytes());
            h.iter().take(12).map(|b| format!("{b:02x}")).collect()
        });
        let mut item = item.clone();
        if item.prop("UID").is_none() {
            item.props.insert(0, Prop::new("UID", &uid));
        }
        if !groups.contains_key(&uid) {
            order.push(uid.clone());
        }
        groups.entry(uid).or_default().push(item);
    }
    Ok(order
        .into_iter()
        .map(|uid| {
            let items = groups.remove(&uid).unwrap_or_default();
            let mut cal = Comp::new("VCALENDAR");
            cal.props.push(Prop::new("VERSION", "2.0"));
            cal.props.push(Prop::new("PRODID", model::PRODID));
            let used: Vec<String> = items.iter().flat_map(|i| i.props.iter()).filter_map(|p| p.param("TZID").map(str::to_string)).collect();
            cal.comps.extend(tzs.iter().filter(|t| t.text("TZID").is_some_and(|id| used.contains(&id))).cloned());
            cal.comps.extend(items);
            (uid, vec![cal])
        })
        .collect())
}

/// A file name for a UID: the UID itself when it is a safe name, else a digest of it.
pub fn name_for(uid: &str) -> String {
    if store::safe_name(uid) && uid.len() <= 120 {
        return uid.to_string();
    }
    let h = sha2::Sha256::digest(uid.as_bytes());
    h.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The calendar's own name (`X-WR-CALNAME`).
pub fn cal_name(text: &str) -> Option<String> {
    ical::parse(text).ok()?.iter().find_map(|c| c.text("X-WR-CALNAME")).filter(|n| !n.trim().is_empty())
}

/// Why a calendar address couldn't be fetched. What a person is told is `FetchError::reason`: never
/// the low-level error (a refused connection, a resolver's answer), which would map the stack's own
/// network for whoever asks.
#[derive(Debug)]
pub enum FetchError {
    /// The server answered, with this status.
    Status(u16),
    /// Not reached: a name that doesn't resolve, an address that isn't public, no answer, a broken
    /// body. The detail is for the server's log only.
    Failed(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Status(s) => write!(f, "HTTP {s}"),
            FetchError::Failed(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for FetchError {}

impl FetchError {
    /// What a person may see.
    pub fn reason(&self) -> String {
        match self {
            FetchError::Status(s) => format!("HTTP {s}"),
            FetchError::Failed(_) => "it can't be reached as a public address".into(),
        }
    }
}

/// Whether a subscription may connect to `ip`: the public internet only. Refused: this machine
/// (loopback, 0.0.0.0/8, ::), the private ranges (10/8, 172.16/12, 192.168/16, fc00::/7), link-local
/// (169.254/16, where cloud metadata answers, fe80::/10), the carrier-grade NAT and tailnet range
/// (100.64/10), multicast, broadcast and the reserved and documentation ranges, and any of those
/// carried in an IPv6 address (mapped `::ffff:a.b.c.d`, compatible `::a.b.c.d`, NAT64 `64:ff9b::/96`,
/// 6to4 `2002::/16`). Files' `links.rs` `DEFAULT_NETWORKS` names the home ranges the same way.
pub fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => public_v4(a),
        IpAddr::V6(a) => {
            if let Some(v4) = a.to_ipv4_mapped() {
                return public_v4(v4);
            }
            let s = a.segments();
            let embedded = |hi: u16, lo: u16| Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8);
            // ::a.b.c.d (IPv4-compatible, deprecated), and :: and ::1 with it
            if s[..6] == [0; 6] {
                return false;
            }
            // NAT64 (64:ff9b::/96) and 6to4 (2002::/16) reach the IPv4 address they carry
            if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                return public_v4(embedded(s[6], s[7]));
            }
            if s[0] == 0x2002 {
                return public_v4(embedded(s[1], s[2]));
            }
            !(s[0] & 0xfe00 == 0xfc00 // unique local fc00::/7
                || s[0] & 0xffc0 == 0xfe80 // link-local fe80::/10
                || s[0] & 0xffc0 == 0xfec0 // site-local fec0::/10 (deprecated)
                || s[0] & 0xff00 == 0xff00 // multicast
                || (s[0] == 0x2001 && s[1] == 0x0db8) // documentation
                || (s[0] == 0x0100 && s[1..4] == [0, 0, 0]) // discard 100::/64
                || (s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 1)) // local-use NAT64 64:ff9b:1::/48
        }
    }
}

fn public_v4(a: Ipv4Addr) -> bool {
    let [b0, b1, b2, _] = a.octets();
    !(b0 == 0 // this network
        || b0 == 10
        || b0 == 127
        || (b0 == 100 && (64..128).contains(&b1)) // carrier-grade NAT, Tailscale
        || (b0 == 169 && b1 == 254) // link-local, cloud metadata
        || (b0 == 172 && (16..32).contains(&b1))
        || (b0 == 192 && b1 == 168)
        || (b0 == 192 && b1 == 0 && (b2 == 0 || b2 == 2)) // IETF assignments, documentation
        || (b0 == 198 && (b1 == 18 || b1 == 19)) // benchmarking
        || (b0 == 198 && b1 == 51 && b2 == 100)
        || (b0 == 203 && b1 == 0 && b2 == 113)
        || b0 >= 224) // multicast, reserved, broadcast
}

/// The resolver every subscription fetch uses: the system's answer, refused whole unless every
/// address in it is public (`public_ip`). ureq connects to exactly the addresses a resolver returns,
/// so the address checked is the address used (a name that answers a public address now and a
/// private one a moment later can't slip through between a check and the connection), and it asks
/// again for every redirect, so each hop is checked the same way.
#[derive(Debug, Default)]
struct PublicOnly(DefaultResolver);

impl Resolver for PublicOnly {
    fn resolve(&self, uri: &ureq::http::Uri, config: &ureq::config::Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let addrs = self.0.resolve(uri, config, timeout)?;
        if let Some(a) = addrs.iter().find(|a| !public_ip(a.ip())) {
            return Err(ureq::Error::Io(std::io::Error::new(std::io::ErrorKind::PermissionDenied, format!("{} is not a public address", a.ip()))));
        }
        Ok(addrs)
    }
}

/// Fetches a calendar address on the public internet (redirects followed, each one checked; 20 MB
/// at most). Never through a proxy from the environment: the resolver must see the real host.
pub fn fetch(url: &str) -> Result<String, FetchError> {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(5)
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent("OwnWing-Calendar")
        .build();
    let agent = ureq::Agent::with_parts(config, DefaultConnector::default(), PublicOnly::default());
    let mut res = agent.get(url).header("accept", "text/calendar, */*").call().map_err(|e| FetchError::Failed(e.to_string()))?;
    let s = res.status().as_u16();
    if s != 200 {
        return Err(FetchError::Status(s));
    }
    res.body_mut().with_config().limit(20 << 20).read_to_string().map_err(|e| FetchError::Failed(e.to_string()))
}

/// Puts a subscription's objects in place of what it held.
pub fn replace(st: &Store, c: &Coll, groups: Vec<(String, Vec<Comp>)>) -> Result<()> {
    let mut keep = Vec::new();
    for (uid, cal) in groups {
        let name = name_for(&uid);
        let data = ical::write(&cal);
        if st.read(&c.owner, &c.slug, &name)?.is_none_or(|(d, _)| d != data.as_bytes()) {
            st.write_as_server(c, &name, data.as_bytes())?;
        }
        keep.push(name);
    }
    let mut server = c.clone();
    server.meta.source = "local".into();
    for r in st.rows(&c.owner, &c.slug, None)? {
        if !keep.contains(&r.name) {
            st.remove(&server, &r.name, None)?;
        }
    }
    Ok(())
}

pub fn refresh_one(st: &Store, c: &Coll) -> Result<()> {
    let url = c.meta.url.clone().ok_or_else(|| anyhow!("no address"))?;
    let text = fetch(&url)?;
    replace(st, c, split(&text)?)?;
    st.update_meta(c, |m| m.fetched = Some(store::now_ms()))?;
    Ok(())
}

/// Every subscription whose last fetch is older than `every`.
pub fn refresh_due(st: &Store, every: Duration) {
    for c in st.subscriptions() {
        if c.meta.fetched.is_some_and(|f| store::now_ms() - f < every.as_millis() as i64) {
            continue;
        }
        if let Err(e) = refresh_one(st, &c) {
            tracing::warn!("subscription {}/{}: {e:#}", c.owner, c.slug);
            // try again at the next period, not every minute
            let _ = st.update_meta(&c, |m| m.fetched = Some(store::now_ms()));
        }
    }
}

#[cfg(test)]
mod fetch_tests {
    use super::*;
    use std::net::{Ipv6Addr, TcpListener};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn only_public_addresses() {
        let no = [
            "127.0.0.1", "10.1.2.3", "172.16.0.1", "172.31.255.255", "192.168.1.10", "169.254.169.254", "100.64.0.1", "100.100.100.200", "0.0.0.0", "0.1.2.3",
            "224.0.0.1", "255.255.255.255", "240.0.0.1", "::1", "::", "fe80::1", "fc00::1", "fd00:ec2::254", "ff02::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1",
            "::ffff:169.254.169.254", "::127.0.0.1", "64:ff9b::a00:1", "2002:a00:1::1", "2001:db8::1",
        ];
        for a in no {
            assert!(!public_ip(a.parse().unwrap()), "{a}");
        }
        for a in ["1.1.1.1", "8.8.8.8", "172.32.0.1", "100.128.0.1", "2606:4700:4700::1111", "::ffff:1.1.1.1", "64:ff9b::808:808"] {
            assert!(public_ip(a.parse().unwrap()), "{a}");
        }
        assert!(!public_ip(IpAddr::V6(Ipv6Addr::LOCALHOST)));
    }

    /// A server on this machine: the fetch is refused before any connection, by name or by number,
    /// and what a person is told says nothing of why.
    #[test]
    fn this_machine_is_never_fetched() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let hit = Arc::new(AtomicBool::new(false));
        let h = hit.clone();
        l.set_nonblocking(true).unwrap();
        std::thread::spawn(move || {
            for _ in 0..40 {
                if l.accept().is_ok() {
                    h.store(true, Ordering::SeqCst);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        });
        for url in [format!("http://127.0.0.1:{port}/a.ics"), format!("http://localhost:{port}/a.ics"), format!("http://[::ffff:127.0.0.1]:{port}/a.ics"), format!("http://2130706433:{port}/a.ics")] {
            let e = fetch(&url).unwrap_err();
            assert!(matches!(e, FetchError::Failed(_)), "{url}: {e}");
            assert_eq!(e.reason(), "it can't be reached as a public address");
        }
        std::thread::sleep(Duration::from_millis(100));
        assert!(!hit.load(Ordering::SeqCst), "a connection reached this machine");
    }
}
