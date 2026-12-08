#Requires -Version 5.1
<#
.SYNOPSIS
    Rewrites dist/SHA256SUMS.txt for the release artifacts present.
.DESCRIPTION
    Same format as build-release.ps1 ("<sha256>  <file>", UTF-8 without BOM,
    one line per artifact). Used after artifacts are replaced by
    signed copies, so the checksums always describe the published bytes.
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
$dist = (Resolve-Path -LiteralPath $dist).Path

$artifacts = @(Get-ChildItem -LiteralPath $dist -File | Where-Object { $_.Name -like "KINDRED-*-portable.zip" -or $_.Name -like "KINDRED-Setup-*.exe" } | Sort-Object Name)
if ($artifacts.Count -eq 0) { throw "No release artifacts found in $dist" }
$lines = foreach ($artifact in $artifacts) {
    "{0}  {1}" -f (Get-FileHash -LiteralPath $artifact.FullName -Algorithm SHA256).Hash.ToLowerInvariant(), $artifact.Name
}
[System.IO.File]::WriteAllText((Join-Path $dist "SHA256SUMS.txt"), (($lines -join [Environment]::NewLine) + [Environment]::NewLine), [System.Text.UTF8Encoding]::new($false))
$lines | ForEach-Object { Write-Host "  $_" }
