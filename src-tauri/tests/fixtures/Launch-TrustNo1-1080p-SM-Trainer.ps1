param(
    # FurrVI launcher options (2026-11-28). Defaults are the values this script always used,
    # so a launch without parameters is unchanged.
    [ValidateSet('1280x720','1920x1080','2560x1440')][string]$DisplayMode = '1920x1080',
    [ValidateSet('quality','balanced','performance')][string]$Dlss = 'quality',
    [ValidateRange(40, 95)][int]$TextureRoomPercent = 94,
    [ValidateRange(0.05, 10.0)][double]$MouseSensitivity = 1.0,
    [switch]$MouseLook,
    [ValidateSet('On','Off')][string]$FpsCounter = 'On',
    [ValidateSet('series-s','series-x')][string]$Console = 'series-s',
    [ValidateSet('On','Off')][string]$FrameGen = 'Off'
)
$ErrorActionPreference = 'Stop'

if (Get-Process -Name 'furrvi-high','victory-trustno1-nvidia' -ErrorAction SilentlyContinue) {
    throw 'Close the current Victory window before launching again.'
}

$workspace = Split-Path -Parent $PSScriptRoot
$repo = Join-Path $PSScriptRoot 'trustno1-victory-nvidia'
$run = Join-Path $PSScriptRoot 'runs\trustno1-nvidia-1080p-sm-trainer-20261127-085159-106'
$gameDir = Join-Path $workspace 'xcl-dev\retail-runs\package-1.0.2.1'
$hostExe = Join-Path $repo 'target\release\furrvi-high.exe'
# Newest build (victory.exe) -> the Smooth Motion name, while nothing runs.
$built = Join-Path $repo 'target\release\victory.exe'
if ((Test-Path -LiteralPath $built) -and (Get-Item -LiteralPath $built).LastWriteTime -gt (Get-Item -LiteralPath $hostExe).LastWriteTime) {
    Copy-Item -LiteralPath $built -Destination $hostExe -Force
}
$title = Join-Path $gameDir 'game_scarlett_master.viper'
$gameExe = Join-Path $gameDir 'game_scarlett_master.exe'
$core = Join-Path $gameDir 'shvi\shvi_core.dll'
if ($env:SHVI_WARDROBE_TRACE) {
    $env:SHVI_WARDROBE_TRACE = (Get-Item -LiteralPath $env:SHVI_WARDROBE_TRACE).FullName
    $core = Join-Path $workspace 'scripthook-vi\build\Release\shvi_wardrobe_trace.dll'
}
$streamline = Join-Path $repo 'nvidia-sdk\Streamline\bin\x64'
$runProfile = Join-Path $run 'profile'
$data = Join-Path $run 'data'
$viperExe = Join-Path $workspace 'viper\app\viper.exe'

# FurrVI product folder: stage dist ASI/DLL + viper patch into the package.
foreach ($path in @($hostExe, $gameExe, $core, (Join-Path $streamline 'sl.interposer.dll'), $runProfile, $data, $viperExe)) {
    if (-not (Test-Path -LiteralPath $path)) {
        throw "Required launch file or folder is missing: $path"
    }
}
. (Join-Path $workspace 'FurrVI\paths.ps1')  # $FurrVI must be in this scope for Sync-FurrVITrainer
. (Join-Path $workspace 'FurrVI\Sync-Trainer.ps1') -GameDir $gameDir
$furr = Sync-FurrVITrainer -GameDir $gameDir -AllowFallback
$menuLock = Join-Path $gameDir 'shvi\menulock.bin'
if (Test-Path -LiteralPath $menuLock -PathType Leaf) { [IO.File]::WriteAllBytes($menuLock, [byte[]]@(0)) }
$asiDst = $furr.Asi
$dllDst = $furr.Dll
if (-not (Test-Path -LiteralPath $title)) {
    throw "viper patch did not write $title"
}
$titleBytes = [IO.File]::ReadAllBytes($title)
$titleText = [Text.Encoding]::ASCII.GetString($titleBytes)
foreach ($marker in @('FurrVI', 'Remove clothing', 'Object spooner')) {
    if (-not $titleText.Contains($marker)) {
        throw "Patched .viper is missing '$marker' — still the old trainer. Refusing to launch."
    }
}

