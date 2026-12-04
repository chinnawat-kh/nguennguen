[CmdletBinding()]
param(
    [Parameter(Mandatory)][string] $PreviousBinary,
    [Parameter(Mandatory)][string] $CurrentBinary,
    [Parameter(Mandatory)][string] $DemoDatabase
)

$ErrorActionPreference = 'Stop'
$previous = (Resolve-Path -LiteralPath $PreviousBinary).Path
$current = (Resolve-Path -LiteralPath $CurrentBinary).Path
$sample = (Resolve-Path -LiteralPath $DemoDatabase).Path
$oldHash = (Get-FileHash -LiteralPath $previous).Hash
$newHash = (Get-FileHash -LiteralPath $current).Hash
if ($oldHash -eq $newHash) { throw 'Use two distinct app builds to test an actual replacement.' }

$nsis = Get-Command makensis -CommandType Application -ErrorAction SilentlyContinue
$compiler = if ($nsis) { $nsis.Source } else { Join-Path ${env:ProgramFiles(x86)} 'NSIS/makensis.exe' }
$target = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../target')).Path
$id = [guid]::NewGuid().ToString('N')
$root = Join-Path $target "installer-smoke-$id"
$app = Join-Path $root 'chosen folder'
$installed = Join-Path $app 'nguennguen-desktop.exe'
$uninstall = Join-Path $app 'Uninstall.exe'
$shortcut = Join-Path $root 'NguenNguen Test.lnk'
$appKey = "HKCU:\Software\NguenNguenInstallerTests\$id\App"
$uninstallKey = "HKCU:\Software\NguenNguenInstallerTests\$id\Uninstall"
New-Item -ItemType Directory -Path $root | Out-Null

function Build-TestInstaller($binary, $version) {
    $output = Join-Path $root "setup-$version.exe"
    & $compiler /V1 "/DINSTALLER_TEST_ROOT=$root" "/DINSTALLER_TEST_ID=$id" "/DINSTALLER_TEST_OUTPUT=$output" "/DAPP_BINARY=$binary" "/DAPP_VERSION=$version" (Join-Path $PSScriptRoot 'installer.nsi')
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $output)) { throw "Could not build test installer $version" }
    return $output
}

function Invoke-Installer($path, $arguments, $expectedExit = 0) {
    $process = Start-Process -FilePath $path -ArgumentList $arguments -Wait -PassThru -WindowStyle Hidden
    if ($process.ExitCode -ne $expectedExit) { throw "Installer exited with $($process.ExitCode); expected ${expectedExit}: $path" }
}

function Assert-Install($version, $hash) {
    if ((Get-FileHash -LiteralPath $installed).Hash -ne $hash) { throw 'Installed payload hash mismatch' }
    $entry = Get-ItemProperty -LiteralPath $uninstallKey
    if ($entry.DisplayVersion -ne $version -or $entry.InstallLocation -ne $app) {
        throw 'Installed version or location does not match'
    }
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    if (-not (Test-Path -LiteralPath $shortcut) -or $link.TargetPath -ne $installed) { throw 'Shortcut target mismatch' }
}

Write-Host "Isolated test artifacts: $root"
$first = Build-TestInstaller $previous '0.0.1'
$second = Build-TestInstaller $current '0.0.2'
$occupied = Join-Path $root 'occupied folder'
New-Item -ItemType Directory -Path $occupied | Out-Null
$existing = Join-Path $occupied 'Uninstall.exe'
Copy-Item -LiteralPath $previous -Destination $existing
Invoke-Installer $first "/S /D=$occupied" 2
if ((Get-FileHash -LiteralPath $existing).Hash -ne $oldHash) { throw 'Installer changed a pre-existing file' }
Write-Host 'PASS: installer rejected a conflicting destination without overwriting files'
Invoke-Installer $first "/S /D=$app"
Assert-Install '0.0.1' $oldHash
Write-Host 'PASS: fresh installation in custom folder and shortcut registration'

$ledger = Join-Path $app 'test-ledger.sqlite'
Copy-Item -LiteralPath $sample -Destination $ledger
$ledgerHash = (Get-FileHash -LiteralPath $ledger).Hash
$otherLocation = Join-Path $root 'different location'
Invoke-Installer $second "/S /D=$otherLocation" 2
Assert-Install '0.0.1' $oldHash
Invoke-Installer $second '/S'
Assert-Install '0.0.2' $newHash
if ((Get-FileHash -LiteralPath $ledger).Hash -ne $ledgerHash) { throw 'Upgrade changed the test ledger' }
Write-Host 'PASS: upgrade replaced application binary and preserved ledger'

