//! LAN discovery for kivotos:
//! 1. **mDNS / DNS-SD**: advertises `_kivotos._tcp.local.` with TXT records
//!    (`id`, `name`, `ver`, `auth`) so Android `NsdManager` finds the server.
//! 2. **UDP broadcast responder** on port `7301`: replies to `KIVOTOS_DISCOVER`
//!    with JSON metadata so discovery still works on routers/APs that drop mDNS.

use std::net::Ipv4Addr;
use std::sync::Arc;

use kivotos_core::db::{Database, settings};

/// UDP discovery port (mirrors kiku's UDP fallback pattern).
pub const DISCOVERY_UDP_PORT: u16 = 7301;

/// UDP magic probe string sent by clients.
pub const DISCOVERY_PROBE: &str = "KIVOTOS_DISCOVER";

/// mDNS service type advertised on the LAN.
pub const MDNS_SERVICE_TYPE: &str = "_kivotos._tcp.local.";

/// Ensure a persistent `vault.id` exists in SQLite and return it.
pub fn ensure_vault_id(db: &Database) -> String {
    if let Ok(Some(id)) = settings::get(db, settings::keys::VAULT_ID) {
        if !id.trim().is_empty() {
            return id;
        }
    }
    let id = random_hex(16);
    let _ = settings::set(db, settings::keys::VAULT_ID, &id);
    id
}

