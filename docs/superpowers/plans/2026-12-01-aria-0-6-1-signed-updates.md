# Aria 0.6.1 signed updates Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The installed Windows Aria self-installs an update only when the release's
`SHA256SUMS.txt` carries a valid OpenSSH (SSHSIG) Ed25519 signature from a key the owner holds.

**Architecture:** A new `signature` module in `aria-update` parses the embedded allowed-signers
file and verifies an armored SSHSIG over the sums with `ring`. `update_service::find()` reads
`SHA256SUMS.txt.sig` after the sums and before the download. The owner signs each release with
`ssh-keygen -Y sign` through `packaging/signing/sign-release.ps1`.

**Tech Stack:** Rust 1.99.1, ring 0.17.14 (already in Cargo.lock), sha2 0.10, base64 0.22.1,
PowerShell 5.1, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-01-aria-0-6-1-signed-updates-design.md`

## Global Constraints

- No new crates in Cargo.lock; `ring` is added as a direct dependency at `0.17.14` only.
- Namespace `aria-release`; hash algorithm `sha512` only; key type `ssh-ed25519` only; SSHSIG version 1.
- `.sig` read cap: 4 KiB (`SIG_CAP: u64 = 4 * 1024`).
- Missing `.sig` (404) → `UpdateStatus::NotReady`, retried after `deps.retry` (1 h). Bad `.sig` → `UpdateStatus::Failed(UpdateError::Signature)`, next automatic try after `deps.interval` (1 day), nothing downloaded.
- Sidecar beside a kept installer: `<installer>.checked` (hex hash). `.sha256` sidecars are deleted with their installer at start.
- No unwrap/expect outside `#[test]` fns, no `unsafe`, no `#[allow]`. Helpers use `unwrap_or_else(|e| panic!(..))`.
- Tests never touch `%APPDATA%\Aria`, the real cache, or the registry.
- Claude never reads, holds, or types the owner's private key or passphrase.
- Build with `CARGO_TARGET_DIR=C:/Users/hixenpc/.aria-build/target`; before each commit run
  `cargo test --workspace --locked --no-fail-fast -j 4` and
  `cargo clippy --workspace --all-targets --locked -j 4 -- -D warnings`.
- Commit and push to `main`; no branches.

## Review Focus

1. **CRLF line endings.** Git on Windows may check out `allowed_signers` with `\r\n`, and a `.sig` saved through PowerShell may have them too. Both must parse. Test: `crlf_files_parse` (Task 1).
2. **A valid signature by a key that is not on the list** must be refused, not just "a signature that verifies". Test: `a_signature_by_another_key_is_refused` (Task 1).
3. **A one-byte change to the sums after signing** must be refused. Test: `changed_sums_are_refused` (Task 1).
4. **Hostile blobs** (length fields near `u32::MAX`, truncated strings, trailing bytes) must give an error, never a panic or a large allocation. Test: `broken_signatures_never_panic` in `crates/aria-update/tests/garbage.rs` (Task 1).
5. **An installer left over from an older Aria** (a `.sha256` sidecar) must not be offered after the update. Test: `an_installer_checked_without_a_signature_is_not_offered` (Task 2).

---

### Task 0 (owner, runs alongside Tasks 1–3): make the keys

The owner follows the "Making the keys" section of `docs/signing.md` (written in Task 3; until
then the steps below). Claude does none of this.

- [ ] `ssh-keygen -t ed25519 -C aria-release-primary -f <safe place>\aria-release-primary` (asks for a passphrase)
- [ ] `ssh-keygen -t ed25519 -C aria-release-backup -f <other safe place>\aria-release-backup` (its own passphrase)
- [ ] Send Claude the two `.pub` files' contents (public keys only).

### Task 1: SSHSIG verification in `aria-update`

**Files:**
- Create: `crates/aria-update/src/signature.rs`
- Create: `crates/aria-update/src/test_support.rs` (behind feature `test-support`)
- Create: `crates/aria-update/tests/fixtures/sshsig/{test_key.pub,message.txt,message.txt.sig}`
- Create: `packaging/signing/allowed_signers` (comment header only for now)
- Modify: `crates/aria-update/src/lib.rs`, `crates/aria-update/Cargo.toml`, `Cargo.toml` (workspace dep `ring = "0.17.14"`)
- Modify: `crates/aria-update/tests/garbage.rs`

**Interfaces:**
- Produces:
  - `pub struct ReleaseKey(pub [u8; 32])` (Clone, Debug, PartialEq, Eq)
  - `pub fn parse_allowed_signers(text: &str) -> Vec<ReleaseKey>`: lines with `ssh-ed25519` keys whose `namespaces=` option (if any) includes `aria-release`; skips blanks and `#` lines; tolerates `\r\n`; ignores bad lines.
  - `pub fn release_keys() -> Vec<ReleaseKey>`: `parse_allowed_signers(include_str!("../../../packaging/signing/allowed_signers"))`
  - `pub fn verify_sums(sums: &[u8], armored: &str, keys: &[ReleaseKey]) -> Result<(), SignatureError>`
  - `pub enum SignatureError { Armor, Format, Namespace, HashAlgorithm, UnknownKey, Invalid }` (thiserror)
  - `pub const SIG_CAP: u64 = 4 * 1024; pub const NAMESPACE: &str = "aria-release";`
  - feature `test-support`: `pub fn test_key(seed: u8) -> ReleaseKey` and `pub fn sign(seed: u8, message: &[u8]) -> String` (armored SSHSIG made with `ring::signature::Ed25519KeyPair::from_seed_unchecked(&[seed; 32])`, namespace `aria-release`, sha512), and `pub fn sign_with(seed: u8, message: &[u8], namespace: &str, hash: &str) -> String` (`"sha256"` hashes with SHA-256; anything else with SHA-512)

