# FurrVI MID: the frozen, hash-pinned Cool Fox "Impressed" VIctory build for any D3D12 GPU with mesh shaders.
#
# Started by the FurrVI launcher:  Launch-FurrVI.ps1 -GameDir <game folder> -BuildDir <this folder>
# Before it runs, the launcher has put the FurrVI menu (mods\viper_trainer.dll, shvi\...) and the emotes
# into the game folder. This script links the menu into the game (viper patch), sets up the player's
# data in %LOCALAPPDATA%\FurrVI\mid (kept across updates and deletes of this folder) and starts the game.
# Same settings and defaults as the developer's Launch-Impressed-3436-SM-Frozen-1F30.ps1 (2026-11-29).
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$GameDir,
    # this script's folder when not given ($PSScriptRoot is empty in a param() default on PowerShell 5.1)
    [string]$BuildDir = '',
    [ValidateSet('Constant','Estimate','Off')][string]$AmbientMode = 'Constant',
    [ValidateRange(0.0, 1.0)][double]$AmbientFloor = 0.28,
    [ValidateRange(40, 95)][int]$TextureRoomPercent = 88,
    [ValidateSet('far','off')][string]$Ccd = 'far',
    [ValidateRange(0, 1)][int]$LaneCore = 1,
    [ValidateRange(0, 4096)][int]$WindowsBarMB = 1024,
    [ValidateRange(0, 100)][int]$WindowsBarPct = 95,
    [ValidateSet(8, 16, 32)][int]$CardStepsMB = 16,
    [ValidateSet(1, 2)][int]$SubmitFrames = 2,
    [ValidateSet('0','1')][string]$Osd = '0',
    [ValidateSet('On','Off')][string]$FpsCounter = 'On',
    [ValidateSet('1280x720','1920x1080','2560x1440')][string]$DisplayMode = '1920x1080',
    [ValidateRange(0, 4)][int]$FsrQuality = 2,
    [ValidateRange(0.0, 1.0)][double]$FsrSharpen = 0.45,
    [ValidateSet('series-s','series-x')][string]$Console = 'series-s',
    [ValidateSet('On','Off')][string]$Trainer = 'On',
    # the launcher's advanced settings (JSON: game settings.xml values and host switches); see extras\FurrVI-Settings.ps1
    [string]$SettingsFile = '',
    # checks everything and prints what it would run, without patching or starting anything
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'

