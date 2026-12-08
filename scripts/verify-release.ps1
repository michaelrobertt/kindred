#Requires -Version 5.1
<#
.SYNOPSIS
    Verifies the KINDRED release artifacts in a dist directory.
.DESCRIPTION
    Checks that the portable zip has exactly the expected root files, that
    both executables are x64 PE files, that SHA256SUMS.txt lists only the
    artifacts present in the directory and that every hash matches.
    -RequireSignature also requires a valid, timestamped Authenticode
    signature on the installer and on both executables in the portable zip.
#>
[CmdletBinding()]
param(
    [string]$DistPath = "",
    [switch]$RequireInstaller,
    [switch]$RequireSignature
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
if ([string]::IsNullOrWhiteSpace($DistPath)) {
    $dist = Join-Path $root "dist"
} elseif ([System.IO.Path]::IsPathRooted($DistPath)) {
    $dist = $DistPath
} else {
    $dist = Join-Path $root $DistPath
}
if (-not (Test-Path -LiteralPath $dist -PathType Container)) {
    throw "Distribution directory was not found: $dist"
}
$dist = (Resolve-Path -LiteralPath $dist).Path

$cargoTomlPath = Join-Path $root "Cargo.toml"
$cargoToml = Get-Content -LiteralPath $cargoTomlPath -Raw
$packageSection = [regex]::Match($cargoToml, '(?ms)^\[package\][ \t]*\r?\n(?<body>.*?)(?=^\[|\z)')
if (-not $packageSection.Success) { throw "Could not find the [package] section in Cargo.toml" }
$versionMatch = [regex]::Match($packageSection.Groups["body"].Value, '(?m)^version[ \t]*=[ \t]*"([^"]+)"')
if (-not $versionMatch.Success) { throw "Could not read the package version from Cargo.toml" }
$Version = $versionMatch.Groups[1].Value

$portableName = "KINDRED-$Version-portable.zip"
$setupName = "KINDRED-Setup-$Version.exe"
$portablePath = Join-Path $dist $portableName
$setupPath = Join-Path $dist $setupName
$checksumPath = Join-Path $dist "SHA256SUMS.txt"

if (-not (Test-Path -LiteralPath $portablePath -PathType Leaf)) {
    throw "Portable package was not found: $portablePath"
}
if ((Get-Item -LiteralPath $portablePath).Length -le 0) {
    throw "Portable package is empty: $portablePath"
}

$setupExists = Test-Path -LiteralPath $setupPath -PathType Leaf
function Assert-TimestampedSignature {
    param([Parameter(Mandatory = $true)][string]$File, [Parameter(Mandatory = $true)][string]$Label)
    $signature = Get-AuthenticodeSignature -LiteralPath $File
    if ($signature.Status -ne "Valid") { throw ("{0} is not validly signed ({1})" -f $Label, $signature.Status) }
    if ($null -eq $signature.TimeStamperCertificate) { throw "$Label is signed without a timestamp; it would stop validating when the certificate expires." }
    Write-Host ("  SIGNED  {0}  ({1})" -f $Label, $signature.SignerCertificate.Subject)
}

if ($RequireInstaller -and -not $setupExists) {
    throw "Installer was required but was not found: $setupPath"
}
if ($setupExists -and (Get-Item -LiteralPath $setupPath).Length -le 0) {
    throw "Installer is empty: $setupPath"
}

$staleSetups = @(Get-ChildItem -LiteralPath $dist -Filter "KINDRED-Setup-*.exe" -File | Where-Object { $_.Name -ne $setupName })
if ($staleSetups.Count -gt 0) {
    throw ("Unexpected installer(s) in dist: " + (($staleSetups | ForEach-Object { $_.Name }) -join ", "))
}
$stalePortables = @(Get-ChildItem -LiteralPath $dist -Filter "KINDRED-*-portable.zip" -File | Where-Object { $_.Name -ne $portableName })
if ($stalePortables.Count -gt 0) {
    throw ("Unexpected portable package(s) in dist: " + (($stalePortables | ForEach-Object { $_.Name }) -join ", "))
}

function Get-PeMachine {
    param([Parameter(Mandatory = $true)][System.IO.Stream]$Stream)
    if (-not $Stream.CanSeek) { throw "PE stream must be seekable" }
    $reader = [System.IO.BinaryReader]::new($Stream, [System.Text.Encoding]::ASCII, $true)
    $Stream.Position = 0
    if ($reader.ReadUInt16() -ne 0x5A4D) { return 0 }
    $Stream.Position = 0x3C
    $peOffset = $reader.ReadInt32()
    if ($peOffset -lt 0 -or $peOffset -gt ($Stream.Length - 6)) { return 0 }
    $Stream.Position = $peOffset
    if ($reader.ReadUInt32() -ne 0x00004550) { return 0 }
    return [int]$reader.ReadUInt16()
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::OpenRead($portablePath)
try {
    $entries = @($archive.Entries)
    $expectedEntries = @("riftvault-desktop.exe", "riftvault.exe", "README.md", "LICENSE", "THIRD_PARTY_NOTICES.md")
    $entryMap = @{}
    foreach ($entry in $entries) {
        if ([string]::IsNullOrWhiteSpace($entry.Name)) {
            throw "The portable package contains a directory entry: $($entry.FullName)"
        }
        if ($entry.FullName -ne $entry.Name) {
            throw "The portable package must be flat; found: $($entry.FullName)"
        }
        if ($entry.Length -le 0) {
            throw "The portable package contains an empty file: $($entry.FullName)"
        }
        if ($entryMap.ContainsKey($entry.Name)) {
            throw "Duplicate entry in portable package: $($entry.Name)"
        }
        $entryMap[$entry.Name] = $entry
    }

    foreach ($expectedName in $expectedEntries) {
        if (-not $entryMap.ContainsKey($expectedName)) {
            throw "Missing file in portable package: $expectedName"
        }
    }
    if ($entryMap.Count -ne $expectedEntries.Count) {
        $found = ($entryMap.Keys | Sort-Object) -join ", "
        throw "Unexpected file(s) in portable package: $found"
    }

    foreach ($exeName in @("riftvault-desktop.exe", "riftvault.exe")) {
        $entryStream = $entryMap[$exeName].Open()
        $memory = New-Object System.IO.MemoryStream
        try {
            $entryStream.CopyTo($memory)
            $memory.Position = 0
            $machine = Get-PeMachine -Stream $memory
        } finally {
            $entryStream.Dispose()
            $memory.Dispose()
        }
        if ($machine -ne 0x8664) {
            throw ("{0} is not an x64 PE file (machine 0x{1:X4})" -f $exeName, $machine)
        }
        if ($RequireSignature) {
            $tempExe = Join-Path ([System.IO.Path]::GetTempPath()) ("kindred-verify-" + [guid]::NewGuid().ToString("N") + "-" + $exeName)
            try {
                [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entryMap[$exeName], $tempExe, $true)
                Assert-TimestampedSignature -File $tempExe -Label "$portableName!$exeName"
            } finally {
                if (Test-Path -LiteralPath $tempExe) { Remove-Item -LiteralPath $tempExe -Force }
            }
        }
    }

    $licenseStream = $entryMap["LICENSE"].Open()
    $licenseReader = New-Object System.IO.StreamReader($licenseStream)
    try {
        $licenseText = $licenseReader.ReadToEnd()
    } finally {
        $licenseReader.Dispose()
    }
    if ($licenseText -notmatch "MIT License") {
        throw "LICENSE in the portable package does not contain the MIT License text"
    }
} finally {
    $archive.Dispose()
}

if ($RequireSignature -and $setupExists) {
    Assert-TimestampedSignature -File $setupPath -Label $setupName
}

if (-not (Test-Path -LiteralPath $checksumPath -PathType Leaf)) {
    throw "Checksum file was not found: $checksumPath"
}

$artifactNames = @($portableName)
if ($setupExists) { $artifactNames += $setupName }
$listedNames = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
$sumLines = @(Get-Content -LiteralPath $checksumPath)
if ($sumLines.Count -eq 0) { throw "Checksum file is empty: $checksumPath" }

foreach ($line in $sumLines) {
    if ([string]::IsNullOrWhiteSpace($line)) { throw "Checksum file contains a blank line" }
    $match = [regex]::Match($line, '^([0-9A-Fa-f]{64}) [ *](.+)$')
    if (-not $match.Success) {
        throw "Malformed checksum line: $line"
    }
    $expectedHash = $match.Groups[1].Value.ToLowerInvariant()
    $fileName = $match.Groups[2].Value
    if ($fileName -eq "." -or $fileName -eq ".." -or $fileName -ne [System.IO.Path]::GetFileName($fileName)) {
        throw "Checksum entries must be bare file names: $fileName"
    }
    if (-not $listedNames.Add($fileName)) {
        throw "Duplicate checksum entry: $fileName"
    }
    $artifactPath = Join-Path $dist $fileName
    if (-not (Test-Path -LiteralPath $artifactPath -PathType Leaf)) {
        throw "Checksum lists a file that is not present: $fileName"
    }
    $actualHash = (Get-FileHash -LiteralPath $artifactPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -ne $expectedHash) {
        throw "SHA256 mismatch for ${fileName}: expected $expectedHash, got $actualHash"
    }
    Write-Host ("  OK  {0}  {1}" -f $actualHash, $fileName)
}

foreach ($artifactName in $artifactNames) {
    if (-not $listedNames.Contains($artifactName)) {
        throw "SHA256SUMS.txt does not list $artifactName"
    }
}
if ($listedNames.Count -ne $artifactNames.Count) {
    throw "SHA256SUMS.txt lists unexpected artifacts: $(($listedNames | Sort-Object) -join ', ')"
}

Write-Host ""
Write-Host "Release verification passed."
Write-Host "  Version:   $Version"
Write-Host "  Portable:  $portablePath"
if ($setupExists) {
    Write-Host "  Installer: $setupPath (NSIS; installed binaries are x64)"
} else {
    Write-Warning "Installer is absent; portable package and checksums were verified."
}
Write-Host "  Checksums: $checksumPath"
