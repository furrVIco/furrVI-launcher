# FurrVI HIGH: TrustNo1 VIctory-NVIDIA host with DLSS (Streamline) and NVIDIA scene lighting. RTX GPUs.
#
# Started by the FurrVI launcher:  Launch-FurrVI.ps1 -GameDir <game folder> -BuildDir <this folder>
# Before it runs, the launcher has put the FurrVI menu (mods\viper_trainer.dll, shvi\...) and the emotes
# into the game folder. This script links the menu into the game (viper patch), sets up the player's
# data in %LOCALAPPDATA%\FurrVI\high (kept across updates and deletes of this folder) and starts the game.
# Same settings and defaults as the developer's Launch-TrustNo1-1080p-SM-Trainer.ps1 (2026-11-29).
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$GameDir,
    # this script's folder when not given ($PSScriptRoot is empty in a param() default on PowerShell 5.1)
    [string]$BuildDir = '',
    [ValidateSet('1280x720','1920x1080','2560x1440')][string]$DisplayMode = '1920x1080',
    [ValidateSet('quality','balanced','performance')][string]$Dlss = 'quality',
    [ValidateRange(40, 95)][int]$TextureRoomPercent = 94,
    [ValidateRange(0.05, 10.0)][double]$MouseSensitivity = 1.0,
    [switch]$MouseLook,
    [ValidateSet('On','Off')][string]$FpsCounter = 'On',
    [ValidateSet('series-s','series-x')][string]$Console = 'series-s',
    [ValidateSet('On','Off')][string]$FrameGen = 'Off',
    [ValidateSet('On','Off')][string]$Trainer = 'On',
    [ValidateSet('On','Off')][string]$RayTracing = 'Off',
    # the launcher's advanced settings (JSON: game settings.xml values and host switches); see extras\FurrVI-Settings.ps1
    [string]$SettingsFile = '',
    # checks everything and prints what it would run, without patching or starting anything
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'

if (Get-Process -Name 'furrvi-high','furrvi-mid' -ErrorAction SilentlyContinue) {
    throw 'The game is already running. Close it before launching again.'
}
if (-not $BuildDir) { $BuildDir = Split-Path -Parent $MyInvocation.MyCommand.Path }
$GameDir = (Resolve-Path -LiteralPath $GameDir).Path
$BuildDir = (Resolve-Path -LiteralPath $BuildDir).Path
# Linux (Wine / Proton): the FPS overlay and the window title use Windows-only APIs, so they are skipped;
# helpers start with the PowerShell running this script (PowerShell 7 under Wine)
$linux = ($env:FURRVI_LINUX -eq '1') -or (Test-Path -LiteralPath 'HKLM:\Software\Wine')
$psHost = (Get-Process -Id $PID).Path
if ($linux) { Write-Host 'Linux (Wine/Proton): FPS overlay and window title helpers are off.' }
$advanced = @{ Game = [ordered]@{}; Env = [ordered]@{} }
$settingsHelper = Join-Path $BuildDir 'extras\FurrVI-Settings.ps1'
if ($SettingsFile -and (Test-Path -LiteralPath $settingsHelper)) {
    . $settingsHelper
    $advanced = Read-FurrVISettings $SettingsFile
    Write-Host "Advanced settings: $($advanced.Game.Count) game, $($advanced.Env.Count) host"
}

$hostExe = Join-Path $BuildDir 'bin\furrvi-high.exe'
$streamline = Join-Path $BuildDir 'bin\streamline'
$viperExe = Join-Path $BuildDir 'viper\viper.exe'
$icon = Join-Path $BuildDir 'extras\gta6-icon.ico'
$fpsOverlay = Join-Path $BuildDir 'extras\fps-overlay\Start-DisplayedFpsOverlay.ps1'
$gameExe = Join-Path $GameDir 'game_scarlett_master.exe'
$title = Join-Path $GameDir 'game_scarlett_master.viper'
$core = Join-Path $GameDir 'shvi\shvi_core.dll'
foreach ($path in @($hostExe, (Join-Path $streamline 'sl.interposer.dll'), $viperExe, $gameExe)) {
    if (-not (Test-Path -LiteralPath $path)) { throw "Required file is missing: $path" }
}

# the player's own data, outside this build folder
$user = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'FurrVI\high'
$runProfile = Join-Path $user 'profile'
$data = Join-Path $user 'data'
$cache = Join-Path $user 'cache'
foreach ($d in @((Join-Path $runProfile 'victory\logs'), $data, $cache)) {
    $null = New-Item -ItemType Directory -Force -Path $d
}

