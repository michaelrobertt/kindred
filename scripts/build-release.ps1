#Requires -Version 5.1
<#
.SYNOPSIS
    Builds KINDRED Windows x64 release artifacts (portable ZIP + NSIS installer).
.DESCRIPTION
    Runs quality gates, builds the CLI and the Tauri desktop app with NSIS,
    creates dist/KINDRED-<version>-portable.zip, copies the installer, writes
    SHA256SUMS.txt and verifies the result.
#>
[CmdletBinding()]
param(
    [string]$DistPath = "",
    [switch]$SkipTests,
    [switch]$SkipInstaller
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$rootFull = $root.TrimEnd([System.IO.Path]::DirectorySeparatorChar, [System.IO.Path]::AltDirectorySeparatorChar)

if ([string]::IsNullOrWhiteSpace($DistPath)) {
    $dist = [System.IO.Path]::GetFullPath((Join-Path $root "dist"))
} elseif ([System.IO.Path]::IsPathRooted($DistPath)) {
    $dist = [System.IO.Path]::GetFullPath($DistPath)
} else {
    $dist = [System.IO.Path]::GetFullPath((Join-Path $root $DistPath))
}
$dist = $dist.TrimEnd([System.IO.Path]::DirectorySeparatorChar, [System.IO.Path]::AltDirectorySeparatorChar)
if ($dist -eq $rootFull -or -not $dist.StartsWith($rootFull + [System.IO.Path]::DirectorySeparatorChar, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw "DistPath must be a directory inside the repository: $root"
}

$target = "x86_64-pc-windows-msvc"
$releaseDir = Join-Path $root (Join-Path "target" (Join-Path $target "release"))
$desktopReleaseDir = Join-Path $root (Join-Path "src-tauri" (Join-Path "target" (Join-Path $target "release")))
$bundleDir = Join-Path $desktopReleaseDir "bundle\nsis"
$stageDir = Join-Path $dist "stage"
$cargoTomlPath = Join-Path $root "Cargo.toml"

$cargoToml = Get-Content -LiteralPath $cargoTomlPath -Raw
$versionMatch = [regex]::Match($cargoToml, '(?m)^version[ \t]*=[ \t]*"([^"]+)"')
if (-not $versionMatch.Success) { throw "Could not read the package version from Cargo.toml" }
$Version = $versionMatch.Groups[1].Value
$portablePath = Join-Path $dist "KINDRED-$Version-portable.zip"
$setupPath = Join-Path $dist "KINDRED-Setup-$Version.exe"
$checksumPath = Join-Path $dist "SHA256SUMS.txt"

function Get-VcVarsPath {
    if (Get-Command -Name "cl.exe" -ErrorAction SilentlyContinue) { return $null }
    $candidates = @(
        (Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat"),
        (Join-Path ([Environment]::GetFolderPath("ProgramFiles")) "Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat"),
        (Join-Path ([Environment]::GetFolderPath("ProgramFiles")) "Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat")
    )
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
    }
    return $null
}

$vcvars = Get-VcVarsPath
if ($null -ne $vcvars) { Write-Host "Using MSVC environment: $vcvars" }

function Invoke-Cargo {
    param([Parameter(Mandatory = $true)][string[]]$CargoArguments)
    Write-Host ("> cargo " + ($CargoArguments -join " "))
    if ($null -eq $vcvars) {
        & cargo @CargoArguments
    } else {
        $quoted = $CargoArguments | ForEach-Object {
            if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ }
        }
        $batch = 'call "' + $vcvars + '" >nul && cargo ' + ($quoted -join " ")
        & cmd.exe /d /s /c $batch
    }
    if ($LASTEXITCODE -ne 0) { throw "cargo $($CargoArguments[0]) failed with exit code $LASTEXITCODE" }
}

if (Test-Path -LiteralPath $dist) { Remove-Item -LiteralPath $dist -Recurse -Force }
New-Item -ItemType Directory -Force -Path $dist, $stageDir | Out-Null

if (-not $SkipTests) {
    Write-Host "Running quality gates..."
    if (-not (Get-Command node -ErrorAction SilentlyContinue)) { throw "Node.js is required for the frontend syntax check." }
    & node --check (Join-Path $root "ui\app.js")
    if ($LASTEXITCODE -ne 0) { throw "node --check ui/app.js failed" }
    Invoke-Cargo @("fmt", "--all", "--", "--check")
    Invoke-Cargo @("clippy", "--workspace", "--all-targets", "--all-features", "--locked", "--", "-D", "warnings")
    Invoke-Cargo @("clippy", "--manifest-path", "src-tauri/Cargo.toml", "--all-targets", "--all-features", "--locked", "--", "-D", "warnings")
    Invoke-Cargo @("test", "--workspace", "--all-targets", "--all-features", "--locked")
    Invoke-Cargo @("test", "--manifest-path", "src-tauri/Cargo.toml", "--all-targets", "--all-features", "--locked")
} else {
    Write-Warning "Quality gates were skipped (-SkipTests). Do not use this for a release."
}

Write-Host ""
Write-Host "Building CLI..."
Invoke-Cargo @("build", "--release", "--locked", "--bin", "riftvault", "--target", $target)

Write-Host ""
Write-Host "Building KINDRED desktop and NSIS installer..."
$tauriArgs = @("tauri", "build", "--target", $target)
if ($SkipInstaller) { $tauriArgs += "--no-bundle" } else { $tauriArgs += @("--bundles", "nsis") }
if ($null -eq $vcvars) {
    & npx.cmd @tauriArgs
} else {
    $quotedTauriArgs = $tauriArgs | ForEach-Object {
        if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ }
    }
    $tauriBatch = 'call "' + $vcvars + '" >nul && npx.cmd ' + ($quotedTauriArgs -join " ")
    & cmd.exe /d /s /c $tauriBatch
}
if ($LASTEXITCODE -ne 0) { throw "tauri build failed with exit code $LASTEXITCODE" }

