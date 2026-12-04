[CmdletBinding()]
param(
    [string] $TargetDir = 'rust-desktop/target',
    [string] $NsisPath,
    [switch] $ReleaseCandidate,
    [switch] $ElectronChannel,
    [switch] $Offline
)

$ErrorActionPreference = 'Stop'
if ($ElectronChannel -and -not $ReleaseCandidate) {
    throw '-ElectronChannel requires -ReleaseCandidate.'
}
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path

function Invoke-Checked {
    param([string] $Executable, [string[]] $Arguments)
    & $Executable @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Executable failed (exit $LASTEXITCODE): $($Arguments -join ' ')"
    }
}

function Assert-WindowsExecutable {
    param([string] $Path)
    $stream = [System.IO.File]::Open($Path, 'Open', 'Read', 'ReadWrite')
    try {
        if ($stream.Length -lt 64 -or $stream.ReadByte() -ne 77 -or $stream.ReadByte() -ne 90) {
            throw "Not a Windows executable: $Path"
        }
    } finally {
        $stream.Dispose()
    }
}

function New-WelcomeBanner {
    param([string] $IconPath, [string] $Destination)
    Add-Type -AssemblyName System.Drawing
    $bitmap = [System.Drawing.Bitmap]::new(164, 314, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $gradient = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        [System.Drawing.Rectangle]::new(0, 0, 164, 314),
        [System.Drawing.Color]::FromArgb(12, 31, 38),
        [System.Drawing.Color]::FromArgb(12, 91, 76),
        [single] 65
    )
    $ring = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(70, 255, 255, 255), 1)
    $icon = [System.Drawing.Icon]::new($IconPath, 64, 64)
    $title = [System.Drawing.Font]::new('Segoe UI', 13, [System.Drawing.FontStyle]::Bold)
    $subtitle = [System.Drawing.Font]::new('Segoe UI', 8)
    $center = [System.Drawing.StringFormat]::new()
    try {
        $center.Alignment = [System.Drawing.StringAlignment]::Center
        $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
        $graphics.FillRectangle($gradient, 0, 0, 164, 314)
        $graphics.DrawEllipse($ring, -78, 186, 270, 270)
        $graphics.DrawEllipse($ring, -54, 209, 220, 220)
        $graphics.DrawIcon($icon, [System.Drawing.Rectangle]::new(50, 76, 64, 64))
        $graphics.DrawString('NguenNguen', $title, [System.Drawing.Brushes]::White, [System.Drawing.PointF]::new(82, 153), $center)
        $graphics.DrawString('RUST PREVIEW', $subtitle, [System.Drawing.Brushes]::White, [System.Drawing.PointF]::new(82, 181), $center)
        $bitmap.Save($Destination, [System.Drawing.Imaging.ImageFormat]::Bmp)
    } finally {
        foreach ($resource in @($center, $subtitle, $title, $icon, $ring, $gradient, $graphics, $bitmap)) {
            $resource.Dispose()
        }
    }
}

Push-Location -LiteralPath $repo
try {
    $cargo = (Get-Command cargo -CommandType Application).Source
    if (-not $NsisPath) {
        $nsisCommand = Get-Command makensis -CommandType Application -ErrorAction SilentlyContinue
        if ($nsisCommand) {
            $NsisPath = $nsisCommand.Source
        } else {
            $NsisPath = Join-Path ${env:ProgramFiles(x86)} 'NSIS/makensis.exe'
        }
    }
    if (-not (Test-Path -LiteralPath $NsisPath -PathType Leaf)) {
        throw 'NSIS was not found. Install NSIS or supply -NsisPath to makensis.exe.'
    }
    $NsisPath = (Resolve-Path -LiteralPath $NsisPath).Path

    $manifest = Join-Path $repo 'rust-desktop/Cargo.toml'
    $cargoOptions = @('--locked', '--manifest-path', $manifest)
    if ($Offline) { $cargoOptions += '--offline' }
    $target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($TargetDir)
    $installer = Join-Path $repo 'rust-desktop/target/NguenNguen-Rust-Preview-Setup.exe'

    Invoke-Checked $cargo @('fmt', '--manifest-path', $manifest, '--', '--check')
    Invoke-Checked $cargo (@('test') + $cargoOptions)
    Invoke-Checked $cargo (@('build', '--release', '--target-dir', $target) + $cargoOptions)
    $binary = Join-Path $target 'release/nguennguen-desktop.exe'
    Assert-WindowsExecutable $binary
    $metadata = & $cargo metadata --no-deps @cargoOptions --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Could not read the Rust package version.' }
    $version = ($metadata | ConvertFrom-Json).packages.Where({ $_.name -eq 'nguennguen-desktop' })[0].version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Unsupported installer version: $version" }
    if ($ReleaseCandidate) {
        $installer = Join-Path $repo "rust-desktop/target/NguenNguen-Rust-$version-windows-x64-Setup.exe"
    }
    $banner = Join-Path $repo 'rust-desktop/target/installer-welcome.bmp'
    New-WelcomeBanner -IconPath (Join-Path $repo 'build/icon.ico') -Destination $banner
    Invoke-Checked $NsisPath @('/V2', "/DAPP_BINARY=$binary", "/DAPP_VERSION=$version", "/DWELCOME_BITMAP=$banner", "/DINSTALLER_OUTPUT=$installer", (Join-Path $PSScriptRoot 'installer.nsi'))
    Assert-WindowsExecutable $installer

    $stream = [System.IO.File]::OpenRead($installer)
    $sha256 = [System.Security.Cryptography.SHA256]::Create()
    try {
        $hash = [System.BitConverter]::ToString($sha256.ComputeHash($stream)).Replace('-', '').ToLowerInvariant()
    } finally {
        $sha256.Dispose()
        $stream.Dispose()
    }
    $receipt = "$hash  $([System.IO.Path]::GetFileName($installer))"
    Set-Content -LiteralPath "$installer.sha256" -Value $receipt -Encoding ascii
    if ($ElectronChannel) {
        $asset = Get-Item -LiteralPath $installer
        $stream = [System.IO.File]::OpenRead($installer)
        $sha512 = [System.Security.Cryptography.SHA512]::Create()
        try {
            $checksum = [Convert]::ToBase64String($sha512.ComputeHash($stream))
        } finally {
            $sha512.Dispose()
            $stream.Dispose()
        }
        $manifest = @(
            "version: $version"
            'files:'
            "  - url: $($asset.Name)"
            "    sha512: $checksum"
            "    size: $($asset.Length)"
            "path: $($asset.Name)"
            "sha512: $checksum"
        )
        Set-Content -LiteralPath (Join-Path $asset.DirectoryName 'latest.yml') -Value $manifest -Encoding ascii
    }
    Write-Host "Installer: $installer"
    Write-Host "SHA-256:   $hash"
} finally {
    Pop-Location
}