/// Generate `byte_len` cryptographically random bytes encoded as lowercase hex.
pub fn random_hex(byte_len: usize) -> String {
    let mut buf = vec![0u8; byte_len];
    let _ = getrandom::getrandom(&mut buf);
    let mut out = String::with_capacity(byte_len * 2);
    for b in buf {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Best-effort detection of the host's primary LAN IPv4: the local address the
/// kernel would use to reach the internet (a UDP `connect` sends no packets).
fn primary_lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:80").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

/// Spawn both the mDNS advertiser and the UDP discovery responder in background
/// tasks. Errors are logged as warnings so discovery never prevents the HTTP
/// server from booting.
pub fn spawn_discovery(db: Arc<Database>, http_port: u16) {
    let vault_id = ensure_vault_id(&db);
    let vault_name = settings::get_or(&db, settings::keys::VAULT_NAME, "kivotos")
        .unwrap_or_else(|_| "kivotos".to_string());
    let auth_required = settings::get(&db, settings::keys::AUTH_PASSWORD_HASH)
        .ok()
        .flatten()
        .is_some_and(|h| !h.is_empty());

    // 1. mDNS / DNS-SD advertisement
    let mdns_id = vault_id.clone();
    let mdns_name = vault_name.clone();
    std::thread::Builder::new()
        .name("kivotos-mdns".into())
        .spawn(move || {
            let daemon = match mdns_sd::ServiceDaemon::new() {
                Ok(d) => d,
                Err(e) => {
                    tracing::warn!(error = %e, "mdns: failed to start daemon");
                    return;
                }
            };
            let short_id = &mdns_id[..mdns_id.len().min(8)];
            let instance = format!("kivotos-{short_id}");
            let host_name = format!("{instance}.local.");
            let props = [
                ("id", mdns_id.as_str()),
                ("name", mdns_name.as_str()),
                ("ver", env!("CARGO_PKG_VERSION")),
                ("auth", if auth_required { "1" } else { "0" }),
            ];
            // Prefer the primary LAN IPv4 (the source address of the default route).
            // `enable_addr_auto()` can pick a docker/virtual bridge address on hosts
            // with many interfaces, advertising an unreachable endpoint over mDNS.
            let lan_ip = primary_lan_ip();
            let ip_str = lan_ip.clone().unwrap_or_default();
            let service = match mdns_sd::ServiceInfo::new(
                MDNS_SERVICE_TYPE,
                &instance,
                &host_name,
                ip_str.as_str(),
                http_port,
                &props[..],
            ) {
                Ok(s) => {
                    if lan_ip.is_some() {
                        s
                    } else {
                        s.enable_addr_auto()
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "mdns: failed to build service info");
                    return;
                }
            };
            if let Err(e) = daemon.register(service) {
                tracing::warn!(error = %e, "mdns: failed to register service");
                return;
            }
            tracing::info!(
                service = MDNS_SERVICE_TYPE,
                instance = %instance,
                port = http_port,
                "mdns discovery active"
            );
            // Keep the daemon alive for the lifetime of the server process.
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        })
        .ok();

    // 2. UDP broadcast responder on :7301
    tokio::spawn(async move {
        let bind_addr = format!("0.0.0.0:{DISCOVERY_UDP_PORT}");
        let socket = match tokio::net::UdpSocket::bind(&bind_addr).await {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!(addr = %bind_addr, error = %e, "udp discovery bind failed");
                return;
            }
        };
        let _ = socket.set_broadcast(true);
        tracing::info!(port = DISCOVERY_UDP_PORT, "udp discovery responder active");

        let mut buf = [0u8; 512];
        loop {
            let Ok((len, peer)) = socket.recv_from(&mut buf).await else {
                continue;
            };
            let msg = std::str::from_utf8(&buf[..len]).unwrap_or("").trim();
            if !msg.starts_with(DISCOVERY_PROBE) {
                continue;
            }

            let db_clone = db.clone();
            let payload = tokio::task::spawn_blocking(move || {
                let id = ensure_vault_id(&db_clone);
                let name = settings::get_or(&db_clone, settings::keys::VAULT_NAME, "kivotos")
                    .unwrap_or_else(|_| "kivotos".to_string());
                let auth = settings::get(&db_clone, settings::keys::AUTH_PASSWORD_HASH)
                    .ok()
                    .flatten()
                    .is_some_and(|h| !h.is_empty());
                serde_json::json!({
                    "service": "kivotos",
                    "id": id,
                    "name": name,
                    "port": http_port,
                    "auth": auth,
                    "version": env!("CARGO_PKG_VERSION"),
                })
                .to_string()
            })
            .await
            .unwrap_or_default();

            if !payload.is_empty() {
                let _ = socket.send_to(payload.as_bytes(), peer).await;
            }
        }
    });
}

/// Best-effort non-loopback IPv4 URLs for the host machine.
pub fn detect_lan_urls(port: u16) -> Vec<String> {
    let mut out = Vec::new();
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(output) = std::process::Command::new("sh")
            .arg("-c")
            .arg("ip -4 -o addr show scope global 2>/dev/null | awk '{print $4}' || ifconfig 2>/dev/null | grep 'inet ' | awk '{print $2}'")
            .output()
        {
            let txt = String::from_utf8_lossy(&output.stdout);
            for line in txt.lines() {
                let ip_str = line.trim().split('/').next().unwrap_or("");
                if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                    if !ip.is_loopback() && !ip.is_link_local() {
                        out.push(format!("http://{ip}:{port}"));
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("ipconfig").output() {
            let txt = String::from_utf8_lossy(&output.stdout);
            for line in txt.lines() {
                let l = line.trim();
                if l.to_ascii_lowercase().starts_with("ipv4 address") {
                    if let Some(after) = l.split(':').nth(1) {
                        if let Ok(ip) = after.trim().parse::<Ipv4Addr>() {
                            if !ip.is_loopback() && !ip.is_link_local() {
                                out.push(format!("http://{ip}:{port}"));
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// Build a `kivotos://connect?...` deep-link URI encoding all configured
/// endpoints (LAN, Tailscale, Public DNS) so the Android app can configure
/// itself in a single QR scan.
pub fn build_connect_uri(
    vault_id: &str,
    name: &str,
    lan_url: Option<&str>,
    tailscale_url: Option<&str>,
    public_url: Option<&str>,
    auth_required: bool,
) -> String {
    let mut params: Vec<(&str, String)> = vec![
        ("id", vault_id.to_string()),
        ("name", name.to_string()),
        ("auth", if auth_required { "1" } else { "0" }.to_string()),
    ];
    if let Some(u) = lan_url.filter(|s| !s.trim().is_empty()) {
        params.push(("lan", u.trim().to_string()));
    }
    if let Some(u) = tailscale_url.filter(|s| !s.trim().is_empty()) {
        params.push(("ts", u.trim().to_string()));
    }
    if let Some(u) = public_url.filter(|s| !s.trim().is_empty()) {
        params.push(("public", u.trim().to_string()));
    }
    let query = params
        .into_iter()
        .map(|(k, v)| format!("{k}={}", pct_encode(&v)))
        .collect::<Vec<_>>()
        .join("&");
    format!("kivotos://connect?{query}")
}

fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
