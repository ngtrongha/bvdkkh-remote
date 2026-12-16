// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

use std::{
    collections::HashSet,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

use hbb_common::{
    bail,
    config::{self, Config, LanPeers, PeerConfig, RELAY_PORT, RENDEZVOUS_PORT},
    log,
    protobuf::Message as _,
    rendezvous_proto::{rendezvous_message, PeerDiscovery, RendezvousMessage},
    socket_client::{connect_tcp, connect_tcp_local},
    timeout,
    tokio::{self, net::UdpSocket},
    ResultType, Stream,
};

pub const ALLOWED_LAN_PREFIX: [u8; 2] = [10, 0];
pub const SERVER_OFFLINE_GRACE: Duration = Duration::from_secs(12);
pub const PEER_LAN_IP_OPTION_KEY: &str = "last-lan-ip";
pub const DIRECT_REJECT_LOG_INTERVAL: Duration = Duration::from_secs(60);

const FAST_RENDEZVOUS_PROBE_TIMEOUT_MS: u64 = 2_500;
const DIRECT_FALLBACK_CONNECT_TIMEOUT_MS: u64 = 2_000;
const DIRECT_FALLBACK_DISCOVER_TIMEOUT_MS: u64 = 1_500;
const DIRECT_FALLBACK_DNS_TIMEOUT_MS: u64 = 1_500;

#[cfg(not(target_os = "ios"))]
const VIRTUAL_ADAPTER_KEYWORDS: &[&str] = &[
    "virtual", "vbox", "vmware", "hyper-v", "vethernet", "wsl",
    "npcap", "loopback", "tunnel", "tap", "tun", "bluetooth",
    "tailscale", "zerotier", "wireguard", "openvpn", "anyconnect",
    "fortinet", "hamachi", "docker", "container", "parallels", "qemu", "xen",
];

#[inline]
pub fn canonical_ipv4(ip: IpAddr) -> Option<Ipv4Addr> {
    match ip {
        IpAddr::V4(v4) => Some(v4),
        IpAddr::V6(v6) => {
            let [a, b, c, d, e, f, g, h] = v6.segments();
            if a == 0 && b == 0 && c == 0 && d == 0 && e == 0 && f == 0xffff {
                Some(Ipv4Addr::new(
                    (g >> 8) as u8,
                    (g & 0xff) as u8,
                    (h >> 8) as u8,
                    (h & 0xff) as u8,
                ))
            } else {
                None
            }
        }
    }
}

#[inline]
pub fn is_allowed_lan_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    octets[0] == ALLOWED_LAN_PREFIX[0] && octets[1] == ALLOWED_LAN_PREFIX[1]
}

#[inline]
pub fn is_allowed_lan_ip(ip: IpAddr) -> bool {
    canonical_ipv4(ip).map_or(false, is_allowed_lan_ipv4)
}

#[cfg(not(target_os = "ios"))]
fn is_virtual_adapter(name: &str, desc: &str, friendly: &str) -> bool {
    let combined = format!("{} {} {}", name, desc, friendly).to_lowercase();
    VIRTUAL_ADAPTER_KEYWORDS
        .iter()
        .any(|&keyword| combined.contains(keyword))
}

#[cfg(not(target_os = "ios"))]
pub fn physical_allowed_lan_ipv4s() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let mut out: Vec<(Ipv4Addr, Ipv4Addr)> = Vec::new();
    let mut seen: HashSet<Ipv4Addr> = HashSet::new();

    for iface in default_net::get_interfaces() {
        if matches!(
            iface.if_type,
            default_net::interface::InterfaceType::Loopback
                | default_net::interface::InterfaceType::Tunnel
        ) {
            continue;
        }
        let desc = iface.description.as_deref().unwrap_or_default();
        let friendly = iface.friendly_name.as_deref().unwrap_or_default();
        if is_virtual_adapter(&iface.name, desc, friendly) {
            continue;
        }
        for ipv4 in &iface.ipv4 {
            let addr = ipv4.addr;
            if is_allowed_lan_ipv4(addr) && seen.insert(addr) {
                let bcast = Ipv4Addr::from(u32::from(addr) | !u32::from(ipv4.netmask));
                out.push((addr, bcast));
            }
        }
    }

    out
}

#[cfg(target_os = "ios")]
pub fn physical_allowed_lan_ipv4s() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    if socket
        .connect((crate::remote_endpoint::INTERNAL_HOST, RENDEZVOUS_PORT as u16))
        .is_err()
    {
        return Vec::new();
    }
    let Ok(local_addr) = socket.local_addr() else {
        return Vec::new();
    };
    if let Some(v4) = canonical_ipv4(local_addr.ip()).filter(|ip| is_allowed_lan_ipv4(*ip)) {
        vec![(v4, Ipv4Addr::BROADCAST)]
    } else {
        Vec::new()
    }
}

