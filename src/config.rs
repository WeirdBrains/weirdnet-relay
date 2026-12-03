//! Configuration: a TOML file, then `WEIRDNET_RELAY_*` environment variables and flags
//! (applied as [`Overrides`]) on top. Flags win over the environment, which wins over the
//! file, which wins over the defaults.
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;
use weirdnet_net::{Multiaddr, NodeConfig, RelayLimits};

/// The default port (TCP and QUIC), Weirdnet's.
pub const DEFAULT_PORT: u16 = 4747;
/// Where the info page listens by default.
pub const DEFAULT_HTTP: &str = "127.0.0.1:4780";
/// The state directory when neither the config nor systemd (`$STATE_DIRECTORY`) names one.
pub const DEFAULT_STATE_DIR: &str = "/var/lib/weirdnet-relay";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The relay's name on its info page and in identify.
    pub name: String,
    /// Who runs it.
    pub operator: String,
    /// Where to send abuse reports and questions.
    pub contact: String,
    /// A line about the relay.
    pub description: String,
    /// Where `relay.db` lives (default: `$STATE_DIRECTORY`, else `/var/lib/weirdnet-relay`).
    pub state_dir: Option<PathBuf>,
    /// The database key file (default: the systemd credential `db-key`).
    pub db_key_file: Option<PathBuf>,
    pub network: Network,
    pub limits: Limits,
    pub http: Http,
    pub wss: Wss,
    pub forwarding: Forwarding,
    pub wake: Wake,
    pub presence: Presence,
    pub updates: Updates,
    pub ddns: Ddns,
    pub log: Log,
}

/// WebSocket over TLS, for clients on networks that only let HTTPS out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wss {
    pub enabled: bool,
    /// The relay's DNS name, the one the certificate is for.
    pub name: String,
    /// The certificate chain and key (PEM), e.g. certbot's `fullchain.pem` and `privkey.pem`.
    /// Without them the relay takes plain WebSocket on `127.0.0.1:<local_port>` from a TLS
    /// reverse proxy (Caddy, nginx) that holds the certificate.
    pub cert: Option<PathBuf>,
    pub key: Option<PathBuf>,
    /// The public port.
    pub port: u16,
    /// The loopback port behind a proxy, or behind forwarding (443 shared by server name).
    pub local_port: u16,
}

/// Public HTTPS forwarding by SNI passthrough for hosts without a public address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Forwarding {
    pub enabled: bool,
    /// Where HTTPS comes in.
    pub https: String,
    /// Where plain HTTP comes in (ACME HTTP-01 for registered names, redirects for the rest);
    /// empty: not at all.
    pub http: String,
    /// Names served on this machine itself, passed untouched to a local address: the info
    /// page's TLS proxy, say (`"relay.example.com" = "127.0.0.1:8443"`).
    pub local: std::collections::BTreeMap<String, String>,
}

/// Dynamic DNS through Grindvakt (grindvakt-core): keeps the relay's name, and its
/// `_dnsaddr` record, pointed at its public address, for a relay at home or on a changing IP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ddns {
    pub enabled: bool,
    /// `digitalocean` or `dnsimple`.
    pub provider: String,
    /// The provider's API token, one line (default: the systemd credential `dns-token`).
    pub token_file: Option<PathBuf>,
    /// DNSimple's account id; unset: looked up from the token.
    pub dnsimple_account: Option<u64>,
    /// The zone at the provider (`example.com`).
    pub zone: String,
    /// The relay's name in the zone (`relay`, or `@` for the zone itself).
    pub name: String,
    /// Which records to keep: `A`, `AAAA`, or both when the host has each.
    pub ipv4: bool,
    pub ipv6: bool,
    /// Also keep `_dnsaddr.<name>` (TXT `dnsaddr=/dns/<name>/…/p2p/<peer id>`) so peers dial
    /// `/dnsaddr/<name>` without knowing the peer id.
    pub dnsaddr: bool,
    pub ttl: u32,
    /// How often to look up the public address.
    pub interval_secs: u64,
    /// The provider's API base URL; empty: the real one (for tests and mocks).
    pub api: String,
}

