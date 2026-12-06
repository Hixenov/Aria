# Signed releases

Since 0.6.1, the installed Windows Aria installs an update itself only if the release's
`SHA256SUMS.txt` is signed by one of the keys in
[`packaging/signing/allowed_signers`](../packaging/signing/allowed_signers), which is built into
Aria. The signature is `SHA256SUMS.txt.sig`, an ordinary OpenSSH signature
(`ssh-keygen -Y sign`, Ed25519, SHA-512, namespace `aria-release`).

The private keys belong to the project's owner and are kept offline, each with its own
passphrase. They never go to GitHub, into this repository, or into a build.

## What it protects, and what it does not

- Someone who gets upload access to the GitHub releases (a stolen token, a broken Actions step)
  can no longer make installed copies of Aria install their file: they cannot sign the
  checksums, and Aria checks the installer against the signed checksums. Aria reads the signed
  checksums strictly and takes them only if they list exactly one installer, the one of the
  release it is looking at, so a signed file cannot be reused for another release.
- This holds as long as the owner signs only what they checked: `sign-release.ps1` refuses
  checksums that list anything but the release's five files, and Windows files that differ from
  the local build.
- The macOS and Linux files are signed as the release workflow built them: the owner has no
  build of their own to compare them with. Their signature shows they have not changed since
  the release was signed, not that the workflow's build was untouched.
- A release that is not signed yet can be downloaded from its page at once; Aria shows "still
  being published" and asks again an hour later until it is signed. A signature that is there but
  wrong is refused, nothing is downloaded, and Aria asks again the next day.
- Aria 0.6.0 and older do not check signatures. The first protected update is from 0.6.1 to a
  later version.
- Portable copies, the loose `aria.exe`, macOS and Linux never install updates themselves; for
  them the signature is for checking by hand.
- The Windows installer and `aria.exe` have no Authenticode signature, so Windows SmartScreen may
  still warn about them.
- Someone who could hide new releases from Aria, or make an older signed release the latest,
  could keep it on an old (but genuine) version.

## Checking a release by hand

With OpenSSH 8.0 or newer (Windows 10/11, macOS, Linux, Git for Windows), in a folder with the
release's `SHA256SUMS.txt`, `SHA256SUMS.txt.sig` and the files you downloaded:

```
ssh-keygen -Y verify -f allowed_signers -I aria-release -n aria-release -s SHA256SUMS.txt.sig < SHA256SUMS.txt
sha256sum -c --ignore-missing SHA256SUMS.txt
```

`allowed_signers` is the file from this repository. The first command must say
`Good "aria-release" signature`. On Windows PowerShell, `Get-FileHash <file>` gives the
checksum to compare instead of `sha256sum` (and `cmd /c "ssh-keygen ... < SHA256SUMS.txt"`
gives the file to `ssh-keygen` unchanged).

## For the owner

### Making the keys (once)

Make two keys, each with its own passphrase. Keep them in two different places (for example a
USB stick and a password manager's file storage), never in this repository or on GitHub:

```
ssh-keygen -t ed25519 -C aria-release-primary -f <safe place>\aria-release-primary
ssh-keygen -t ed25519 -C aria-release-backup -f <other safe place>\aria-release-backup
```

Each command makes the private key (the file without an extension) and its public half (`.pub`).
Only the two `.pub` files go into `packaging/signing/allowed_signers`, as lines like:

```
aria-release namespaces="aria-release" ssh-ed25519 AAAA… aria-release-primary
```

### Signing a release

After the release workflow has attached `SHA256SUMS.txt`, with the key at hand:

```
.\packaging\signing\sign-release.ps1 -Tag vX.Y.Z -Key <path to aria-release-primary>
```

The script downloads `SHA256SUMS.txt` and checks that it lists exactly the release's five files
(installer, `aria.exe`, macOS `.dmg`, Linux `.deb` and archive), each once, as `sha256sum` writes them. It
checks the installer and `aria.exe` of the local Windows build (`~\.aria-build\installer-X.Y.Z`,
or `-Built <folder>`) against it, and stops on any difference. It uses Windows' own
`ssh-keygen`, else Git for Windows', else the one on PATH (or `-KeyGen <path>`). It
then shows the whole file, signs it (ssh-keygen asks for the passphrase), checks the signature
against `allowed_signers`, and attaches `SHA256SUMS.txt.sig` to the release. It needs `gh`
signed in to the repository.

If the release's checksums are written again (the workflow run again, a file replaced), the
workflow deletes the old signature, and the release must be signed again.

### If a key is lost or may be known to someone else

1. Sign the next releases with the other key; every Aria since 0.6.1 trusts both.
2. Make a new key, and in `allowed_signers` replace the lost key's line with the new one.
3. Release that change, signed with the key that is left. Copies that install it trust the new
   set; older copies keep trusting the old set until they update.

If both keys are lost, installed copies can no longer update themselves: they say "still being
published" for every new release, and the new version has to be installed by hand from the
release page.
