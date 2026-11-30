#Requires -Version 5.1
<#
.SYNOPSIS
    Builds the RiftVault Windows x64 release artifacts.
.DESCRIPTION
    Runs the test suites, builds the Tauri desktop app and CLI, creates
    dist/RiftVault-<version>-portable.zip, writes SHA256SUMS.txt and,
    when Inno Setup is available, compiles dist/RiftVault-Setup-<version>.exe.
    Missing Inno Setup is a warning, not an error.
.PARAMETER DistPath
    Output directory. Defaults to <repo>/dist and must stay inside the repo.
.PARAMETER SkipTests
    Local-development escape hatch. The release workflow does not use it.
.PARAMETER SkipInstaller
    Do not look for or invoke ISCC.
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

# Release binaries use the static MSVC CRT via .cargo/config.toml, so a clean
# Windows installation does not need the VC++ 2015-2022 redistributable.
$target = "x86_64-pc-windows-msvc"
$releaseDir = Join-Path $root (Join-Path "target" (Join-Path $target "release"))
$desktopReleaseDir = Join-Path $root (Join-Path "src-tauri" (Join-Path "target" (Join-Path $target "release")))
$stageDir = Join-Path $dist "stage"
$cargoTomlPath = Join-Path $root "Cargo.toml"
$issPath = Join-Path $root "installer\riftvault.iss"

function Get-VcVarsPath {
    if (Get-Command -Name "cl.exe" -ErrorAction SilentlyContinue) { return $null }
    $vswhere = Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path -LiteralPath $vswhere -PathType Leaf) {
        $installation = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if (-not [string]::IsNullOrWhiteSpace($installation)) {
            $candidate = Join-Path $installation.Trim() "VC\Auxiliary\Build\vcvars64.bat"
            if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
        }
    }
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
        $installerDir = Join-Path ([Environment]::GetFolderPath("ProgramFilesX86")) "Microsoft Visual Studio\Installer"
        $line = 'set "PATH=' + $installerDir + ';%PATH%" && call "' + $vcvars + '" >nul && cargo ' + ($quoted -join ' ')
        & cmd.exe /d /s /c $line
    }
    if ($LASTEXITCODE -ne 0) {
        throw ("cargo " + ($CargoArguments -join " ") + " failed with exit code $LASTEXITCODE")
    }
}

function Find-Iscc {
    $command = Get-Command -Name "ISCC.exe" -ErrorAction SilentlyContinue
    if ($null -ne $command) { return $command.Source }

    $candidates = @()
    $programFilesX86 = [Environment]::GetEnvironmentVariable("ProgramFiles(x86)")
    $programFiles = [Environment]::GetEnvironmentVariable("ProgramFiles")
    $localAppData = [Environment]::GetEnvironmentVariable("LOCALAPPDATA")
    $programData = [Environment]::GetEnvironmentVariable("ProgramData")

    if (-not [string]::IsNullOrWhiteSpace($programFilesX86)) {
        $candidates += Join-Path $programFilesX86 "Inno Setup 6\ISCC.exe"
        $candidates += Join-Path $programFilesX86 "Inno Setup 7\ISCC.exe"
    }
    if (-not [string]::IsNullOrWhiteSpace($programFiles)) {
        $candidates += Join-Path $programFiles "Inno Setup 6\ISCC.exe"
        $candidates += Join-Path $programFiles "Inno Setup 7\ISCC.exe"
    }
    if (-not [string]::IsNullOrWhiteSpace($localAppData)) {
        $candidates += Join-Path $localAppData "Programs\Inno Setup 6\ISCC.exe"
        $candidates += Join-Path $localAppData "Programs\Inno Setup 7\ISCC.exe"
    }
    if (-not [string]::IsNullOrWhiteSpace($programData)) {
        $candidates += Join-Path $programData "chocolatey\bin\ISCC.exe"
    }

    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
    }
    return $null
}