impl Default for Ddns {
    fn default() -> Self {
        Ddns {
            enabled: false,
            provider: String::new(),
            token_file: None,
            dnsimple_account: None,
            zone: String::new(),
            name: String::new(),
            ipv4: true,
            ipv6: true,
            dnsaddr: true,
            ttl: 300,
            interval_secs: 300,
            api: String::new(),
        }
    }
}

impl Ddns {
    /// The relay's full DNS name.
    pub fn fqdn(&self) -> String {
        let zone = self.zone.trim().trim_end_matches('.').to_ascii_lowercase();
        let name = self.name.trim().trim_end_matches('.').to_ascii_lowercase();
        if name.is_empty() || name == "@" || name == zone {
            zone
        } else if let Some(n) = name.strip_suffix(&format!(".{zone}")) {
            format!("{n}.{zone}")
        } else {
            format!("{name}.{zone}")
        }
    }
}

/// Update announcements (`/weirdnet/updates/1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Updates {
    pub enabled: bool,
    /// The orgs whose announcements this relay carries. Without any, it carries none.
    pub roots: Vec<UpdateRoot>,
    /// Relays to follow (full addresses with `/p2p/`), so announcements published there
    /// reach devices here.
    pub upstream: Vec<String>,
    /// Announcements kept (the latest per org, app and channel).
    pub max_announcements: usize,
    /// Devices and relays subscribed at once.
    pub max_subscribers: usize,
    /// How often subscribers get a keepalive.
    pub keepalive_secs: u64,
}

/// One org a relay carries announcements for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateRoot {
    /// The org's root pin (hex), as compiled into its apps.
    pub pin: String,
    /// Its root envelopes (CBOR files), the first root first, then each rotation.
    pub chain: Vec<PathBuf>,
}

impl Default for Updates {
    fn default() -> Self {
        Updates { enabled: true, roots: vec![], upstream: vec![], max_announcements: 10_000, max_subscribers: 100_000, keepalive_secs: 60 }
    }
}

impl Updates {
    pub fn upstream_addrs(&self) -> Result<Vec<Multiaddr>> {
        multiaddrs("updates.upstream", &self.upstream)
    }
}

/// The relay wake path (`/weirdnet/wake/1`) for phones without APNs or FCM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wake {
    pub enabled: bool,
    /// A push service to follow for relay announcements (`https://push.weirdbrains.com`);
    /// empty: only wakes that peers deliver here.
    pub push: String,
    /// The relay token for `push` (from `weirdnet-push relay-token`), one line.
    pub push_token_file: Option<PathBuf>,
    /// Devices subscribed at once.
    pub max_subscribers: usize,
    /// How long wakes wait for a device that just dropped off.
    pub hold_secs: u64,
    /// Wakes per handle per minute; more are dropped (battery protection).
    pub max_per_minute: u32,
    /// How often subscribed devices get a keepalive.
    pub keepalive_secs: u64,
}

impl Default for Wake {
    fn default() -> Self {
        Wake {
            enabled: true,
            push: String::new(),
            push_token_file: None,
            max_subscribers: 100_000,
            hold_secs: 120,
            max_per_minute: 30,
            keepalive_secs: 60,
        }
    }
}

/// The presence directory (`/weirdnet/presence/1`): which nodes of an app are online. Off by
/// default. Records are signed by the node that publishes them, expire within `max_ttl_secs`
/// and are kept in memory only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Presence {
    pub enabled: bool,
    /// The most records held at once; at the cap a new identity is refused until records expire.
    pub max_records: usize,
    /// Publishes accepted per identity per minute.
    pub publishes_per_minute: usize,
    /// The longest a record may live; publishers refresh before that.
    pub max_ttl_secs: u32,
    /// The most records in one page.
    pub max_page: u32,
}