if (Get-Process -Name 'furrvi-mid','furrvi-high' -ErrorAction SilentlyContinue) {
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

$runtime = Join-Path $BuildDir 'bin\furrvi-mid.exe'
$expect = '005F5C3B64DD662CEF0E2788A94E0E39E998A67B389FDBFC091A53AA8FB3B0D7'
$viperExe = Join-Path $BuildDir 'viper\viper.exe'
$dressScript = Join-Path $BuildDir 'extras\Set-GameWindow.ps1'
$icon = Join-Path $BuildDir 'extras\gta6-icon.ico'
$fpsOverlay = Join-Path $BuildDir 'extras\fps-overlay\Start-DisplayedFpsOverlay.ps1'
$gameExe = Join-Path $GameDir 'game_scarlett_master.exe'
$game = Join-Path $GameDir 'game_scarlett_master.viper'
foreach ($path in @($runtime, $viperExe, $gameExe)) {
    if (-not (Test-Path -LiteralPath $path)) { throw "Required file is missing: $path" }
}
if ((Get-FileHash -LiteralPath $runtime -Algorithm SHA256).Hash -ne $expect) {
    throw "furrvi-mid.exe is not the frozen MID build (hash mismatch). Reinstall MID from the launcher."
}

# the player's own data, outside this build folder
$user = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'FurrVI\mid'
$data = Join-Path $user 'data'
$cache = Join-Path $user 'cache'
$logs = Join-Path $user 'logs'
foreach ($d in @($data, $cache, $logs)) { $null = New-Item -ItemType Directory -Force -Path $d }
$log = Join-Path $logs ('runtime-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.log')

# the game's own settings, once it has written them: frame rate unlocked, resolution and FSR as chosen
$settings = Get-ChildItem -LiteralPath $data -Recurse -Filter 'settings.xml' -ErrorAction SilentlyContinue | Where-Object { $_.FullName -like '*\storage\settings\settings.xml' } | Select-Object -First 1
if ($settings -and -not $DryRun) {
    $x = Get-Content -LiteralPath $settings.FullName -Raw
    $x = $x -replace '<desiredFPS value="\d+" />', '<desiredFPS value="120" />'
    $x = $x -replace '<frameRateLimit value="\d+" />', '<frameRateLimit value="0" />'
    $x = $x -replace '<vSync value="\d+" />', '<vSync value="0" />'
    $w, $h = $DisplayMode -split 'x'
    $x = $x -replace '(?s)(<resolutionFullscreen>\s*<width value=")\d+(" />\s*<height value=")\d+', "`${1}$w`${2}$h"
    $x = $x -replace '<fsrQuality value="\d+" />', "<fsrQuality value=`"$FsrQuality`" />"
    $x = $x -replace '<fsrSharpen value="[0-9.]+" />', ('<fsrSharpen value="{0}" />' -f $FsrSharpen.ToString('F6', [Globalization.CultureInfo]::InvariantCulture))
    [IO.File]::WriteAllText($settings.FullName, $x)
}
if ($advanced.Game.Count -and -not $DryRun) {
    $n = Set-FurrVIGameSettings $data $advanced.Game
    Write-Host "Game settings from the launcher written to $n settings file(s)"
}

Get-ChildItem Env:VICTORY_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath "Env:$($_.Name)" -ErrorAction SilentlyContinue }

if ($Trainer -eq 'On') {
    if (-not (Test-Path -LiteralPath (Join-Path $GameDir 'mods\viper_trainer.dll'))) {
        throw "The FurrVI menu is not in $GameDir\mods. Start the game from the FurrVI launcher."
    }
    $shviCore = Join-Path $GameDir 'shvi\shvi_core.dll'
    if (-not (Test-Path -LiteralPath $shviCore)) { throw "Missing $shviCore. Start the game from the FurrVI launcher." }
    # ScriptHook's trainer.asi draws its own "VI TRAINER" menu on F4 unless shvi\overlay.off exists: FurrVI's menu only
    $overlayOff = Join-Path $GameDir 'shvi\overlay.off'
    if (-not $DryRun -and -not (Test-Path -LiteralPath $overlayOff)) { $null = New-Item -ItemType File -Path $overlayOff }
    if (-not $DryRun) {
        & $viperExe patch $gameExe --dir $GameDir | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "viper patch failed ($LASTEXITCODE)" }
        if (-not (Test-Path -LiteralPath $game)) { throw "viper patch did not write $game" }
        $menuLock = Join-Path $GameDir 'shvi\menulock.bin'
        if (Test-Path -LiteralPath $menuLock -PathType Leaf) { [IO.File]::WriteAllBytes($menuLock, [byte[]]@(0)) }
    }
    $env:VICTORY_LOAD_DLLS = $shviCore
} else {
    $game = $gameExe
    $shviCore = '(menu off)'
}

$env:FURRVI_OSD = $Osd
$env:VICTORY_TEXTURE_NO_WAIT = '0'
$env:VICTORY_AMBIENT_SHADE = '0'
if ($AmbientMode -eq 'Constant') { $env:VICTORY_AMBIENT = 'constant:0.18' }
if ($AmbientMode -eq 'Estimate') { $env:VICTORY_AMBIENT = '1' }
$env:VICTORY_AMBIENT_FLOOR = $AmbientFloor.ToString([Globalization.CultureInfo]::InvariantCulture)
$env:VICTORY_AMBIENT_WITH_BUILDER = '1'
$env:VICTORY_AMBIENT_SETTLE = '0.12'
$env:VICTORY_SECTION_MB = '2'
$env:VICTORY_WATCH_RESERVATION = '1'
$env:VICTORY_ASK_ONCE = '1'
$env:VICTORY_RECHECK_SOON = '0'
$env:VICTORY_TEXTURE_ROOM_PERCENT = "$TextureRoomPercent"
$env:VICTORY_HOLES_ONCE = '30'
$env:VICTORY_LIVE_TEXTURES = '1'
$env:VICTORY_WAIT_RESIDENT = 'textures'
if ($Ccd -eq 'far') { $env:VICTORY_CCD = 'far' }
$env:VICTORY_LANE_CORE = "$LaneCore"
$env:VICTORY_WINDOWS_BAR_MB = "$WindowsBarMB"
$env:VICTORY_WINDOWS_BAR_PCT = "$WindowsBarPct"
$env:VICTORY_CACHE_DIR = $cache
$env:VICTORY_DATA_DIR = $data
$env:VICTORY_RELAY = '2'
$env:VICTORY_WIDE_BACK = '1'
$env:VICTORY_CARD_REHASH_RUNS = '1'
$env:VICTORY_JOIN_COPIES = '1'
$env:VICTORY_INDIRECT_WINDOW = '1'
$env:VICTORY_RELAY_COPY = '1'
$env:VICTORY_CARD_STEPS = '2'
$env:VICTORY_CARD_STEPS_MB = "$CardStepsMB"
$env:VICTORY_CARD_STEPS_MOST = '32768'
$env:VICTORY_INDIRECT_BATCH = '2'
$env:VICTORY_MAP_THREADS = '1'
$env:VICTORY_CARD_AWAKE = '1'
$env:VICTORY_SHOW_AFTER = '1'
$env:VICTORY_THIN = '1'
$env:VICTORY_JOIN_PARTS = '8'
$env:VICTORY_UPLOAD_AHEAD = '1'
$env:VICTORY_LEVELS_ON_DEMAND = '1'
$env:VICTORY_CARD_BUFFERS_MIN_KB = '64'
$env:VICTORY_SUBMIT_FRAMES = "$SubmitFrames"
$env:VICTORY_LOG = 'warn,victory_gpu::pipeline=info,victory_gpu::ambient=info,victory_gpu::queue::behind=info,victory_gpu::host=info,victory_gpu::port=info,victory_gpu::cores=info,victory_hle::modules::xmem=info'
$env:VICTORY_GAME_DIR = $GameDir
# the launcher's advanced switches last, over this script's own
if ($advanced.Env.Count) { Set-FurrVIEnvironment $advanced.Env }

Write-Host "FurrVI MID: $runtime run $game --console $Console --execute"
Write-Host "Game folder: $GameDir   Player data: $user   Menu: $Trainer   Log: $log"
if ($DryRun) { Write-Host 'Dry run: nothing patched or started.'; exit 0 }

Set-Location -LiteralPath $GameDir
# window title and icon from outside (the frozen exe never writes its title)
if (-not $linux -and (Test-Path -LiteralPath $dressScript)) {
    Start-Process $psHost -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$dressScript`"",'-ExePath',"`"$runtime`"",'-Icon',"`"$icon`"")
}
if (-not $linux -and $FpsCounter -eq 'On' -and (Test-Path -LiteralPath $fpsOverlay)) {
    Start-Process $psHost -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$fpsOverlay`"",'-WatchProcessName','furrvi-mid','-FpsLog',"`"$log`"")
}
$cmd = '"{0}" run "{1}" --console {3} --execute > "{2}" 2>&1' -f $runtime, $game, $log, $Console
cmd.exe /c $cmd
exit $LASTEXITCODE