- [ ] **Step 1: Make the ssh-keygen fixture** (throwaway key, no passphrase, private half deleted)

```bash
d=$(mktemp -d) && ssh-keygen -q -t ed25519 -N '' -C aria-test-fixture -f "$d/k"
printf 'aaaa  Aria-9.9.9-setup.exe\n' > crates/aria-update/tests/fixtures/sshsig/message.txt
ssh-keygen -Y sign -f "$d/k" -n aria-release crates/aria-update/tests/fixtures/sshsig/message.txt
cp "$d/k.pub" crates/aria-update/tests/fixtures/sshsig/test_key.pub && rm -rf "$d"
```
Add `crates/aria-update/tests/fixtures/sshsig/* -text` to `.gitattributes` so the fixture's bytes are kept exactly.

- [ ] **Step 2: Write the failing tests** in `signature.rs`:
  - `ssh_keygen_signature_verifies`: key parsed from `test_key.pub` (as an allowed-signers line `x namespaces="aria-release" <pub line>`), `verify_sums(message.txt, message.txt.sig, &[key]) == Ok(())`
  - `changed_sums_are_refused`: fixture message with one byte changed → `Err(Invalid)`
  - `a_signature_by_another_key_is_refused`: `sign(1, m)` checked against `[test_key(2)]` → `Err(UnknownKey)`
  - `another_namespace_is_refused`: `sign_with(1, m, "file", "sha512")` against `[test_key(1)]` → `Err(Namespace)`
  - `sha256_is_refused`: `sign_with(1, m, "aria-release", "sha256")` → `Err(HashAlgorithm)`
  - `crlf_files_parse`: allowed-signers text and armored signature with `\r\n` → same results as `\n`
  - `allowed_signers_skips_other_lines`: comments, `ssh-rsa` lines, `namespaces="file"` lines and broken base64 give no keys; a good line gives one
- [ ] **Step 3: Run them and see them fail** (`cargo test -p aria-update --locked signature` → does not compile / fails)
- [ ] **Step 4: Implement** the parser with a bounds-checked reader (`fn string(&mut self) -> Result<&[u8], SignatureError>`, length checked against remaining bytes before slicing), Ed25519 via `ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)`, SHA-512 via `sha2::Sha512`. Refuse trailing bytes.
- [ ] **Step 5: Add `broken_signatures_never_panic`** to `tests/garbage.rs`: mangle the fixture `.sig` 5,000 times with the existing `Rng` (seed `0x5eed_0007`), feed `verify_sums`; also blobs with each length field set to `0xFFFF_FFFF`. Expect no panic and never `Ok`.
- [ ] **Step 6: Run** `cargo test -p aria-update --locked` → all pass; clippy clean
- [ ] **Step 7: Commit** `feat(update): verify SSHSIG signatures of release checksums`

### Task 2: The update service requires the signature

**Files:**
- Modify: `crates/aria-update/src/release.rs` (`Release.signature: Asset` = `SHA256SUMS.txt.sig`), `crates/aria-update/src/lib.rs` (`UpdateError::Signature`, "the update's signature is not valid")
- Modify: `crates/aria-core/src/update_service.rs`, `crates/aria-core/Cargo.toml` (dev-dep `aria-update` with `test-support`)
- Modify: `crates/aria-app/src/update.rs` (`UpdateError::Signature => "update-reason-signature"`)
- Modify: `locales/{en,ru,hy}/main.ftl` (`update-reason-signature`)

**Interfaces:**
- Consumes: `verify_sums`, `release_keys`, `ReleaseKey`, `SIG_CAP`, `test_support::{test_key, sign}` from Task 1.
- Produces: `UpdateDeps.release_keys: Vec<ReleaseKey>` (`system()` sets `release_keys()`).

- [ ] **Step 1: Failing tests** in `update_service.rs` (harness keys: `vec![test_key(7)]`; `serve_release` gains `sig: Option<String>`; `serve_good_release` serves `sign(7, good_sums())`):
  - `a_newer_release_downloads_verifies_and_is_ready` keeps passing with the signed release.
  - `a_missing_signature_means_not_ready_and_a_retry`: sums served, no `.sig` → `NotReady(v036())`, then a retry after `retry`, installer never requested.
  - `a_bad_signature_is_refused_and_waits_a_day`: `.sig` from `sign(8, ..)` → `Failed(UpdateError::Signature)`, installer never requested, no new request before `interval`.
  - `sums_changed_after_signing_are_refused`: signature over different sums → `Failed(Signature)`.
  - `an_installer_checked_without_a_signature_is_not_offered`: `ready_pair` writes a `.sha256` sidecar → at start, no `Ready`, both files deleted.
  - `ready_pair` and other tests that seed a kept installer use `.checked`.