#[inline]
pub fn has_allowed_lan_interface() -> bool {
    !physical_allowed_lan_ipv4s().is_empty()
}

pub struct DirectServerGate {
    offline_since: Option<Instant>,
}

impl DirectServerGate {
    pub fn new() -> Self {
        Self {
            offline_since: None,
        }
    }

    pub fn should_listen(
        &mut self,
        now: Instant,
        option_enabled: bool,
        service_stopped: bool,
        server_online: bool,
        on_allowed_lan: bool,
    ) -> bool {
        if server_online {
            self.offline_since = None;
            return false;
        }
        let since = *self.offline_since.get_or_insert(now);
        if !option_enabled || service_stopped || !on_allowed_lan {
            return false;
        }
        now.duration_since(since) >= SERVER_OFFLINE_GRACE
    }
}

#[inline]
pub fn is_rendezvous_server_online() -> bool {
    config::get_online_state() > 0
}

#[inline]
pub fn is_allowed_direct_connection(peer_ip: IpAddr, local_ip: IpAddr, server_online: bool) -> bool {
    !server_online && is_allowed_lan_ip(peer_ip) && is_allowed_lan_ip(local_ip)
}

#[inline]
pub fn direct_access_port() -> u16 {
    Config::get_option("direct-access-port")
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .unwrap_or((RELAY_PORT + 1) as u16)
}

pub fn remember_peer_lan_ip(peer_id: &str, ip: IpAddr) {
    if peer_id.is_empty()
        || hbb_common::is_ip_str(peer_id)
        || hbb_common::is_domain_port_str(peer_id)
    {
        return;
    }
    let Some(v4) = canonical_ipv4(ip).filter(|addr| is_allowed_lan_ipv4(*addr)) else {
        return;
    };
    let ip_str = v4.to_string();
    let mut cfg = PeerConfig::load(peer_id);
    if cfg.options.get(PEER_LAN_IP_OPTION_KEY).map(String::as_str) != Some(ip_str.as_str()) {
        cfg.options.insert(PEER_LAN_IP_OPTION_KEY.to_owned(), ip_str);
        cfg.store(peer_id);
    }
}

