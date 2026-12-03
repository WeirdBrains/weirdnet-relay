//! The presence directory on a real relay on loopback: publish, list, refusals, the ban list
//! and the switch that keeps it off by default.
use std::sync::Arc;
use weirdnet_net::{Keypair, Multiaddr, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_presence::{Signed, Status, client};
use weirdnet_relay::config::{Network, Presence};
use weirdnet_relay::store::Store;
use weirdnet_relay::{Config, Relay};
use weirdnet_service::net::NetDialer;
use weirdnet_service::{Client, ServiceError};

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

struct Nothing;
impl weirdnet_net::Handler<(), ()> for Nothing {
    fn request(&self, _: &PeerId, _: ()) {}
}

fn node() -> Arc<Node<(), ()>> {
    Arc::new(
        Node::start(&WEIRDNET, Keypair::generate_ed25519(), NodeConfig { listen: vec![], mdns: false, ..Default::default() }, Arc::new(Nothing))
            .unwrap(),
    )
}

fn relay(presence: Presence) -> (Relay, Multiaddr) {
    let base = format!("/ip4/127.0.0.1/tcp/{}", free_port());
    let cfg = Config {
        network: Network { listen: vec![base.clone()], external: vec![base.clone()], ..Default::default() },
        wake: weirdnet_relay::config::Wake { enabled: false, ..Default::default() },
        presence,
        ..Default::default()
    };
    let relay = Relay::start(cfg, Store::open_in_memory().unwrap()).unwrap();
    let addr = format!("{base}/p2p/{}", relay.peer_id()).parse().unwrap();
    (relay, addr)
}

fn code(e: &ServiceError) -> String {
    match e {
        ServiceError::App { code, .. } => code.clone(),
        other => other.to_string(),
    }
}

fn on() -> Presence {
    Presence { enabled: true, ..Default::default() }
}

#[test]
fn it_is_off_by_default_and_the_info_document_says_so() {
    assert!(!Config::default().presence.enabled);
    let (r, _) = relay(Presence::default());
    assert!(r.presence().is_none());
    let info = r.refresh();
    assert!(!info.presence);
    assert!(!info.protocols.iter().any(|p| p.contains("presence")));
    r.stop();
    let (r, _) = relay(on());
    let info = r.refresh();
    assert!(info.presence);
    assert!(info.protocols.contains(&"/weirdnet/presence/1".to_string()), "{:?}", info.protocols);
    r.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn publish_list_refuse_and_ban_on_a_relay() {
    let (relay, addr) = relay(Presence { publishes_per_minute: 3, ..on() });
    let n = node();
    let d = NetDialer::new(n.clone());
    d.hint(relay.peer_id(), vec![addr]);
    let session = client::open_session(&Client::new(Arc::new(d)), &relay.peer_id().to_string()).await.unwrap();

    let a = Keypair::generate_ed25519();
    client::publish(&session, Signed::sign(&a, "demo", "anna", Status::Online, 1, 60_000, false).unwrap()).await.unwrap();
    let list = client::list(&session, "demo", 10).await.unwrap();
    assert_eq!((list.len(), list[0].name.as_str()), (1, "anna"));
    assert!(client::list(&session, "elsewhere", 10).await.unwrap().is_empty());

    // a record for someone else's key with the wrong signature
    let b = Keypair::generate_ed25519();
    let mut forged = Signed::sign(&b, "demo", "evil", Status::Online, 1, 60_000, false).unwrap();
    forged.rec.key = a.public().encode_protobuf();
    assert_eq!(code(&client::publish(&session, forged).await.unwrap_err()), "bad-signature");

    // a record that lives longer than the relay allows
    let long = Signed::sign(&b, "demo", "bo", Status::Online, 1, 3_600_000, false).unwrap();
    assert_eq!(code(&client::publish(&session, long).await.unwrap_err()), "bad-time");

    // the per-identity rate limit (3 a minute here; one is used)
    for seq in 2..=3 {
        client::publish(&session, Signed::sign(&a, "demo", "anna", Status::Away, seq, 60_000, false).unwrap()).await.unwrap();
    }
    assert_eq!(
        code(&client::publish(&session, Signed::sign(&a, "demo", "anna", Status::Away, 4, 60_000, false).unwrap()).await.unwrap_err()),
        "rate-limited"
    );

    // the ban list in the database reaches the running directory
    let pid = a.public().to_peer_id().to_string();
    relay.store().ban_identity(&pid, "test", weirdnet_net::now_ms()).unwrap();
    relay.sync_bans().unwrap();
    assert!(client::list(&session, "demo", 10).await.unwrap().is_empty());
    assert_eq!(
        code(&client::publish(&session, Signed::sign(&a, "demo", "anna", Status::Online, 9, 60_000, false).unwrap()).await.unwrap_err()),
        "banned"
    );
    assert_eq!(relay.presence().unwrap().stats().banned, 1);
    relay.store().unban_identity(&pid).unwrap();
    relay.sync_bans().unwrap();
    assert_eq!(relay.presence().unwrap().stats().banned, 0);

    // it does not hold anything on disk: only the ban list is in the database
    assert!(relay.store().banned_identities().unwrap().is_empty());
    relay.stop();
}