if (-not (Get-Command -Name "cargo" -ErrorAction SilentlyContinue)) {
    throw "cargo was not found in PATH. Install the Rust MSVC toolchain first."
}
if (-not (Test-Path -LiteralPath $cargoTomlPath -PathType Leaf)) {
    throw "Cargo.toml was not found at $cargoTomlPath"
}

$cargoToml = Get-Content -LiteralPath $cargoTomlPath -Raw
$packageSection = [regex]::Match($cargoToml, '(?ms)^\[package\][ \t]*\r?\n(?<body>.*?)(?=^\[|\z)')
if (-not $packageSection.Success) { throw "Could not find the [package] section in Cargo.toml" }
$versionMatch = [regex]::Match($packageSection.Groups["body"].Value, '(?m)^version[ \t]*=[ \t]*"([^"]+)"')
if (-not $versionMatch.Success) { throw "Could not read the package version from Cargo.toml" }
$Version = $versionMatch.Groups[1].Value
if ($Version -notmatch '^\d+\.\d+\.\d+$') {
    throw "Package version '$Version' is not a numeric x.y.z version; the Inno Setup VersionInfoVersion needs that form."
}

foreach ($requiredFile in @("README.md", "LICENSE")) {
    $requiredPath = Join-Path $root $requiredFile
    if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
        throw "$requiredFile is required for the portable package but was not found at $requiredPath"
    }
}
if (-not (Test-Path -LiteralPath $issPath -PathType Leaf)) {
    throw "The Inno Setup script was not found at $issPath"
}

$portablePath = Join-Path $dist ("RiftVault-{0}-portable.zip" -f $Version)
$setupPath = Join-Path $dist ("RiftVault-Setup-{0}.exe" -f $Version)
$checksumPath = Join-Path $dist "SHA256SUMS.txt"

Write-Host "RiftVault release build $Version ($target)"
Write-Host "Repository: $root"
Write-Host "Output:     $dist"

New-Item -ItemType Directory -Force -Path $dist | Out-Null
Get-ChildItem -LiteralPath $dist -Filter "RiftVault-Setup-*.exe" -File | Remove-Item -Force
Get-ChildItem -LiteralPath $dist -Filter "RiftVault-*-portable.zip" -File | Remove-Item -Force
if (Test-Path -LiteralPath $checksumPath) { Remove-Item -LiteralPath $checksumPath -Force }
if (Test-Path -LiteralPath $stageDir) { Remove-Item -LiteralPath $stageDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stageDir | Out-Null

if (-not $SkipTests) {
    Write-Host ""
    Write-Host "Running quality gates..."
    if (-not (Get-Command node -ErrorAction SilentlyContinue)) {
        throw "Node.js is required to check the frontend syntax."
    }
    & node --check ui/app.js
    if ($LASTEXITCODE -ne 0) { throw "node --check ui/app.js failed" }
    Invoke-Cargo -CargoArguments @("fmt", "--all", "--", "--check")
    Invoke-Cargo -CargoArguments @("clippy", "--all-targets", "--all-features", "--locked", "--", "-D", "warnings")
    Invoke-Cargo -CargoArguments @("clippy", "--manifest-path", "src-tauri/Cargo.toml", "--all-targets", "--all-features", "--locked", "--", "-D", "warnings")
    Write-Host ""
    Write-Host "Running tests..."
    Invoke-Cargo -CargoArguments @("test", "--locked", "--target", $target)
    Invoke-Cargo -CargoArguments @("test", "--locked", "--target", $target, "--manifest-path", "src-tauri/Cargo.toml")
} else {
    Write-Warning "Tests were skipped (-SkipTests). Do not use this for a release."
}

Write-Host ""
Write-Host "Building release binaries..."
Invoke-Cargo -CargoArguments @(
    "build", "--release", "--locked", "--bin", "riftvault", "--target", $target
)
Invoke-Cargo -CargoArguments @(
    "build", "--release", "--locked", "--target", $target,
    "--manifest-path", "src-tauri/Cargo.toml"
)

$guiExe = Join-Path $desktopReleaseDir "riftvault-desktop.exe"
$cliExe = Join-Path $releaseDir "riftvault.exe"
foreach ($binary in @($guiExe, $cliExe)) {
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
        throw "Expected release binary was not produced: $binary"
    }
    if ((Get-Item -LiteralPath $binary).Length -le 0) {
        throw "Release binary is empty: $binary"
    }
}

