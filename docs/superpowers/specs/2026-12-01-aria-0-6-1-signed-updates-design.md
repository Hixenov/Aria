# Aria 0.6.1: signed updates (design)

Status: approved approach (2026-12-01: "Yes, plan signing", then "I sign (passphrase)").

## Why

The installed Windows Aria updates itself: it downloads `Aria-<version>-setup.exe` and checks it
against `SHA256SUMS.txt` from the same GitHub release. Someone who gets upload access to the
releases (a stolen GitHub token, a hijacked Actions step) can replace both files, and every
installed Aria would install their file at the next "Restart to update". The 0.6.0 security
audit left this open (#5/#6) because the fix needs a key that only the owner holds.

Success: an Aria that has the change installs an update only if `SHA256SUMS.txt` carries a valid
signature from a key that never touches GitHub or this computer's disk in plain form.

## Goals

- `SHA256SUMS.txt` of each release is signed with an Ed25519 key that the owner keeps offline,
  protected by a passphrase. The signature is `SHA256SUMS.txt.sig`, attached to the release.
- Aria checks that signature before it downloads the installer; the installer is kept only if
  it matches the hash in the signed sums, and that hash is checked again at "Restart to update".
  No valid signature, no self-install.
- A second (backup) key, stored elsewhere, is trusted too, so a lost key does not end updates.
- Anyone can check a release by hand with the stock `ssh-keygen`.

## Non-goals

- Windows Authenticode signing of the installer and `aria.exe` (needs a paid certificate).
- macOS notarization, Linux package signing. Their files are covered by the signed checksums
  for checking by hand, but those builds do not update themselves.
- Protecting Aria 0.6.0 and older: they keep trusting the unsigned checksums. Only an update
  from 0.6.1 (or later) to a newer version is protected.
- Hiding new releases (an attacker who can stop Aria from seeing updates). Out of scope.

## Anti-goals

- Claude never holds, reads or types the private key or its passphrase. The owner runs the
  signing command and types the passphrase in their own terminal.
- No new downloaded crates. Verification uses `ring` 0.17.14 (already in the tree through
  rustls), `sha2` and `base64` (already workspace dependencies).
- A release without a signature must not look broken or lose anything: it is downloadable from
  its page at once, and Aria just waits ("still being published") until it is signed.

## Approaches considered

1. **OpenSSH signatures (`ssh-keygen -Y sign`), picked.** `ssh-keygen` ships with Windows 11,
   macOS, Linux and Git for Windows; nothing to install. Keys are ordinary Ed25519 keys with a
   passphrase. The format (SSHSIG) is small and documented in OpenSSH's `PROTOCOL.sshsig`; users
   can verify with `ssh-keygen -Y verify`.
2. **minisign.** The usual tool for this (Tauri uses it), but the owner would have to install it,
   and its default (prehashed) mode needs BLAKE2b, which is not in the tree.
3. **A key made and used by a small Rust tool in the repo.** Full control, but we would be
   inventing key storage and passphrase handling. Rejected.

Who signs: **the owner, with a passphrase** (their choice). The other option, a key without a
passphrase on this computer so that Claude signs, was rejected because it protects only against
a GitHub-side compromise.

## How it works

### Keys

- The owner makes two keys with `ssh-keygen -t ed25519 -C aria-release -f <file>`, each with
  its own passphrase: a primary one (e.g. on a USB stick or in a password manager) and a backup
  stored somewhere else. The private files never go into the repo, GitHub, or this computer's
  Aria folders.
- The public halves go into `packaging/signing/allowed_signers`, in OpenSSH's allowed-signers
  format, one line per key:
  `aria-release namespaces="aria-release" ssh-ed25519 AAAA… aria-release-primary`.
  Aria embeds this file with `include_str!` and reads the keys from it. The same file is what
  users pass to `ssh-keygen -Y verify`.
- Changing keys = changing that file and releasing; the old Aria trusts only its own list, so a
  new key must be signed into a release by an old key first (sign with a key the running
  versions trust; the next version may trust a different set).

### Signature format (SSHSIG, as `ssh-keygen -Y sign` writes it)

- Armored between `-----BEGIN SSH SIGNATURE-----` and `-----END SSH SIGNATURE-----`, base64.
- Blob: `"SSHSIG"`, uint32 version = 1, string public key (string `"ssh-ed25519"`, string 32
  bytes), string namespace, string reserved, string hash algorithm, string signature (string
  `"ssh-ed25519"`, string 64 bytes). Strings are uint32 big-endian length + bytes.
- Signed data: `"SSHSIG"` ‖ string namespace ‖ string reserved ‖ string hash algorithm ‖
  string H(message). Verified with Ed25519.
- Aria accepts only: version 1, key type `ssh-ed25519`, namespace `aria-release`, hash `sha512`
  (the `ssh-keygen` default), a public key that is one of the embedded keys, nothing left over
  after the blob. Anything else is a bad signature.
- Size limit for the `.sig` file: 4 KiB.

### Release flow

1. As now: Claude builds and uploads the Windows installer and `aria.exe`; `release.yml` builds
   macOS and Linux and writes `SHA256SUMS.txt`.
2. `release.yml` changes: the checksums job ignores `*.sig` files when hashing and deletes any
   `SHA256SUMS.txt.sig` before uploading new checksums, so a re-run leaves the release unsigned
   (Aria waits) instead of wrongly signed (Aria refuses).
3. Claude checks the Windows lines against its own build (as now) and gives the owner one
   command.
4. The owner runs `packaging/signing/sign-release.ps1 -Tag vX.Y.Z -Key <path to private key>`.
   The script downloads `SHA256SUMS.txt`, recomputes the hashes of the local Windows build
   (`-Built`, default `$HOME\.aria-build\installer-X.Y.Z`) and stops if a Windows line
   differs, prints the file, runs `ssh-keygen -Y sign -f <key> -n aria-release` (which asks for
   the passphrase), verifies the result with `ssh-keygen -Y verify` against the repo's
   `allowed_signers`, and uploads `SHA256SUMS.txt.sig` with `gh release upload`.
5. Claude downloads the `.sig` and runs the same `ssh-keygen -Y verify` to confirm.

The macOS and Linux lines are vouched for as CI built them; the script prints them but has no
local copy to compare.

### In Aria (`aria-update`, `aria-core::update_service`)

- `Release` gets a third asset, `signature`: `SHA256SUMS.txt.sig`.
- `find()` reads the sums (as now), then the signature. A missing signature (404) is
  `NotReady`, retried an hour later, as a missing `SHA256SUMS.txt` is today. A signature that is
  there but does not verify is a new `UpdateError::Signature`: `Failed`, the next automatic try
  a day later (as `Checksum` today), no download. Only after it verifies is the installer's
  hash taken from the sums and the download started.
- The sidecar written beside a kept installer changes from `<installer>.sha256` to
  `<installer>.checked` (same content: the hash). At start, `.sha256` sidecars are deleted along
  with their installer, so an installer downloaded by an older, unsigned-checking Aria is never
  offered.
- UI: `update-reason-signature` in en, ru and hy, e.g. "the update's signature is not valid".
- PRIVACY.md: the signature file is one more download from the same place; "What the checksum
  proves" is rewritten for the signature. README's update paragraph and the new
  `docs/signing.md` (making keys, signing a release, checking a release by hand, losing a key)
  are updated.

## Decided calls (Claude's, open to change)

- Namespace `aria-release`; hash `sha512` only.
- `.sig` cap 4 KiB; bad signature waits a day; missing signature waits an hour.
- Allowed-signers file at `packaging/signing/allowed_signers`, embedded at build time.
- A unit test asserts at least two keys are embedded, so a release cannot go out with an empty
  list (which would stop every update). It fails until the owner's public keys are committed.
- Tests make their own Ed25519 keys with `ring` (fixed seeds) and their own SSHSIG blobs; one
  fixture made by the real `ssh-keygen` with a throwaway test key proves the format matches.
- Version 0.6.1.

## Answers to the builder check (2026-12-01)

- **The owner's keys do not exist yet.** Code is built and tested against test keys; the owner
  makes the keys while that happens (steps in `docs/signing.md`). The key-count test goes in with
  the real keys, in the last task, before 0.6.1 is tagged. That test also refuses the throwaway
  fixture key, so a list holding it cannot ship.
- **Tell-only Arias** (portable, loose `aria.exe`, macOS, Linux) are unchanged: they return
  "Available" before reading any checksums today, and the signature is read after that point.
  They never download, so there is nothing to protect.
- **At "Restart to update"** only the hash is checked again, as today. The signature was checked
  before the download, and the installer was kept only because it matched the signed hash. The
  `.checked` sidecar name marks an installer kept by a signature-checking Aria.
- **A release changed after signing** (installer uploaded again, checksums re-run): the
  checksums job deletes the old `.sig`, so Aria waits; the owner signs again. The script compares
  the Windows lines with the local build, which is enough: an installer on GitHub that differs
  from the signed hash fails Aria's checksum check.
- **`ssh-keygen`:** the script uses the first `ssh-keygen` on PATH and stops if `ssh -V` reports
  an OpenSSH older than 8.0 (`-Y sign` arrived in 8.0). This computer's is 10.6.
- **A release never signed** keeps waiting, one small request an hour, as a release without
  checksums does today. No cap.

## Left to the builder

Module layout inside `aria-update`, error variants inside the signature parser, wording of the
docs and strings, the PowerShell script's structure.