- [ ] **Step 2: Run and see them fail**
- [ ] **Step 3: Implement**: in `find()`, after the sums: `client.text(&release.signature, SIG_CAP)`; `Missing` → `NotReady`; `verify_sums(sums.as_bytes(), &sig, &deps.release_keys)` error → `Err(UpdateError::Signature)` (log the `SignatureError` at debug). The `Signature` failure is scheduled like `Checksum`. `sidecar()` uses `.checked`; `tidy()` deletes `.sha256` files and their installers.
- [ ] **Step 4: Run** the whole suite and clippy → pass
- [ ] **Step 5: Commit** `feat(update): install only releases with a valid signature`

### Task 3: Release workflow, signing script, docs

**Files:**
- Modify: `.github/workflows/release.yml` (checksums job: `gh release download … --pattern '*'` then `rm -f files/*.sig files/SHA256SUMS.txt`; before uploading, `gh release delete-asset "$TAG" SHA256SUMS.txt.sig --yes || true`)
- Create: `packaging/signing/sign-release.ps1`
- Create: `docs/signing.md`
- Modify: `docs/PRIVACY.md` (the `.sig` download; rewrite "What the checksum proves"), `README.md` (update paragraph, how to verify by hand), `CHANGELOG.md` (`[Unreleased]` → Security entry), `docs/testing/0.6.1-manual-check.md`

**Interfaces:**
- Script: `sign-release.ps1 -Tag <vX.Y.Z> -Key <path> [-Built <folder>]`; `-Built` defaults to `$HOME\.aria-build\installer-<X.Y.Z>`.

- [ ] **Step 1: Write the script** with `Set-StrictMode -Version Latest` and `$ErrorActionPreference = 'Stop'`. It:
  1. Checks that `ssh -V` reports OpenSSH 8.0 or newer.
  2. Downloads `SHA256SUMS.txt` into a new temp folder with `gh release download`.
  3. For every file in `-Built`, compares `Get-FileHash -Algorithm SHA256` with its line in the sums; any mismatch or missing line stops the script.
  4. Prints the sums.
  5. Runs `ssh-keygen -Y sign -f $Key -n aria-release SHA256SUMS.txt`.
  6. Runs `ssh-keygen -Y verify -f packaging/signing/allowed_signers -I aria-release -n aria-release -s SHA256SUMS.txt.sig` with the sums as input.
  7. Runs `gh release upload $Tag SHA256SUMS.txt.sig --clobber`.
  8. Deletes the temp folder.
- [ ] **Step 2: Check the script** with a throwaway key (no passphrase) and a temporary allowed-signers file passed through a hidden `-AllowedSigners` parameter. Use `-WhatIf`-style `-NoUpload` so nothing is uploaded. Expected: it signs and verifies, and refuses when one byte of a built file is changed.
- [ ] **Step 3: Write `docs/signing.md`.** Sections: Making the keys (Task 0 steps), Signing a release, Checking a release by hand (`ssh-keygen -Y verify …` with `allowed_signers`), If a key is lost (release with the backup key, then replace the lost key in `allowed_signers`), What is and is not protected. Update PRIVACY, README and CHANGELOG to match the spec.
- [ ] **Step 4: Commit** `ci: signing script, workflow drops stale signatures; docs`

### Task 4 (needs Task 0): real keys, release 0.6.1

**Files:**
- Modify: `packaging/signing/allowed_signers` (two lines, `aria-release namespaces="aria-release" ssh-ed25519 …`)
- Modify: `crates/aria-update/src/signature.rs`
- Modify: `Cargo.toml` (version `0.6.1`), `README.md`, `CHANGELOG.md` (`[0.6.1]`)

- [ ] **Step 1: Failing test** `the_release_keys_are_there`: `release_keys().len() >= 2`, all distinct, and none equal to the fixture `test_key.pub` key. It fails while the file has only its header.
- [ ] **Step 2: Add the owner's two public lines**; the test passes. Then run the whole suite and clippy.
- [ ] **Step 3: Final review.** A fresh Opus reviewer reads the diff from c5525d2 to HEAD, with this plan's Review Focus. Fix Critical and Important findings, each with a test that fails first.
- [ ] **Step 4: Release v0.6.1** with the usual recipe and wait for `release.yml`.
- [ ] **Step 5: The owner runs** `packaging\signing\sign-release.ps1 -Tag v0.6.1 -Key <primary>`.
- [ ] **Step 6: Claude verifies.** Download `SHA256SUMS.txt.sig` and confirm `ssh-keygen -Y verify` passes against the repo's `allowed_signers`. Update memory.

The first self-update that checks a signature is 0.6.1 → 0.6.2. 0.6.0 updates to 0.6.1 the old way.