if ($Trainer -eq 'On') {
    if (-not (Test-Path -LiteralPath (Join-Path $GameDir 'mods\viper_trainer.dll'))) {
        throw "The FurrVI menu is not in $GameDir\mods. Start the game from the FurrVI launcher."
    }
    if (-not (Test-Path -LiteralPath $core)) { throw "Missing $core. Start the game from the FurrVI launcher." }
    # ScriptHook's trainer.asi draws its own "VI TRAINER" menu on F4 unless shvi\overlay.off exists: FurrVI's menu only
    $overlayOff = Join-Path $GameDir 'shvi\overlay.off'
    if (-not $DryRun -and -not (Test-Path -LiteralPath $overlayOff)) { $null = New-Item -ItemType File -Path $overlayOff }
    if (-not $DryRun) {
        # links every DLL in the game's mods folder into the modded copy (game_scarlett_master.viper)
        & $viperExe patch $gameExe --dir $GameDir | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "viper patch failed ($LASTEXITCODE)" }
        if (-not (Test-Path -LiteralPath $title)) { throw "viper patch did not write $title" }
    }
    $menuLock = Join-Path $GameDir 'shvi\menulock.bin'
    if ((Test-Path -LiteralPath $menuLock -PathType Leaf) -and -not $DryRun) { [IO.File]::WriteAllBytes($menuLock, [byte[]]@(0)) }
    # a crash can leave an unread lock request for the next session
    $trainerCmd = Join-Path $GameDir 'shvi\trainer_cmd.txt'
    if ((Test-Path -LiteralPath $trainerCmd -PathType Leaf) -and -not $DryRun -and
        (([string](Get-Content -LiteralPath $trainerCmd -Raw)).Trim() -eq 'player.menulock on')) {
        Remove-Item -LiteralPath $trainerCmd
    }
} else {
    # no menu: the original executable, no ScriptHook core
    $title = $gameExe
    $core = $null
}

$mouseLookValue = if ($MouseLook) { '1' } else { '0' }
$env:VICTORY_MOUSE_CAPTURE = $mouseLookValue
$env:VICTORY_MOUSE_WARP = $mouseLookValue
$env:VICTORY_TEXTURE_NO_WAIT = '0'
$env:VICTORY_AMBIENT_SHADE = '0'
# lighting follows the scene (night stays dark, lamps light) with estimated reflections
$env:VICTORY_AMBIENT = '0.8'
$env:VICTORY_AMBIENT_SPECULAR = '1'
$env:VICTORY_AMBIENT_FLOOR = '0.42'
$env:VICTORY_BAKE_SOURCES = '1'
$env:VICTORY_AMBIENT_REFLECT = '1'
$env:VICTORY_AMBIENT_WITH_BUILDER = '1'
$env:VICTORY_AMBIENT_SETTLE = '0.12'
$env:VICTORY_TEXTURE_ROOM_PERCENT = "$TextureRoomPercent"
$env:VICTORY_WAIT_RESIDENT = 'textures'
$env:VICTORY_PANEL_KEY = '0'
$env:VICTORY_WINDOW_TITLE = 'Grand Theft Auto VI'
$env:VICTORY_DUALSENSE = '1'
Remove-Item Env:VICTORY_BVH_BUILDER,Env:VICTORY_BVH_HOLD_COPIES,Env:VICTORY_BVH_QUARANTINE,Env:VICTORY_BVH_TRACE,Env:VICTORY_SHVI_CORE,Env:VICTORY_CONFIG -ErrorAction SilentlyContinue
if ($RayTracing -eq 'On') { $env:VICTORY_BVH_BUILDER = '1' }

