<#
.SYNOPSIS
Signs a release's SHA256SUMS.txt with your Aria release key and attaches SHA256SUMS.txt.sig.

.DESCRIPTION
Run this yourself after the release workflow has attached SHA256SUMS.txt. It:
  1. downloads SHA256SUMS.txt of the release;
  2. checks every file of your local Windows build (-Built) against it, and stops on any
     difference;
  3. shows the whole file;
  4. signs it with ssh-keygen, which asks for your key's passphrase;
  5. checks the signature against packaging/signing/allowed_signers;
  6. attaches SHA256SUMS.txt.sig to the release.
Nothing else is changed, and your key never leaves your computer. See docs/signing.md.

.EXAMPLE
.\packaging\signing\sign-release.ps1 -Tag v0.6.1 -Key E:\keys\aria-release-primary
#>
[CmdletBinding()]
param(
    # The release's tag, for example v0.6.1.
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^v\d+\.\d+\.\d+$')]
    [string]$Tag,

    # Your private key file (not the .pub).
    [Parameter(Mandatory = $true)]
    [string]$Key,

    # The folder with the Windows files Claude built. Defaults to ~\.aria-build\installer-<version>.
    [string]$Built,

    # For testing the script: the key list to check against, a local SHA256SUMS.txt to sign
    # instead of the release's, and no upload.
    [string]$AllowedSigners = (Join-Path $PSScriptRoot 'allowed_signers'),
    [string]$SumsFile,
    [switch]$NoUpload,
    [string]$Repo = 'Hixenov/Aria'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Namespace = 'aria-release'
$Version = $Tag.Substring(1)
if (-not $Built) {
    $Built = Join-Path $HOME ".aria-build\installer-$Version"
}

function Stop-Signing([string]$Why) {
    Write-Host "Not signed: $Why" -ForegroundColor Red
    exit 1
}

# Runs a program with its standard input from a file, the bytes as they are; returns its exit code.
function Invoke-WithInput([string]$Program, [string[]]$Arguments, [string]$InputFile) {
    $quoted = $Arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }
    $process = Start-Process -FilePath $Program -ArgumentList $quoted -RedirectStandardInput $InputFile `
        -NoNewWindow -Wait -PassThru
    return $process.ExitCode
}

# ssh-keygen 8.0 or newer: -Y sign arrived in OpenSSH 8.0. Windows' own OpenSSH first.
$keygen = Join-Path $env:WINDIR 'System32\OpenSSH\ssh-keygen.exe'
if (-not (Test-Path $keygen)) {
    $found = Get-Command ssh-keygen -ErrorAction SilentlyContinue
    if (-not $found) { Stop-Signing 'ssh-keygen was not found (Windows OpenSSH or Git for Windows).' }
    $keygen = $found.Source
}
$ssh = Join-Path (Split-Path $keygen) 'ssh.exe'
if (Test-Path $ssh) {
    $banner = cmd /c "`"$ssh`" -V 2>&1"
    if ("$banner" -match 'OpenSSH_for_Windows_(\d+)\.(\d+)|OpenSSH_(\d+)\.(\d+)') {
        $major = [int]$(if ($Matches[1]) { $Matches[1] } else { $Matches[3] })
        if ($major -lt 8) { Stop-Signing "ssh-keygen is too old ($banner); OpenSSH 8.0 or newer is needed." }
    }
}

if (-not (Test-Path $Key -PathType Leaf)) { Stop-Signing "there is no key file at $Key." }
if ($Key.EndsWith('.pub')) { Stop-Signing 'that is the public key; give the private key file (without .pub).' }
if (-not (Test-Path $AllowedSigners -PathType Leaf)) { Stop-Signing "there is no key list at $AllowedSigners." }
if (-not (Test-Path $Built -PathType Container)) { Stop-Signing "there is no local build at $Built." }

$work = Join-Path ([System.IO.Path]::GetTempPath()) ("aria-sign-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $sums = Join-Path $work 'SHA256SUMS.txt'
    if ($SumsFile) {
        Copy-Item -LiteralPath $SumsFile -Destination $sums
    } else {
        & gh release download $Tag --repo $Repo --pattern 'SHA256SUMS.txt' --dir $work
        if ($LASTEXITCODE -ne 0) { Stop-Signing "SHA256SUMS.txt of $Tag could not be downloaded." }
    }

    # name -> hash, from the sha256sum listing.
    $listed = @{}
    foreach ($line in [System.IO.File]::ReadAllLines($sums)) {
        if ($line -match '^([0-9a-f]{64}) [ *](.+)$') { $listed[$Matches[2]] = $Matches[1] }
    }

    $builtFiles = @(Get-ChildItem -LiteralPath $Built -File)
    if ($builtFiles.Count -eq 0) { Stop-Signing "the local build at $Built is empty." }
    foreach ($file in $builtFiles) {
        $mine = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        if (-not $listed.ContainsKey($file.Name)) { Stop-Signing "$($file.Name) is not in the release's checksums." }
        if ($listed[$file.Name] -ne $mine) {
            Stop-Signing "$($file.Name) on GitHub is not the file that was built here."
        }
        Write-Host "OK  $($file.Name) matches the local build"
    }
    if (-not $listed.ContainsKey("Aria-$Version-setup.exe")) {
        Stop-Signing "the checksums have no Aria-$Version-setup.exe."
    }

    Write-Host ''
    Write-Host "SHA256SUMS.txt of $Tag, to be signed:"
    Get-Content -LiteralPath $sums | ForEach-Object { Write-Host "  $_" }
    Write-Host ''

    # ssh-keygen asks for the passphrase itself.
    & $keygen -Y sign -f $Key -n $Namespace $sums
    if ($LASTEXITCODE -ne 0) { Stop-Signing 'ssh-keygen did not sign.' }
    $sig = "$sums.sig"

    $code = Invoke-WithInput $keygen @('-Y', 'verify', '-f', $AllowedSigners, '-I', $Namespace, '-n', $Namespace, '-s', $sig) $sums
    if ($code -ne 0) { Stop-Signing 'the signature does not check against allowed_signers (is this one of Aria''s keys?).' }

    if ($NoUpload) {
        Copy-Item -LiteralPath $sig -Destination (Join-Path (Get-Location) 'SHA256SUMS.txt.sig')
        Write-Host 'Signed and checked; not uploaded (-NoUpload). SHA256SUMS.txt.sig is in this folder.' -ForegroundColor Green
    } else {
        & gh release upload $Tag $sig --repo $Repo --clobber
        if ($LASTEXITCODE -ne 0) { Stop-Signing 'the signature could not be attached to the release.' }
        Write-Host "Signed: SHA256SUMS.txt.sig is attached to $Tag." -ForegroundColor Green
    }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