$guiExe = Join-Path $desktopReleaseDir "riftvault-desktop.exe"
$cliExe = Join-Path $releaseDir "riftvault.exe"
foreach ($binary in @($guiExe, $cliExe)) {
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw "Expected release binary was not produced: $binary" }
    if ((Get-Item -LiteralPath $binary).Length -le 0) { throw "Release binary is empty: $binary" }
}

Write-Host ""
Write-Host "Creating portable package..."
Copy-Item -LiteralPath $guiExe -Destination (Join-Path $stageDir "riftvault-desktop.exe") -Force
Copy-Item -LiteralPath $cliExe -Destination (Join-Path $stageDir "riftvault.exe") -Force
foreach ($doc in @("README.md", "LICENSE", "THIRD_PARTY_NOTICES.md")) {
    $src = Join-Path $root $doc
    if (Test-Path -LiteralPath $src) { Copy-Item -LiteralPath $src -Destination (Join-Path $stageDir $doc) -Force }
}
$zipInputs = Get-ChildItem -LiteralPath $stageDir -File | Select-Object -ExpandProperty FullName
Compress-Archive -LiteralPath $zipInputs -DestinationPath $portablePath -CompressionLevel Optimal -Force
if (-not (Test-Path -LiteralPath $portablePath -PathType Leaf)) { throw "The portable package was not created: $portablePath" }
Write-Host "  $portablePath"

$setupBuilt = $false
if (-not $SkipInstaller) {
    Write-Host ""
    Write-Host "Collecting NSIS installer..."
    if (-not (Test-Path -LiteralPath $bundleDir -PathType Container)) { throw "NSIS bundle directory was not produced: $bundleDir" }
    $setup = Get-ChildItem -LiteralPath $bundleDir -Filter "*setup.exe" -File | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($null -eq $setup) { throw "No NSIS setup executable was found in $bundleDir" }
    Copy-Item -LiteralPath $setup.FullName -Destination $setupPath -Force
    $setupBuilt = $true
    Write-Host "  $setupPath"
}

Write-Host ""
Write-Host "Writing SHA256SUMS.txt..."
$artifacts = @($portablePath)
if ($setupBuilt) { $artifacts += $setupPath }
$checksumLines = foreach ($artifact in $artifacts) {
    $hash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
    "{0}  {1}" -f $hash, [System.IO.Path]::GetFileName($artifact)
}
[System.IO.File]::WriteAllText($checksumPath, (($checksumLines -join [Environment]::NewLine) + [Environment]::NewLine), [System.Text.UTF8Encoding]::new($false))

Write-Host ""
Write-Host "Verifying release artifacts..."
$verifyParams = @{ DistPath = $dist }
if ($setupBuilt) { $verifyParams["RequireInstaller"] = $true }
& (Join-Path $PSScriptRoot "verify-release.ps1") @verifyParams

Write-Host ""
Write-Host "Release artifacts ready:"
Write-Host "  $portablePath"
if ($setupBuilt) { Write-Host "  $setupPath" } else { Write-Warning "No installer was produced." }
Write-Host "  $checksumPath"