$settingsPath = Join-Path $runProfile 'victory\victory-settings.txt'
$fixedSettings = [ordered]@{
    VICTORY_MOUSE_SENSITIVITY = $MouseSensitivity.ToString([Globalization.CultureInfo]::InvariantCulture)
    VICTORY_DUALSENSE = '1'
    VICTORY_MOUSE_CAPTURE = $mouseLookValue
    VICTORY_MOUSE_WARP = $mouseLookValue
    VICTORY_MENU_CONSOLE = $Console
    VICTORY_MENU_DLSS = $Dlss
    VICTORY_MENU_FRAMEGEN = $(if ($FrameGen -eq 'On') { '1' } else { '0' })
    VICTORY_DISPLAY_MODE = $DisplayMode
    VICTORY_TEXTURE_NO_WAIT = '0'
    VICTORY_FPS_LINE = '0'
    VICTORY_SHVI_CORE = $core
    VICTORY_AMBIENT_SHADE = '0'
    VICTORY_AMBIENT = '0.8'
    VICTORY_AMBIENT_SPECULAR = '1'
    VICTORY_AMBIENT_FLOOR = '0.42'
    VICTORY_BAKE_SOURCES = '1'
    VICTORY_AMBIENT_REFLECT = '1'
    VICTORY_TEXTURE_ROOM_PERCENT = "$TextureRoomPercent"
    VICTORY_WAIT_RESIDENT = 'textures'
    VICTORY_PANEL_KEY = '0'
    VICTORY_WINDOW_TITLE = 'Grand Theft Auto VI'
    VICTORY_WINDOW_ICON = $icon
}
# the launcher's advanced switches over this script's own; an empty value is written as "KEY=", which
# switches a build default off
foreach ($k in $advanced.Env.Keys) { $fixedSettings[$k] = $advanced.Env[$k] }
# what the launcher wrote last time: a line still holding that value goes when the launcher no longer sets it
# (reset to the build's default); a value changed in the F1 menu since then stays
$advancedPath = Join-Path $runProfile 'victory\furrvi-advanced.txt'
$lastAdvanced = @()
if (Test-Path -LiteralPath $advancedPath) { $lastAdvanced = @(Get-Content -LiteralPath $advancedPath) }
$settings = @()
if (Test-Path -LiteralPath $settingsPath) {
    $settings = @(Get-Content -LiteralPath $settingsPath | Where-Object {
        -not $fixedSettings.Contains((($_ -split '=', 2)[0]).Trim()) -and $lastAdvanced -notcontains $_
    })
}
foreach ($entry in $fixedSettings.GetEnumerator()) {
    if ($entry.Key -eq 'VICTORY_SHVI_CORE' -and -not $core) { continue }
    $settings += "$($entry.Key)=$($entry.Value)"
}
if (-not $DryRun) {
    Set-Content -LiteralPath $settingsPath -Value $settings -Encoding ascii
    $written = @($advanced.Env.Keys | ForEach-Object { "$_=$($advanced.Env[$_])" })
    Set-Content -LiteralPath $advancedPath -Value $written -Encoding ascii
}
if ($advanced.Game.Count -and -not $DryRun) {
    $n = Set-FurrVIGameSettings $data $advanced.Game
    Write-Host "Game settings from the launcher written to $n settings file(s)"
}

$env:LOCALAPPDATA = $runProfile
$env:VICTORY_DATA_DIR = $data
$env:VICTORY_GAME_DIR = $GameDir
$env:VICTORY_CACHE_DIR = $cache
$env:VICTORY_STREAMLINE_DIR = $streamline
$env:VICTORY_LOG = 'warn,victory_hle::mouse_look=info,victory_gpu::host=info,victory_gpu::streamline=info,victory_gpu::dxgi=info,victory_gpu::ambient=info,victory_gpu::pipeline=info'

$frameGenFlag = if ($FrameGen -eq 'On') { $null } else { '--no-framegen-ready' }
Write-Host "FurrVI HIGH: $hostExe play $title $(if ($Console -eq 'series-s') { '--series-s' }) --dlss $Dlss $frameGenFlag"
Write-Host "Game folder: $GameDir   Player data: $user   Menu: $Trainer   Ray tracing: $RayTracing"
if ($DryRun) { Write-Host 'Dry run: nothing patched or started.'; exit 0 }

if (-not $linux -and $FpsCounter -eq 'On' -and (Test-Path -LiteralPath $fpsOverlay)) {
    Start-Process $psHost -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$fpsOverlay`"",'-WatchProcessName','furrvi-high','-FpsLogDir',"`"$(Join-Path $runProfile 'victory\logs')`"")
}
Set-Location -LiteralPath (Split-Path -Parent $hostExe)
# The host knows only --series-s; Series X is its default (no flag). $null is dropped from the command line.
$consoleFlag = if ($Console -eq 'series-s') { '--series-s' } else { $null }
& $hostExe play $title $consoleFlag --dlss $Dlss $frameGenFlag
exit $LASTEXITCODE