fn valid_hostname(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("localhost")
        || trimmed.eq_ignore_ascii_case("unknown")
    {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn push_unique_ip(ips: &mut Vec<Ipv4Addr>, seen: &mut HashSet<Ipv4Addr>, ip: Ipv4Addr) {
    if is_allowed_lan_ipv4(ip) && seen.insert(ip) {
        ips.push(ip);
    }
}

fn collect_cached_candidates(peer_id: &str) -> (Vec<Ipv4Addr>, Option<String>) {
    let mut ips: Vec<Ipv4Addr> = Vec::new();
    let mut seen: HashSet<Ipv4Addr> = HashSet::new();

    let cfg = PeerConfig::load(peer_id);
    if let Some(raw_ip) = cfg.options.get(PEER_LAN_IP_OPTION_KEY) {
        if let Ok(ip) = raw_ip.parse::<IpAddr>() {
            if let Some(v4) = canonical_ipv4(ip) {
                push_unique_ip(&mut ips, &mut seen, v4);
            }
        }
    }
    let mut hostname = valid_hostname(&cfg.info.hostname);

    for peer in LanPeers::load().peers {
        if peer.id == peer_id {
            for raw_ip in peer.ip_mac.keys() {
                if let Ok(ip) = raw_ip.parse::<IpAddr>() {
                    if let Some(v4) = canonical_ipv4(ip) {
                        push_unique_ip(&mut ips, &mut seen, v4);
                    }
                }
            }
            if hostname.is_none() {
                hostname = valid_hostname(&peer.hostname);
            }
        }
    }

    (ips, hostname)
}

#[inline]
pub fn is_server_likely_offline() -> bool {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        crate::ui_interface::get_connect_status().status_num <= 0
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        config::get_online_state() <= 0
    }
}

pub fn should_fallback_on_error(err_msg: &str) -> bool {
    let lower = err_msg.to_ascii_lowercase();
    const AUTHORITATIVE_ERRORS: &[&str] = &[
        "remote desktop is offline",
        "id does not exist",
        "key mismatch",
        "key overuse",
        "incoming only mode",
        "other punch hole failure",
        "handshake failed",
        "wrong password",
    ];
    !AUTHORITATIVE_ERRORS.iter().any(|needle| lower.contains(needle))
}

pub async fn probe_rendezvous_fast(rendezvous_server: &str) -> bool {
    connect_tcp(rendezvous_server, FAST_RENDEZVOUS_PROBE_TIMEOUT_MS)
        .await
        .is_ok()
}

async fn discover_peer_lan_ip(peer_id: &str) -> Option<Ipv4Addr> {
    let interfaces = physical_allowed_lan_ipv4s();
    if interfaces.is_empty() {
        return None;
    }

    let mut msg_out = RendezvousMessage::new();
    msg_out.set_peer_discovery(PeerDiscovery {
        cmd: "ping".to_owned(),
        id: Config::get_id(),
        ..Default::default()
    });
    let Ok(payload) = msg_out.write_to_bytes() else {
        return None;
    };

    let broadcast_port = (RENDEZVOUS_PORT + 3) as u16;
    let mut sockets: Vec<UdpSocket> = Vec::new();
    for (local_ip, bcast_ip) in &interfaces {
        if let Ok(sock) = UdpSocket::bind(SocketAddr::new(IpAddr::V4(*local_ip), 0)).await {
            if sock.set_broadcast(true).is_ok() {
                let _ = sock
                    .send_to(&payload, SocketAddr::new(IpAddr::V4(*bcast_ip), broadcast_port))
                    .await;
                let _ = sock
                    .send_to(
                        &payload,
                        SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), broadcast_port),
                    )
                    .await;
                sockets.push(sock);
            }
        }
    }

    if let Ok(sock) = UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0)).await
    {
        if sock.set_broadcast(true).is_ok() {
            let _ = sock
                .send_to(
                    &payload,
                    SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), broadcast_port),
                )
                .await;
            sockets.push(sock);
        }
    }

    if sockets.is_empty() {
        return None;
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Ipv4Addr>();
    let target_id = peer_id.to_owned();
    let deadline = Instant::now() + Duration::from_millis(DIRECT_FALLBACK_DISCOVER_TIMEOUT_MS);

    for sock in sockets {
        let tx = tx.clone();
        let target_id = target_id.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 2048];
            loop {
                let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                let remaining_ms = remaining.as_millis().clamp(1, u64::MAX as u128) as u64;
                let Ok(Ok((len, src))) = timeout(remaining_ms, sock.recv_from(&mut buf)).await
                else {
                    break;
                };
                if let Ok(msg_in) = RendezvousMessage::parse_from_bytes(&buf[..len]) {
                    if let Some(rendezvous_message::Union::PeerDiscovery(p)) = msg_in.union {
                        if p.cmd == "pong" && p.id == target_id {
                            if let Some(v4) =
                                canonical_ipv4(src.ip()).filter(|ip| is_allowed_lan_ipv4(*ip))
                            {
                                let _ = tx.send(v4);
                                break;
                            }
                        }
                    }
                }
            }
        });
    }
    drop(tx);

    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
        return None;
    };
    let remaining_ms = remaining.as_millis().clamp(1, u64::MAX as u128) as u64;
    timeout(remaining_ms, rx.recv()).await.ok().flatten()
}

async fn try_connect_lan_ip(ip: Ipv4Addr, port: u16) -> ResultType<Stream> {
    let target = SocketAddr::new(IpAddr::V4(ip), port);
    connect_tcp_local(target, None, DIRECT_FALLBACK_CONNECT_TIMEOUT_MS).await
}

