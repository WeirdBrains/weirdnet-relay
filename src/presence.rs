//! The presence directory on the relay (`/weirdnet/presence/1`, from [`weirdnet_presence`]).
//!
//! Nodes publish a signed record that says they are online, away or busy, and refresh it
//! before it expires; anyone can page the list of who is online for an app. The relay checks
//! every publish (signature, time window, ban list, a rate limit per identity), holds records
//! in memory only and drops each when it expires. A record carries no status line, project
//! or last-seen time: those go from node to node between trusted contacts and never reach the
//! relay.
//!
//! The ban list is in the database (`ban-identity`); a running relay picks changes up within
//! seconds ([`PresenceService::sync_bans`]).
use crate::config::Presence as PresenceConfig;
use crate::error::{Error, Result};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use weirdnet_net::{Message, Node};
use weirdnet_presence::{Config, Directory, Stats};

/// The directory and the runtime that serves it.
pub struct PresenceService {
    dir: Arc<Directory>,
    banned: Mutex<HashSet<String>>,
    server: Option<weirdnet_service::net::Server>,
    rt: Option<tokio::runtime::Runtime>,
}

fn directory_config(cfg: &PresenceConfig) -> Config {
    Config {
        max_ttl_ms: i64::from(cfg.max_ttl_secs) * 1000,
        publishes_per_minute: cfg.publishes_per_minute,
        max_records: cfg.max_records,
        max_page: cfg.max_page,
        ..Config::default()
    }
}

impl PresenceService {
    /// Start serving a directory on `node`.
    pub fn start<Q: Message, R: Message>(cfg: &PresenceConfig, node: &Arc<Node<Q, R>>) -> Result<Self> {
        let dir = Arc::new(Directory::new(directory_config(cfg)));
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("weirdnet-relay-presence").build()?;
        let server = {
            let _enter = rt.enter();
            weirdnet_presence::serve(node, dir.clone()).map_err(|e| Error::Presence(e.to_string()))?
        };
        Ok(PresenceService { dir, banned: Mutex::new(HashSet::new()), server: Some(server), rt: Some(rt) })
    }

    /// The directory, for counters and tests.
    pub fn directory(&self) -> &Directory {
        &self.dir
    }

    /// Counters for the log.
    pub fn stats(&self) -> Stats {
        self.dir.stats()
    }

    /// Bring the directory's ban list in line with `want` (peer ids): ban what is new, lift
    /// what is gone.
    pub fn sync_bans(&self, want: &HashSet<String>) {
        let mut have = self.banned.lock().unwrap_or_else(|p| p.into_inner());
        for p in want.difference(&have) {
            self.dir.ban_peer(p);
            tracing::info!(peer = %p, "presence: identity banned");
        }
        for p in have.difference(want) {
            self.dir.unban_peer(p);
            tracing::info!(peer = %p, "presence: identity allowed again");
        }
        *have = want.clone();
    }
}

impl Drop for PresenceService {
    fn drop(&mut self) {
        drop(self.server.take());
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }
}