# Face / NoRT soft-fill recipe (mandatory every visual launch).
$mouseLookValue = if ($MouseLook) { '1' } else { '0' }
$env:VICTORY_MOUSE_CAPTURE = $mouseLookValue
$env:VICTORY_MOUSE_WARP = $mouseLookValue
$env:VICTORY_TEXTURE_NO_WAIT = '0'
$env:VICTORY_AMBIENT_SHADE = '0'
# Lighting follows the scene (night stays dark, lamps light) + estimated reflections, as nvidia-lighting-candidate. Old: constant:0.18 (flat grey at night).
$env:VICTORY_AMBIENT = '0.8'
$env:VICTORY_AMBIENT_SPECULAR = '1'
$env:VICTORY_AMBIENT_FLOOR = '0.42'
$env:VICTORY_BAKE_SOURCES = '1'
$env:VICTORY_AMBIENT_REFLECT = '1'
$env:VICTORY_AMBIENT_WITH_BUILDER = '1'
$env:VICTORY_AMBIENT_SETTLE = '0.12'
$env:VICTORY_TEXTURE_ROOM_PERCENT = "$TextureRoomPercent"
$env:VICTORY_WAIT_RESIDENT = 'textures'
$env:VICTORY_PANEL_KEY = '0'   # F3 does nothing
$env:VICTORY_WINDOW_TITLE = 'Grand Theft Auto VI'
# DualSense is HID — Auto mode skips it when a hollow XInput device exists.
$env:VICTORY_DUALSENSE = '1'
Remove-Item Env:VICTORY_BVH_BUILDER,Env:VICTORY_BVH_HOLD_COPIES,Env:VICTORY_BVH_QUARANTINE,Env:VICTORY_BVH_TRACE -ErrorAction SilentlyContinue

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
    VICTORY_WINDOW_ICON = (Join-Path $workspace 'FurrVI\gta6-icon.ico')
}
$settings = @()
if (Test-Path -LiteralPath $settingsPath) {
    $settings = @(Get-Content -LiteralPath $settingsPath | Where-Object {
        $name = ($_ -split '=', 2)[0].Trim()
        -not $fixedSettings.Contains($name)
    })
}
foreach ($entry in $fixedSettings.GetEnumerator()) {
    $settings += "$($entry.Key)=$($entry.Value)"
}
Set-Content -LiteralPath $settingsPath -Value $settings -Encoding ascii

$env:LOCALAPPDATA = $runProfile
$env:VICTORY_DATA_DIR = $data
$env:VICTORY_GAME_DIR = $gameDir
$env:VICTORY_CACHE_DIR = Join-Path $PSScriptRoot 'cache\trustno1-victory-nvidia'
$env:VICTORY_STREAMLINE_DIR = $streamline
$env:VICTORY_LOG = 'warn,victory_hle::mouse_look=info,victory_gpu::host=info,victory_gpu::streamline=info,victory_gpu::dxgi=info,victory_gpu::ambient=info,victory_gpu::pipeline=info'
Remove-Item Env:VICTORY_CONFIG -ErrorAction SilentlyContinue

Set-Content -LiteralPath (Join-Path $run 'launch-note.txt') -Encoding UTF8 -Value @"
TrustNo1 1080p SM trainer. NoRT + face recipe. FurrVI linked into .viper.
Host: $hostExe
Game: $title
SHVI core: $core
trainer.asi: $asiDst
viper_trainer.dll: $dllDst
viper patch: OK (FurrVI / Remove clothing / Object spooner present in .viper)
F4 -> FurrVI (rainbow) -> Player -> Remove clothing -> Path 1/2/3
shade=0 bake=1 NO_WAIT=0 Reflect=1 ambient=constant:0.18 floor=0.42
Display: $DisplayMode  DLSS: $Dlss  texture room: $TextureRoomPercent  console: $Console  frame gen: $FrameGen
"@

# Keep the executable basename that NVIDIA's per-game Smooth Motion profile matches.
$fpsOverlay = Join-Path $workspace 'cool_fox-release\strong3\displayed-fps-overlay\Start-DisplayedFpsOverlay.ps1'
if ($FpsCounter -eq 'On' -and (Test-Path -LiteralPath $fpsOverlay)) {
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$fpsOverlay`"",'-WatchProcessName',([IO.Path]::GetFileNameWithoutExtension($hostExe)),'-FpsLogDir',"`"$(Join-Path $runProfile 'victory\logs')`"")
}
Set-Location -LiteralPath $repo
# $null is dropped from a native command line, so frame generation On omits the flag.
$frameGenFlag = if ($FrameGen -eq 'On') { $null } else { '--no-framegen-ready' }
# The host knows only --series-s; Series X is its default (no flag). $null is dropped from the command line.
$consoleFlag = if ($Console -eq 'series-s') { '--series-s' } else { $null }
& $hostExe play $title $consoleFlag --dlss $Dlss $frameGenFlag
exit $LASTEXITCODE
