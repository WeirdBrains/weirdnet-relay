# Handoff

Running notes for [weirdnet-relay](https://github.com/WeirdBrains/weirdnet-relay), newest first.

## 2026-12-14: v0.8.0 released

- What changed: released v0.8.0 with the release tool from [78c3e44](https://github.com/WeirdBrains/weirdnet-relay/commit/78c3e440d149dfe53ef4384a34a45206af801d2d): release commit [7c9eba2](https://github.com/WeirdBrains/weirdnet-relay/commit/7c9eba25f90fc17b94221dc75830ece0a5cfe4c3), tag [v0.8.0](https://github.com/WeirdBrains/weirdnet-relay/releases/tag/v0.8.0), on [crates.io](https://crates.io/crates/weirdnet-relay/0.8.0) and [docs.rs](https://docs.rs/weirdnet-relay/0.8.0).
- Checks run: the release tool checks before the commit; CI on the release commit passed (CI run 49376577967, CI run 49376577068, Release run 49376577362).
- Not tested: live networks and devices.
- What's left and next: nothing for this release; the Weirdnet site lists v0.8.0.

## 2026-12-14: weirdnet-net 0.9 (release 0.8.0)

- What changed: weirdnet-net `=0.8.2` → `=0.9.0` (and the `[[requires]]` pin in `release.toml`), weirdnet-presence 0.1.1 → 0.2.0, weirdnet-service 0.1 → 0.2.0; weirdnet-storage stays `=0.1.1`. No code changes were needed; the CHANGELOG line says only that the relay's own protocols are unchanged. The `[[requires]]` pin in `release.toml` moved to 0.9.0 in a third commit (the first release attempt stopped before committing anything because it still read 0.8.2). Commits: this one and the two before it.
- Checks run: `cargo fmt --check`, `cargo clippy --locked --all-targets --all-features -- -D warnings`, `cargo test --locked --all-features` and `cargo test --locked`, against the published weirdnet-net 0.9 crates.
- Not tested: live networks and devices.
- What's left and next: release v0.8.0 with the release tool from this commit once CI is green, then update the version on the Weirdnet site.

## 2026-12-02: v0.7.0 released (`[presence]`)

- Tag [v0.7.0](https://github.com/WeirdBrains/weirdnet-relay/releases/tag/v0.7.0), on [crates.io](https://crates.io/crates/weirdnet-relay/0.7.0), cut on green CI of the Arch package fix. The Release workflow (both builds, both package jobs, release and TAUR) finished green. Not deployed: the public relay still runs what it ran; `[presence]` is off by default.
- The earlier `packages` failures (RPM macro, Arch OpenSSL 4) are fixed in the spec, the PKGBUILD and the install test; the workflow files were not changed (the box's token has no workflow scope).
- Left: the relay page on [net.weirdbrains.com](https://net.weirdbrains.com/relay) (the `weirdnet-site` repo) needs a `[presence]` paragraph; deployment of 0.7.0 with `[presence]` on is an operator decision.
- Next: nothing for this release.

## 2026-12-02: CI fixes for the packages job

- Arch: the binary links `libcrypto.so.3`, and the Arch image now ships OpenSSL 4 (`libcrypto.so.4`), so the install test failed. The PKGBUILD now depends on `libcrypto.so=3-64` (provided by `openssl-3`, or by `openssl` before OpenSSL 4) and the install test syncs the package databases first so that dependency resolves.

## 2026-12-02: CI fix for the RPM job

- The `packages` job failed on the Fedora image because `%{_unitdir}` is not defined without systemd-rpm-macros (it also failed on an earlier run, 2026-11-30, before the presence work). The spec now writes the unit to `%{_prefix}/lib/systemd/system` instead of using the macro.

## 2026-12-02: `[presence]` directory (unreleased)

- What changed: an optional `[presence]` section (off by default) runs the [weirdnet-presence](https://github.com/WeirdBrains/weirdnet-presence) 0.1.1 directory on `/weirdnet/presence/1` with its own two-thread runtime. New config (`max_records`, `publishes_per_minute`, `max_ttl_secs`, `max_page`, validated), a database migration (`presence_bans`), the `ban-identity`, `unban-identity` and `banned-identities` commands, a `sync_bans` pass in the five-second tick, and the info document's `presence` field and protocol entry. README, DEPLOY.md and the example config are updated.
- Checks: `cargo fmt`, clippy with warnings denied, `cargo test` (new: config, store and a real-relay-on-loopback test that publishes, lists, refuses forged, too-long-lived and over-rate records, and applies and lifts a ban), `cargo doc` with warnings denied.
- Not tested: a deployed relay, many publishers at load, the directory reached through a circuit.
- Left: the relay page on the Weirdnet site still needs a `[presence]` paragraph (the site repo is `weirdnet-site`).
- Next: release 0.7.0 once CI is green.

## 2026-11-21: v0.6.1, public-content patch release

- What changed: v0.6.1 republishes the 0.6 line with the public-content rules applied (Weird Brains LLC as the copyright holder, m3talsmith as the author, no machine details), on top of `53d3e36`. No code or API changes. Its exact pins move to the republished weirdnet-net 0.8.2, weirdnet-storage 0.1.1, weirdnet-push 0.1.1 and weirdnet-update 0.2.2.
- Commits: `53d3e36` and the `release: v0.6.1` commit tagged [v0.6.1](https://github.com/WeirdBrains/weirdnet-relay/releases/tag/v0.6.1).
- Checks: cargo fmt, clippy, test and package; the packaged crate was scanned for private terms before publishing.
- Not tested: nothing beyond the crate's own test suite.
- Left: earlier versions on this line are yanked on [crates.io](https://crates.io/crates/weirdnet-relay/versions).
- Next: nothing for this release.