impl Default for Presence {
    fn default() -> Self {
        Presence { enabled: false, max_records: 20_000, publishes_per_minute: 6, max_ttl_secs: 120, max_page: 500 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    /// TCP and QUIC port when `listen` is empty.
    pub port: u16,
    /// Listen addresses (default: TCP and QUIC on every interface, IPv4 and IPv6).
    pub listen: Vec<String>,
    /// Addresses others reach this relay at (DNS names or public IPs), without `/p2p/`.
    pub external: Vec<String>,
    /// Other relays or bootstrap nodes, with `/p2p/`.
    pub bootstrap: Vec<String>,
    /// mDNS on the local network.
    pub mdns: bool,
}

/// Relay limits. Nothing is capped unless set (`preset = "unlimited"`); `preset = "libp2p"`
/// starts from libp2p's defaults. Any field set here overrides the preset.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub preset: Preset,
    pub max_reservations: Option<usize>,
    pub max_reservations_per_peer: Option<usize>,
    pub reservation_duration_secs: Option<u64>,
    pub max_circuits: Option<usize>,
    pub max_circuits_per_peer: Option<usize>,
    pub max_circuit_duration_secs: Option<u64>,
    /// Bytes per circuit and direction; 0: no limit.
    pub max_circuit_bytes: Option<u64>,
    pub rate_limits: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Unlimited,
    Libp2p,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Http {
    pub enabled: bool,
    pub listen: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Log {
    /// `pretty` or `json`.
    pub format: String,
    /// A `tracing` filter (`info`, `weirdnet_relay=debug,info`, …).
    pub level: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            name: "Weirdnet relay".into(),
            operator: String::new(),
            contact: String::new(),
            description: String::new(),
            state_dir: None,
            db_key_file: None,
            network: Network::default(),
            limits: Limits::default(),
            http: Http::default(),
            wss: Wss::default(),
            forwarding: Forwarding::default(),
            wake: Wake::default(),
            presence: Presence::default(),
            updates: Updates::default(),
            ddns: Ddns::default(),
            log: Log::default(),
        }
    }
}

impl Default for Network {
    fn default() -> Self {
        Network { port: DEFAULT_PORT, listen: vec![], external: vec![], bootstrap: vec![], mdns: false }
    }
}

impl Default for Http {
    fn default() -> Self {
        Http { enabled: true, listen: DEFAULT_HTTP.into() }
    }
}

impl Default for Wss {
    fn default() -> Self {
        Wss { enabled: false, name: String::new(), cert: None, key: None, port: 443, local_port: 4743 }
    }
}

impl Default for Forwarding {
    fn default() -> Self {
        Forwarding { enabled: false, https: "[::]:443".into(), http: "[::]:80".into(), local: Default::default() }
    }
}

impl Default for Log {
    fn default() -> Self {
        Log { format: "pretty".into(), level: "info".into() }
    }
}

/// Values from flags or the environment; `None` keeps the file's.
#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub name: Option<String>,
    pub operator: Option<String>,
    pub contact: Option<String>,
    pub state_dir: Option<PathBuf>,
    pub db_key_file: Option<PathBuf>,
    pub port: Option<u16>,
    pub listen: Vec<String>,
    pub external: Vec<String>,
    pub bootstrap: Vec<String>,
    pub mdns: Option<bool>,
    pub http_listen: Option<String>,
    pub no_http: bool,
    pub limits: Option<Preset>,
    pub log_format: Option<String>,
    pub log_level: Option<String>,
}

fn multiaddrs(what: &str, v: &[String]) -> Result<Vec<Multiaddr>> {
    v.iter().map(|s| s.trim().parse::<Multiaddr>().map_err(|e| Error::Config(format!("{what}: `{s}` is not a multiaddr ({e})")))).collect()
}

fn has_peer(a: &Multiaddr) -> bool {
    a.iter().any(|p| p.tag() == "p2p")
}

