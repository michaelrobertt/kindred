#Requires -Version 5.1
<#
.SYNOPSIS
    Writes CycloneDX 1.5 SBOMs for the shipped KINDRED binaries.
.DESCRIPTION
    Produces, in the dist directory:
      KINDRED-<version>-desktop.cdx.json  riftvault-desktop.exe (Tauri shell,
                                          includes the riftvault core crate)
      KINDRED-<version>-cli.cdx.json      riftvault.exe (CLI)
    Both are resolved for x86_64-pc-windows-msvc from the committed
    Cargo.lock files, without build-only dependencies, so they list what is
    linked into the binaries. The npm lockfile only holds the Tauri CLI, a
    build tool that is not shipped, so it is not part of the SBOM.
    Requires cargo-cyclonedx (cargo install cargo-cyclonedx --locked).
#>
[CmdletBinding()]
param(
    [string]$DistPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
if ([string]::IsNullOrWhiteSpace($DistPath)) { $dist = Join-Path $root "dist" }
elseif ([System.IO.Path]::IsPathRooted($DistPath)) { $dist = $DistPath }
else { $dist = Join-Path $root $DistPath }
New-Item -ItemType Directory -Force -Path $dist | Out-Null
$dist = (Resolve-Path -LiteralPath $dist).Path

$cargoToml = Get-Content -LiteralPath (Join-Path $root "Cargo.toml") -Raw
$section = [regex]::Match($cargoToml, '(?ms)^\[package\][ \t]*\r?\n(?<body>.*?)(?=^\[|\z)')
$versionMatch = [regex]::Match($section.Groups["body"].Value, '(?m)^version[ \t]*=[ \t]*"([^"]+)"')
if (-not $versionMatch.Success) { throw "Could not read the package version from Cargo.toml" }
$Version = $versionMatch.Groups[1].Value

& cargo cyclonedx --version *> $null
if ($LASTEXITCODE -ne 0) { throw "cargo-cyclonedx is not installed. Run: cargo install cargo-cyclonedx --locked" }

$target = "x86_64-pc-windows-msvc"
$boms = @(
    @{ Manifest = (Join-Path $root "src-tauri\Cargo.toml"); Name = "KINDRED-$Version-desktop"; Expect = "riftvault-desktop" },
    @{ Manifest = (Join-Path $root "Cargo.toml"); Name = "KINDRED-$Version-cli"; Expect = "riftvault" }
)

foreach ($bom in $boms) {
    $manifestDir = Split-Path -Parent $bom.Manifest
    $tempName = "$($bom.Name).cdx"
    $produced = Join-Path $manifestDir "$tempName.json"
    if (Test-Path -LiteralPath $produced) { Remove-Item -LiteralPath $produced -Force }
    & cargo cyclonedx --manifest-path $bom.Manifest --format json --spec-version 1.5 --target $target --no-build-deps --override-filename $tempName -q
    if ($LASTEXITCODE -ne 0) { throw "cargo cyclonedx failed for $($bom.Manifest)" }
    if (-not (Test-Path -LiteralPath $produced -PathType Leaf)) { throw "SBOM was not produced: $produced" }

    $json = Get-Content -LiteralPath $produced -Raw | ConvertFrom-Json
    if ($json.bomFormat -ne "CycloneDX") { throw "Not a CycloneDX document: $produced" }
    if ($json.metadata.component.name -ne $bom.Expect) { throw "SBOM describes '$($json.metadata.component.name)', expected '$($bom.Expect)'" }
    if (@($json.components).Count -lt 10) { throw "SBOM for $($bom.Expect) lists too few components; refusing to publish it." }

    $destination = Join-Path $dist "$($bom.Name).cdx.json"
    Move-Item -LiteralPath $produced -Destination $destination -Force
    Write-Host ("  {0}  ({1} components)" -f $destination, @($json.components).Count)
}
