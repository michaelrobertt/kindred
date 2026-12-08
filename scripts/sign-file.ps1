#Requires -Version 5.1
<#
.SYNOPSIS
    Signs one Windows binary with Authenticode (SHA-256 + RFC 3161 timestamp).
.DESCRIPTION
    Used by build-release.ps1 -Sign, both directly (CLI) and as the Tauri
    bundle.windows.signCommand (desktop exe, NSIS installer and uninstaller).

    Certificate source, first match wins:
      1. KINDRED_SIGN_CERT_THUMBPRINT  SHA-1 thumbprint of a certificate in the
                                       CurrentUser\My or LocalMachine\My store.
                                       Works with hardware tokens and cloud HSM
                                       clients that expose the key to the store.
      2. KINDRED_SIGN_PFX_PATH         Path to a .pfx file, with the password in
                                       KINDRED_SIGN_PFX_PASSWORD. Since June 2023
                                       public CAs no longer issue exportable code
                                       signing keys, so this is mainly for test
                                       certificates.

    KINDRED_SIGN_TIMESTAMP_URL overrides the RFC 3161 server
    (default http://timestamp.digicert.com).

    The script fails closed: no certificate configured, signtool missing, a
    failed signature or a failed verification all stop the build.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Path
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "File to sign was not found: $Path" }
$Path = (Resolve-Path -LiteralPath $Path).Path

function Get-SignTool {
    $onPath = Get-Command -Name "signtool.exe" -ErrorAction SilentlyContinue
    if ($null -ne $onPath) { return $onPath.Source }
    $kits = Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Windows Kits\10\bin"
    if (Test-Path -LiteralPath $kits -PathType Container) {
        $found = Get-ChildItem -LiteralPath $kits -Directory |
            Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
            Sort-Object { [version]$_.Name } -Descending |
            ForEach-Object { Join-Path $_.FullName "x64\signtool.exe" } |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } |
            Select-Object -First 1
        if ($null -ne $found) { return $found }
    }
    throw "signtool.exe was not found. Install the Windows SDK signing tools."
}

$signtool = Get-SignTool
$timestampUrl = if ([string]::IsNullOrWhiteSpace($env:KINDRED_SIGN_TIMESTAMP_URL)) { "http://timestamp.digicert.com" } else { $env:KINDRED_SIGN_TIMESTAMP_URL }
$signArgs = @("sign", "/fd", "SHA256", "/tr", $timestampUrl, "/td", "SHA256", "/d", "KINDRED")

if (-not [string]::IsNullOrWhiteSpace($env:KINDRED_SIGN_CERT_THUMBPRINT)) {
    $thumbprint = ($env:KINDRED_SIGN_CERT_THUMBPRINT -replace '\s', '').ToUpperInvariant()
    if ($thumbprint -notmatch '^[0-9A-F]{40}$') { throw "KINDRED_SIGN_CERT_THUMBPRINT must be a 40-character SHA-1 thumbprint." }
    $signArgs += @("/sha1", $thumbprint)
} elseif (-not [string]::IsNullOrWhiteSpace($env:KINDRED_SIGN_PFX_PATH)) {
    if (-not (Test-Path -LiteralPath $env:KINDRED_SIGN_PFX_PATH -PathType Leaf)) { throw "KINDRED_SIGN_PFX_PATH does not point to a file." }
    $signArgs += @("/f", $env:KINDRED_SIGN_PFX_PATH)
    if (-not [string]::IsNullOrEmpty($env:KINDRED_SIGN_PFX_PASSWORD)) { $signArgs += @("/p", $env:KINDRED_SIGN_PFX_PASSWORD) }
} else {
    throw "No signing certificate configured. Set KINDRED_SIGN_CERT_THUMBPRINT or KINDRED_SIGN_PFX_PATH."
}

# Never echo the argument list: it can contain the PFX password.
Write-Host ("Signing {0}" -f [System.IO.Path]::GetFileName($Path))
$signed = $false
for ($attempt = 1; $attempt -le 3 -and -not $signed; $attempt++) {
    & $signtool @signArgs $Path | Out-Null
    if ($LASTEXITCODE -eq 0) { $signed = $true } else {
        Write-Warning "signtool sign failed (attempt $attempt of 3; timestamp servers fail transiently)."
        Start-Sleep -Seconds (5 * $attempt)
    }
}
if (-not $signed) { throw "signtool could not sign $Path" }

& $signtool verify /pa /q $Path | Out-Null
if ($LASTEXITCODE -ne 0) { throw "Signature verification failed for $Path" }
$signature = Get-AuthenticodeSignature -LiteralPath $Path
if ($signature.Status -ne "Valid" -or $null -eq $signature.TimeStamperCertificate) {
    throw ("Signature on {0} is {1} or has no timestamp" -f $Path, $signature.Status)
}
Write-Host ("  signed by {0}" -f $signature.SignerCertificate.Subject)