impl Config {
    /// Read a TOML file.
    pub fn from_file(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path).map_err(|e| Error::Config(format!("cannot read {}: {e}", path.display())))?;
        Config::from_toml(&text)
    }

    pub fn from_toml(text: &str) -> Result<Config> {
        toml::from_str(text).map_err(|e| Error::Config(e.to_string()))
    }

    /// Apply flags and environment values.
    pub fn apply(&mut self, o: &Overrides) {
        let set = |dst: &mut String, v: &Option<String>| {
            if let Some(v) = v {
                *dst = v.clone();
            }
        };
        set(&mut self.name, &o.name);
        set(&mut self.operator, &o.operator);
        set(&mut self.contact, &o.contact);
        if o.state_dir.is_some() {
            self.state_dir = o.state_dir.clone();
        }
        if o.db_key_file.is_some() {
            self.db_key_file = o.db_key_file.clone();
        }
        if let Some(p) = o.port {
            self.network.port = p;
        }
        for (dst, src) in
            [(&mut self.network.listen, &o.listen), (&mut self.network.external, &o.external), (&mut self.network.bootstrap, &o.bootstrap)]
        {
            if !src.is_empty() {
                *dst = src.clone();
            }
        }
        if let Some(m) = o.mdns {
            self.network.mdns = m;
        }
        set(&mut self.http.listen, &o.http_listen);
        if o.no_http {
            self.http.enabled = false;
        }
        if let Some(p) = o.limits {
            self.limits.preset = p;
        }
        set(&mut self.log.format, &o.log_format);
        set(&mut self.log.level, &o.log_level);
    }

    /// Check everything a start would trip over.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() || self.name.len() > 80 {
            return Err(Error::Config("name: 1 to 80 characters".into()));
        }
        self.listen_addrs()?;
        for a in self.external_addrs()? {
            if has_peer(&a) {
                return Err(Error::Config(format!("external: `{a}` must not carry /p2p/ (the relay adds its own)")));
            }
        }
        for a in self.bootstrap_addrs()? {
            if !has_peer(&a) {
                return Err(Error::Config(format!("bootstrap: `{a}` needs /p2p/<peer id>")));
            }
        }
        self.relay_limits().check()?;
        if self.http.enabled {
            self.http_addr()?;
        }
        if self.wss.enabled {
            if weirdnet_net::ingress::sni::host_name(self.wss.name.as_bytes()).is_none() {
                return Err(Error::Config("wss.name: the relay's DNS name (the certificate's)".into()));
            }
            if self.wss.cert.is_some() != self.wss.key.is_some() {
                return Err(Error::Config("wss: `cert` and `key` go together (or neither, behind a TLS proxy)".into()));
            }
            if self.network.external.is_empty() {
                return Err(Error::Config("wss: set network.external too (the relay then announces exactly those and the WSS address)".into()));
            }
        }
        if self.forwarding.enabled {
            self.forwarding_addrs()?;
            self.forwarding_local()?;
        }
        if self.wake.enabled {
            let w = &self.wake;
            if !(10..=600).contains(&w.keepalive_secs) {
                return Err(Error::Config("wake.keepalive_secs: 10 to 600".into()));
            }
            if w.hold_secs > 3600 || w.max_per_minute == 0 || w.max_subscribers == 0 {
                return Err(Error::Config("wake: hold_secs up to 3600, max_per_minute and max_subscribers at least 1".into()));
            }
            let local = ["http://127.0.0.1", "http://localhost", "http://[::1]"].iter().any(|p| w.push.starts_with(p));
            if !w.push.is_empty() && !w.push.starts_with("https://") && !local {
                return Err(Error::Config("wake.push: an https:// URL (plain http only on loopback)".into()));
            }
            if !w.push.is_empty() && w.push_token_file.is_none() {
                return Err(Error::Config("wake.push needs push_token_file".into()));
            }
        }
        if self.presence.enabled {
            let p = &self.presence;
            if p.max_records == 0 || p.max_page == 0 || p.max_page > 2000 {
                return Err(Error::Config("presence: max_records at least 1, max_page 1 to 2000".into()));
            }
            if !(1..=120).contains(&p.publishes_per_minute) {
                return Err(Error::Config("presence.publishes_per_minute: 1 to 120".into()));
            }
            if !(10..=600).contains(&p.max_ttl_secs) {
                return Err(Error::Config("presence.max_ttl_secs: 10 to 600".into()));
            }
        }
        if self.updates.enabled {
            let u = &self.updates;
            if !(10..=600).contains(&u.keepalive_secs) || u.max_announcements == 0 || u.max_subscribers == 0 {
                return Err(Error::Config("updates: keepalive_secs 10 to 600, max_announcements and max_subscribers at least 1".into()));
            }
            for a in u.upstream_addrs()? {
                if !has_peer(&a) {
                    return Err(Error::Config(format!("updates.upstream: `{a}` needs /p2p/<peer id>")));
                }
            }
            for r in &u.roots {
                if r.pin.len() != 64 || !r.pin.bytes().all(|b| b.is_ascii_hexdigit()) || r.chain.is_empty() {
                    return Err(Error::Config("updates.roots: a 64-hex-digit pin and at least one root file".into()));
                }
            }
        }
        if self.ddns.enabled {
            let d = &self.ddns;
            if !matches!(d.provider.as_str(), "digitalocean" | "dnsimple") {
                return Err(Error::Config("ddns.provider: `digitalocean` or `dnsimple`".into()));
            }
            let fqdn = d.fqdn();
            let label = |l: &str| {
                !l.is_empty()
                    && l.len() <= 63
                    && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && !l.starts_with('-')
                    && !l.ends_with('-')
            };
            let zone = d.zone.trim().trim_end_matches('.');
            if !zone.contains('.') || !fqdn.split('.').all(label) || weirdnet_net::addr::dnsaddr_name(&fqdn).len() > 253 {
                return Err(Error::Config("ddns: zone (example.com) and name (relay, or @) form the relay's DNS name".into()));
            }
            if !d.ipv4 && !d.ipv6 {
                return Err(Error::Config("ddns: keep ipv4, ipv6 or both".into()));
            }
            if !(60..=86_400).contains(&d.ttl) || !(60..=86_400).contains(&d.interval_secs) {
                return Err(Error::Config("ddns: ttl and interval_secs 60 to 86400".into()));
            }
            if !d.api.is_empty() && !d.api.starts_with("https://") && !d.api.starts_with("http://127.0.0.1") {
                return Err(Error::Config("ddns.api: an https:// URL (plain http only on loopback)".into()));
            }
        }
        if !matches!(self.log.format.as_str(), "pretty" | "json") {
            return Err(Error::Config("log.format: `pretty` or `json`".into()));
        }
        Ok(())
    }

    pub fn listen_addrs(&self) -> Result<Vec<Multiaddr>> {
        if self.network.listen.is_empty() { Ok(NodeConfig::default_listen(self.network.port)) } else { multiaddrs("listen", &self.network.listen) }
    }

    pub fn external_addrs(&self) -> Result<Vec<Multiaddr>> {
        multiaddrs("external", &self.network.external)
    }

    pub fn bootstrap_addrs(&self) -> Result<Vec<Multiaddr>> {
        multiaddrs("bootstrap", &self.network.bootstrap)
    }

    /// Where forwarding takes HTTPS and HTTP.
    pub fn forwarding_addrs(&self) -> Result<(SocketAddr, Option<SocketAddr>)> {
        let f = &self.forwarding;
        let https = f.https.parse().map_err(|_| Error::Config(format!("forwarding.https: `{}` is not host:port", f.https)))?;
        let http = if f.http.trim().is_empty() {
            None
        } else {
            Some(f.http.parse().map_err(|_| Error::Config(format!("forwarding.http: `{}` is not host:port", f.http)))?)
        };
        Ok((https, http))
    }

    /// The names forwarding passes to local addresses (the relay's own WSS among them).
    pub fn forwarding_local(&self) -> Result<Vec<(String, SocketAddr)>> {
        let mut v = vec![];
        for (n, a) in &self.forwarding.local {
            let addr = a.parse().map_err(|_| Error::Config(format!("forwarding.local: `{a}` is not host:port")))?;
            let name = weirdnet_net::ingress::sni::host_name(n.as_bytes())
                .ok_or_else(|| Error::Config(format!("forwarding.local: `{n}` is not a host name")))?;
            v.push((name, addr));
        }
        if self.wss.enabled && self.wss.cert.is_some() && !v.iter().any(|(n, _)| n.eq_ignore_ascii_case(&self.wss.name)) {
            v.push((self.wss.name.to_ascii_lowercase(), SocketAddr::from(([127, 0, 0, 1], self.wss.local_port))));
        }
        Ok(v)
    }

    /// The WSS address others dial: `/dns/<name>/tcp/<port>/tls/ws`.
    pub fn wss_external(&self) -> Option<Multiaddr> {
        if !self.wss.enabled {
            return None;
        }
        format!("/dns/{}/tcp/{}/tls/ws", self.wss.name.trim_end_matches('.'), self.wss.port).parse().ok()
    }

    /// Where WSS listens: plain WebSocket on loopback behind a proxy, TLS on loopback behind
    /// forwarding, else TLS on the public port on every interface.
    pub fn wss_listen(&self) -> Vec<Multiaddr> {
        if !self.wss.enabled {
            return vec![];
        }
        let v = if self.wss.cert.is_none() {
            vec![format!("/ip4/127.0.0.1/tcp/{}/ws", self.wss.local_port)]
        } else if self.forwarding.enabled {
            vec![format!("/ip4/127.0.0.1/tcp/{}/tls/ws", self.wss.local_port)]
        } else {
            vec![format!("/ip4/0.0.0.0/tcp/{}/tls/ws", self.wss.port), format!("/ip6/::/tcp/{}/tls/ws", self.wss.port)]
        };
        v.iter().filter_map(|a| a.parse().ok()).collect()
    }

    pub fn http_addr(&self) -> Result<SocketAddr> {
        self.http.listen.parse().map_err(|_| Error::Config(format!("http.listen: `{}` is not host:port", self.http.listen)))
    }

    /// The state directory: configured, else `$STATE_DIRECTORY` (systemd), else the default.
    pub fn state_dir(&self) -> PathBuf {
        if let Some(d) = &self.state_dir {
            return d.clone();
        }
        if let Some(d) = std::env::var_os("STATE_DIRECTORY") {
            // systemd may list several, separated by ':'
            if let Some(first) = d.to_string_lossy().split(':').next() {
                return PathBuf::from(first);
            }
        }
        PathBuf::from(DEFAULT_STATE_DIR)
    }

    /// The database file.
    pub fn db_path(&self) -> PathBuf {
        self.state_dir().join("relay.db")
    }

    /// The relay limits: the preset, with any field set here on top.
    pub fn relay_limits(&self) -> RelayLimits {
        let l = &self.limits;
        let mut r = match l.preset {
            Preset::Unlimited => RelayLimits::unlimited(),
            Preset::Libp2p => RelayLimits::default(),
        };
        if let Some(v) = l.max_reservations {
            r.max_reservations = v;
        }
        if let Some(v) = l.max_reservations_per_peer {
            r.max_reservations_per_peer = v;
        }
        if let Some(v) = l.reservation_duration_secs {
            r.reservation_duration = Duration::from_secs(v);
        }
        if let Some(v) = l.max_circuits {
            r.max_circuits = v;
        }
        if let Some(v) = l.max_circuits_per_peer {
            r.max_circuits_per_peer = v;
        }
        if let Some(v) = l.max_circuit_duration_secs {
            r.max_circuit_duration = Duration::from_secs(v);
        }
        if let Some(v) = l.max_circuit_bytes {
            r.max_circuit_bytes = v;
        }
        if let Some(v) = l.rate_limits {
            r.rate_limits = v;
        }
        r
    }

    /// The node configuration for weirdnet-net.
    pub fn node_config(&self) -> Result<NodeConfig> {
        let mut listen = self.listen_addrs()?;
        let mut external = self.external_addrs()?;
        let mut wss = None;
        if self.wss.enabled {
            listen.extend(self.wss_listen());
            external.extend(self.wss_external());
            if let (Some(c), Some(k)) = (&self.wss.cert, &self.wss.key) {
                wss = Some(weirdnet_net::WssTls::from_pem_files(c, k).map_err(|e| Error::Config(format!("wss: {e}")))?);
            }
        }
        Ok(NodeConfig {
            listen,
            wss,
            mdns: self.network.mdns,
            relay_server: true,
            bootstrap: self.bootstrap_addrs()?,
            relays: vec![],
            memory: false,
            label: self.name.clone(),
            external,
            version: crate::VERSION.into(),
            relay_limits: self.relay_limits(),
            ..Default::default()
        })
    }
}