pub async fn connect_peer_fallback(peer_id: &str) -> ResultType<(Stream, Ipv4Addr)> {
    if !has_allowed_lan_interface() {
        bail!("Not on hospital LAN 10.0.0.0/16");
    }

    let port = direct_access_port();
    let mut tried: HashSet<Ipv4Addr> = HashSet::new();
    let (cached_ips, hostname) = collect_cached_candidates(peer_id);

    for ip in cached_ips {
        if !tried.insert(ip) {
            continue;
        }
        if let Ok(stream) = try_connect_lan_ip(ip, port).await {
            remember_peer_lan_ip(peer_id, IpAddr::V4(ip));
            log::info!(
                "Connected to peer {} via cached LAN direct {}:{}",
                peer_id,
                ip,
                port
            );
            return Ok((stream, ip));
        }
    }

    if let Some(ip) = discover_peer_lan_ip(peer_id).await {
        if tried.insert(ip) {
            if let Ok(stream) = try_connect_lan_ip(ip, port).await {
                remember_peer_lan_ip(peer_id, IpAddr::V4(ip));
                log::info!(
                    "Connected to peer {} via UDP-discovered LAN direct {}:{}",
                    peer_id,
                    ip,
                    port
                );
                return Ok((stream, ip));
            }
        }
    }

    if let Some(host) = hostname {
        if let Ok(Ok(addrs)) = timeout(
            DIRECT_FALLBACK_DNS_TIMEOUT_MS,
            tokio::net::lookup_host((host.as_str(), port)),
        )
        .await
        {
            for addr in addrs {
                let Some(ip) = canonical_ipv4(addr.ip()).filter(|v4| is_allowed_lan_ipv4(*v4))
                else {
                    continue;
                };
                if !tried.insert(ip) {
                    continue;
                }
                if let Ok(stream) = try_connect_lan_ip(ip, port).await {
                    remember_peer_lan_ip(peer_id, IpAddr::V4(ip));
                    log::info!(
                        "Connected to peer {} via hostname-resolved LAN direct {}:{}",
                        peer_id,
                        ip,
                        port
                    );
                    return Ok((stream, ip));
                }
            }
        }
    }

    bail!("Failed to connect via rendezvous server and LAN 10.0.0.0/16 direct fallback")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_lan_ip_accepts_only_10_0_slash_16_and_ipv4_mapped() {
        assert!(is_allowed_lan_ip("10.0.0.1".parse().unwrap()));
        assert!(is_allowed_lan_ip("10.0.2.251".parse().unwrap()));
        assert!(is_allowed_lan_ip("10.0.1.2".parse().unwrap()));
        assert!(is_allowed_lan_ip("10.0.255.254".parse().unwrap()));
        assert!(is_allowed_lan_ip("::ffff:10.0.1.2".parse().unwrap()));

        assert!(!is_allowed_lan_ip("10.1.0.1".parse().unwrap()));
        assert!(!is_allowed_lan_ip("10.8.0.2".parse().unwrap()));
        assert!(!is_allowed_lan_ip("10.255.255.254".parse().unwrap()));
        assert!(!is_allowed_lan_ip("::ffff:10.1.2.3".parse().unwrap()));
        assert!(!is_allowed_lan_ip("172.16.3.28".parse().unwrap()));
        assert!(!is_allowed_lan_ip("192.168.1.10".parse().unwrap()));
        assert!(!is_allowed_lan_ip("100.64.0.1".parse().unwrap()));
        assert!(!is_allowed_lan_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_allowed_lan_ip("8.8.8.8".parse().unwrap()));
        assert!(!is_allowed_lan_ip("::1".parse().unwrap()));
        assert!(!is_allowed_lan_ip("fe80::1".parse().unwrap()));
        assert!(!is_allowed_lan_ip("fc00::1".parse().unwrap()));
        assert!(!is_allowed_lan_ip("::10.0.0.1".parse().unwrap()));
    }

    #[test]
    fn direct_server_gate_requires_grace_period_offline_lan_and_option() {
        let mut gate = DirectServerGate::new();
        let t0 = Instant::now();

        assert!(!gate.should_listen(t0, true, false, false, true));
        assert!(!gate.should_listen(t0 + Duration::from_secs(11), true, false, false, true));
        assert!(gate.should_listen(t0 + SERVER_OFFLINE_GRACE, true, false, false, true));

        assert!(!gate.should_listen(t0 + Duration::from_secs(15), true, false, false, false));
        assert!(!gate.should_listen(t0 + Duration::from_secs(15), false, false, false, true));
        assert!(!gate.should_listen(t0 + Duration::from_secs(15), true, true, false, true));

        assert!(!gate.should_listen(t0 + Duration::from_secs(16), true, false, true, true));

        let t1 = t0 + Duration::from_secs(17);
        assert!(!gate.should_listen(t1, true, false, false, true));
        assert!(gate.should_listen(t1 + SERVER_OFFLINE_GRACE, true, false, false, true));
    }

    #[test]
    fn direct_connection_filter_enforces_both_endpoints_and_offline() {
        let lan_peer: IpAddr = "10.0.2.251".parse().unwrap();
        let lan_local: IpAddr = "::ffff:10.0.1.2".parse().unwrap();
        let other_ten: IpAddr = "10.1.0.5".parse().unwrap();
        let other_private: IpAddr = "192.168.1.50".parse().unwrap();

        assert!(is_allowed_direct_connection(lan_peer, lan_local, false));
        assert!(!is_allowed_direct_connection(lan_peer, lan_local, true));
        assert!(!is_allowed_direct_connection(other_ten, lan_local, false));
        assert!(!is_allowed_direct_connection(other_private, lan_local, false));
        assert!(!is_allowed_direct_connection(lan_peer, other_private, false));
    }

    #[test]
    fn error_filter_skips_fallback_for_authoritative_server_responses() {
        assert!(!should_fallback_on_error("Remote desktop is offline"));
        assert!(!should_fallback_on_error("ID does not exist"));
        assert!(!should_fallback_on_error("Key mismatch"));
        assert!(!should_fallback_on_error("Key overuse"));
        assert!(!should_fallback_on_error("Incoming only mode"));

        assert!(should_fallback_on_error("Connection refused"));
        assert!(should_fallback_on_error("deadline has elapsed"));
        assert!(should_fallback_on_error("Failed to connect via rendezvous server"));
        assert!(should_fallback_on_error("HTTP error: 502 Bad Gateway"));
    }
}
