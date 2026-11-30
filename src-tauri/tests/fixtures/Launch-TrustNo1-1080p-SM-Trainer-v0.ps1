$ErrorActionPreference = 'Stop'

if (Get-Process -Name 'victory-fox-strong3-rt','victory-trustno1-nvidia' -ErrorAction SilentlyContinue) {
    throw 'Close the current Victory window before launching again.'
}

$workspace = Split-Path -Parent $PSScriptRoot
$repo = Join-Path $PSScriptRoot 'trustno1-victory-nvidia'
$run = Join-Path $PSScriptRoot 'runs\trustno1-nvidia-1080p-sm-trainer-20261127-085159-106'
$gameDir = Join-Path $workspace 'xcl-dev\retail-runs\package-1.0.2.1'
$hostExe = Join-Path $repo 'target\release\victory-fox-strong3-rt.exe'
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
. (Join-Path $workspace 'FurrVI\Sync-Trainer.ps1')
$furr = Sync-FurrVITrainer -GameDir $gameDir -AllowFallback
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
$env:VICTORY_TEXTURE_ROOM_PERCENT = '94'
$env:VICTORY_WAIT_RESIDENT = 'textures'
Remove-Item Env:VICTORY_BVH_BUILDER,Env:VICTORY_BVH_HOLD_COPIES,Env:VICTORY_BVH_QUARANTINE,Env:VICTORY_BVH_TRACE -ErrorAction SilentlyContinue

$settingsPath = Join-Path $runProfile 'victory\victory-settings.txt'
$fixedSettings = [ordered]@{
    VICTORY_MENU_CONSOLE = 'series-s'
    VICTORY_MENU_DLSS = 'quality'
    VICTORY_MENU_FRAMEGEN = '0'
    VICTORY_DISPLAY_MODE = '1920x1080'
    VICTORY_TEXTURE_NO_WAIT = '0'
    VICTORY_FPS_LINE = '0'
    VICTORY_SHVI_CORE = $core
    VICTORY_AMBIENT_SHADE = '0'
    VICTORY_AMBIENT = '0.8'
    VICTORY_AMBIENT_SPECULAR = '1'
    VICTORY_AMBIENT_FLOOR = '0.42'
    VICTORY_BAKE_SOURCES = '1'
    VICTORY_AMBIENT_REFLECT = '1'
    VICTORY_TEXTURE_ROOM_PERCENT = '94'
    VICTORY_WAIT_RESIDENT = 'textures'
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
$env:VICTORY_LOG = 'warn,victory_gpu::host=info,victory_gpu::streamline=info,victory_gpu::dxgi=info,victory_gpu::ambient=info,victory_gpu::pipeline=info'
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
"@

# Keep the executable basename that NVIDIA's per-game Smooth Motion profile matches.
Set-Location -LiteralPath $repo
& $hostExe play $title --series-s --dlss quality --no-framegen-ready
exit $LASTEXITCODE
