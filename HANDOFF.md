# Handoff

Running notes for [weirdnet-relay](https://github.com/WeirdBrains/weirdnet-relay), newest first.

## 2026-11-29: release with the Rust weirdnet-release (helpers 0.5.0)

- What changed: Releases now go through the Rust `weirdnet-release` from weirdnet-project-helpers 0.5.0. The crate source is vendored in `scripts/weirdnet-release/` with `weirdnet-vendor` and run with `scripts/weirdnet-release/run`. The Python `scripts/weirdnet_release.py` is gone, and `release.toml` pins `helpers = "0.5.0"`. Docs, comments and any CI now name the new command. packaging/arch/recipe.py, which loaded the Python script as a library, is now packaging/arch/recipe.sh in plain shell. It gets .SRCINFO from makepkg --printsrcinfo when makepkg is installed, otherwise from weirdnet-release taur-srcinfo. In a git checkout with cargo it runs weirdnet-release taur-check, and with --archive it packs the TAUR archive with tar. The Arch CI containers no longer install python, and the Release workflow's release and taur jobs now set up Rust.
- Commits: this change (see `git log`).
- Checks: Before and after, run offline on the branch (no hooks, no crates.io): `validate` was differs (see below) (exit 0) and `--dry-run` was differs (see below) (exit 0) against the old Python script. `weirdnet-vendor --check` passes. `cargo metadata` shows the same workspace members, and Cargo.lock is untouched. The validate and dry-run differences come from helpers 0.4.x, which came after the vendored 0.3.2: validate notes freebsd and openbsd as not listed, and the dry run prints 'lock now: Cargo.lock has 0.8.2' for the [[requires]] lock. recipe.sh against the old recipe.py, for 0.6.1 and 0.2.0-alpha.1 with test sums: the same stdout, PKGBUILD, .SRCINFO and install file, and the same archive name, entries and modes. The only difference is the template comment that names the script. The builtin .SRCINFO matches the makepkg one, and bad-version, missing-sum and 0.1.0 runs fail the same way. Not run: build.sh in the Arch container (CI does that).
- Not tested: CI on GitHub (not pushed yet), a real release.
- Left: nothing for the release tool.
- Next: push when Michael approves.

## 2026-11-21: v0.6.1, public-content patch release

- What changed: v0.6.1 republishes the 0.6 line with the public-content rules applied (Weird Brains LLC as the copyright holder, m3talsmith as the author, no machine details), on top of `53d3e36`. No code or API changes. Its exact pins move to the republished weirdnet-net 0.8.2, weirdnet-storage 0.1.1, weirdnet-push 0.1.1 and weirdnet-update 0.2.2.
- Commits: `53d3e36` and the `release: v0.6.1` commit tagged [v0.6.1](https://github.com/WeirdBrains/weirdnet-relay/releases/tag/v0.6.1).
- Checks: cargo fmt, clippy, test and package; the packaged crate was scanned for private terms before publishing.
- Not tested: nothing beyond the crate's own test suite.
- Left: earlier versions on this line are yanked on [crates.io](https://crates.io/crates/weirdnet-relay/versions).
- Next: nothing for this release.