Write-Host ""
Write-Host "Creating portable package..."
Copy-Item -LiteralPath $guiExe -Destination (Join-Path $stageDir "riftvault-desktop.exe") -Force
Copy-Item -LiteralPath $cliExe -Destination (Join-Path $stageDir "riftvault.exe") -Force
Copy-Item -LiteralPath (Join-Path $root "README.md") -Destination (Join-Path $stageDir "README.md") -Force
Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination (Join-Path $stageDir "LICENSE") -Force

$zipInputs = @(
    (Join-Path $stageDir "riftvault-desktop.exe"),
    (Join-Path $stageDir "riftvault.exe"),
    (Join-Path $stageDir "README.md"),
    (Join-Path $stageDir "LICENSE")
)
Compress-Archive -LiteralPath $zipInputs -DestinationPath $portablePath -CompressionLevel Optimal -Force
if (-not (Test-Path -LiteralPath $portablePath -PathType Leaf)) {
    throw "The portable package was not created: $portablePath"
}
Write-Host "  $portablePath"

$setupBuilt = $false
if ($SkipInstaller) {
    Write-Warning "Installer compilation was skipped (-SkipInstaller)."
} else {
    $iscc = Find-Iscc
    if ($null -eq $iscc) {
        throw "ISCC.exe was not found. Install Inno Setup 6.3+ (or 7) to produce RiftVault-Setup-$Version.exe, or pass -SkipInstaller for a local-only portable build."
    } else {
        Write-Host ""
        Write-Host "Compiling installer with $iscc ..."
        & $iscc "/DMyAppVersion=$Version" "/DStagingDir=$stageDir" "/O$dist" $issPath
        if ($LASTEXITCODE -ne 0) {
            if (Test-Path -LiteralPath $setupPath) { Remove-Item -LiteralPath $setupPath -Force }
            throw "ISCC failed with exit code $LASTEXITCODE"
        }
        if (-not (Test-Path -LiteralPath $setupPath -PathType Leaf)) {
            throw "ISCC succeeded but the expected installer was not found: $setupPath"
        }
        $setupBuilt = $true
        Write-Host "  $setupPath"
    }
}

Write-Host ""
Write-Host "Writing SHA256SUMS.txt..."
$artifacts = @($portablePath)
if ($setupBuilt) { $artifacts += $setupPath }
$checksumLines = @()
foreach ($artifact in $artifacts) {
    $hash = (Get-FileHash -LiteralPath $artifact -Algorithm SHA256).Hash.ToLowerInvariant()
    $checksumLines += ("{0}  {1}" -f $hash, [System.IO.Path]::GetFileName($artifact))
}
$checksumText = ($checksumLines -join "`n") + "`n"
[System.IO.File]::WriteAllText($checksumPath, $checksumText, [System.Text.UTF8Encoding]::new($false))

Write-Host ""
Write-Host "Verifying release artifacts..."
$verifyParams = @{ DistPath = $dist }
if ($setupBuilt) { $verifyParams["RequireInstaller"] = $true }
& (Join-Path $PSScriptRoot "verify-release.ps1") @verifyParams

Write-Host ""
Write-Host "Release artifacts ready:"
Write-Host "  $portablePath"
if ($setupBuilt) {
    Write-Host "  $setupPath"
} else {
    Write-Warning "No installer was produced; SHA256SUMS.txt covers the portable package only."
}
Write-Host "  $checksumPath"