$window = Start-Process -FilePath $installed -ArgumentList ('"' + $ledger + '"') -WindowStyle Normal -PassThru
try {
    $null = $window.WaitForInputIdle(8000)
    $window.Refresh()
    if ($window.HasExited -or $window.MainWindowHandle -eq 0 -or $window.MainWindowTitle -ne 'NguenNguen') {
        throw 'Installed app did not open the expected window'
    }
} finally {
    if (-not $window.HasExited) {
        if (-not $window.CloseMainWindow() -or -not $window.WaitForExit(8000)) {
            throw 'Close the isolated test app before retrying uninstall'
        }
    }
}
Write-Host 'PASS: installed app opened on Windows'

$savedAppData = $env:APPDATA
$savedLocalAppData = $env:LOCALAPPDATA
$savedTemp = $env:TEMP
$savedTmp = $env:TMP
$savedPreferences = $env:NGUENNGUEN_PREFERENCES_FILE
$isolatedAppData = Join-Path $root 'roaming'
$isolatedLocal = Join-Path $root 'local'
$electronFolder = Join-Path $isolatedAppData 'nguennguen'
New-Item -ItemType Directory -Path $electronFolder, $isolatedLocal | Out-Null
$original = Join-Path $electronFolder 'nguennguen.sqlite'
Copy-Item -LiteralPath $sample -Destination $original
$originalHash = (Get-FileHash -LiteralPath $original).Hash
$imported = Join-Path $isolatedAppData 'NguenNguenRust/workspaces/electron-import.sqlite'
try {
    $env:APPDATA = $isolatedAppData
    $env:LOCALAPPDATA = $isolatedLocal
    $env:TEMP = $isolatedLocal
    $env:TMP = $isolatedLocal
    $env:NGUENNGUEN_PREFERENCES_FILE = Join-Path $isolatedAppData 'preferences.ron'
    # Wait only for the installer: it starts the Rust window as a child.
    $update = Start-Process -FilePath $second -ArgumentList '--updated /S' -WindowStyle Hidden -PassThru
    if (-not $update.WaitForExit(10000) -or $update.ExitCode -ne 0) {
        throw 'Simulated Electron update installer did not complete'
    }
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $migrated = Get-Process nguennguen-desktop -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -eq $installed -and $_.MainWindowHandle -ne 0 } |
            Select-Object -First 1
        if ($migrated -and (Test-Path -LiteralPath $imported)) { break }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $deadline)
    if (-not $migrated -or -not (Test-Path -LiteralPath $imported)) {
        throw 'Electron update did not open Rust and create an editable copy'
    }
    if ((Get-FileHash -LiteralPath $original).Hash -ne $originalHash) {
        throw 'Electron handoff modified the original ledger'
    }
    Write-Host 'PASS: Electron update flag launched Rust and copied the original ledger without overwriting it'
} finally {
    $env:APPDATA = $savedAppData
    $env:LOCALAPPDATA = $savedLocalAppData
    $env:TEMP = $savedTemp
    $env:TMP = $savedTmp
    $env:NGUENNGUEN_PREFERENCES_FILE = $savedPreferences
    if ($migrated -and -not $migrated.HasExited) {
        if (-not $migrated.CloseMainWindow() -or -not $migrated.WaitForExit(8000)) {
            throw 'Close the isolated handoff window before retrying uninstall'
        }
    }
}

# Run a copy outside the installation directory so the original uninstaller
# can be removed. NSIS requires _?= to be last and its path unquoted.
$runner = Join-Path $root 'run-uninstall.exe'
Copy-Item -LiteralPath $uninstall -Destination $runner
Invoke-Installer $runner "/S _?=$app"
foreach ($removed in @($installed, $uninstall, $shortcut, (Join-Path $app 'NguenNguen.ico'), $appKey, $uninstallKey)) {
    if (Test-Path -LiteralPath $removed) { throw "Uninstall left an application artifact: $removed" }
}
if ((Get-FileHash -LiteralPath $ledger).Hash -ne $ledgerHash) { throw 'Uninstall changed the test ledger' }
Write-Host 'PASS: uninstall removed app artifacts and preserved ledger byte-for-byte'
