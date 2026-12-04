# FurrVI custom build launcher. Runs a VIctory fork cloned by FurrVI with the MID recipe:
# FurrVI trainer staged into the package, ScriptHookVI core, a data folder seeded from MID's save,
# and the player's resolution / FSR / console / FPS counter. Written by FurrVI; do not edit.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$GameDir,
    [Parameter(Mandatory)][string]$DataDir,
    [string]$SeedData = '',
    # The developer's FurrVI\Sync-Trainer.ps1; empty on a player's install (FurrVI staged the trainer already).
    [string]$SyncTrainer = '',
    [string]$ShviCore = '',
    [string]$FpsOverlay = '',
    [ValidateSet('1280x720','1920x1080','2560x1440')][string]$DisplayMode = '1920x1080',
    # The game's window: windowed, borderless (frameless over the whole screen) or fullscreen (that, with the screen
    # in the game's resolution while it is in front; FurrVI's window fix, added to the build when it is built).
    [ValidateSet('windowed','borderless','fullscreen')][string]$WindowMode = 'windowed',
    [ValidateRange(0, 4)][int]$FsrQuality = 2,
    [ValidateRange(0.0, 1.0)][double]$FsrSharpen = 0.45,
    [ValidateSet('series-s','series-x')][string]$Console = 'series-s',
    [ValidateSet('On','Off')][string]$FpsCounter = 'On',
    # Off: the original executable with no ScriptHook (the Mods page's Mod menu switch).
    [ValidateSet('On','Off')][string]$Trainer = 'On',
    # VAR=value lines from the build's gear settings, applied after the defaults below.
    [string]$EnvFile = '',
    # The launcher's Graphics → Custom game settings: JSON {"game": {"lodScale": "1.200000", ...}}, written into
    # this build's settings.xml (each name must already be there; values checked again here).
    [string]$SettingsFile = '',
    # sets the start's environment and returns without copying, patching or starting anything (shader pre-compile)
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'

if (Get-Process -Name 'furrvi-mid','furrvi-high','furrvi-custom','victory-fox-strong3-rt','victory-trustno1-nvidia' -ErrorAction SilentlyContinue) {
    throw 'Close the running game before launching.'
}
if (-not (Test-Path -LiteralPath $Exe)) { throw "Missing build: $Exe" }
$game = Join-Path $GameDir 'game_scarlett_master.viper'
# Viper's modded copy links a trainer either way; without one, play the original executable.
if ($Trainer -eq 'Off') { $game = Join-Path $GameDir 'game_scarlett_master.exe'; $ShviCore = '' }
if (-not (Test-Path -LiteralPath $game) -and -not $DryRun) { throw "Missing game package file: $game" }

# A fixed name so FurrVI can find and close this game like MID and HIGH.
$runtime = Join-Path (Split-Path -Parent $Exe) 'furrvi-custom.exe'
if (-not $DryRun) { Copy-Item -LiteralPath $Exe -Destination $runtime -Force }

# First launch: start from MID's save. Later launches keep this build's own progress.
if (-not $DryRun -and -not (Test-Path -LiteralPath $DataDir)) {
    if ($SeedData -and (Test-Path -LiteralPath $SeedData)) {
        Copy-Item -LiteralPath $SeedData -Destination $DataDir -Recurse
    } else {
        $null = New-Item -ItemType Directory -Path $DataDir
    }
}

$settings = Join-Path $DataDir '7952987A\storage\settings\settings.xml'
if (-not $DryRun -and (Test-Path -LiteralPath $settings)) {
    $x = Get-Content -LiteralPath $settings -Raw
    $w, $h = $DisplayMode -split 'x'
    $x = $x -replace '(?s)(<resolutionFullscreen>\s*<width value=")\d+(" />\s*<height value=")\d+', "`${1}$w`${2}$h"
    $x = $x -replace '<fsrQuality value="\d+" />', "<fsrQuality value=`"$FsrQuality`" />"
    $x = $x -replace '<fsrSharpen value="[0-9.]+" />', ('<fsrSharpen value="{0}" />' -f $FsrSharpen.ToString('F6', [Globalization.CultureInfo]::InvariantCulture))
    $x = $x -replace '<vSync value="\d+" />', '<vSync value="0" />'
    if ($SettingsFile -and (Test-Path -LiteralPath $SettingsFile)) {
        $j = Get-Content -LiteralPath $SettingsFile -Raw | ConvertFrom-Json
        $n = 0
        if ($j.game) {
            foreach ($p in $j.game.PSObject.Properties) {
                $v = "$($p.Value)"
                if ($p.Name -notmatch '^[A-Za-z][A-Za-z0-9]{1,63}$' -or $v -notmatch '^[A-Za-z0-9 ._,x:-]{1,80}$') { continue }
                $y = [regex]::Replace($x, "<$([regex]::Escape($p.Name)) value=`"[^`"]*`" />", "<$($p.Name) value=`"$v`" />")
                if ($y -ne $x) { $n++; $x = $y }
            }
        }
        Write-Host "Game settings from the launcher: $n written"
    }
    [IO.File]::WriteAllText($settings, $x)
}

# FurrVI trainer: canonical dist ASI/DLL into the package + viper patch, same as MID and HIGH.
if ($Trainer -eq 'On' -and -not $DryRun -and $SyncTrainer -and (Test-Path -LiteralPath $SyncTrainer)) {
$paths = Join-Path (Split-Path -Parent $SyncTrainer) 'paths.ps1'
if (Test-Path -LiteralPath $paths) { . $paths }
. $SyncTrainer -GameDir $GameDir
Sync-FurrVITrainer -GameDir $GameDir -AllowFallback | Out-Null
}
$menuLock = Join-Path $GameDir 'shvi\menulock.bin'
if (-not $DryRun -and (Test-Path -LiteralPath $menuLock -PathType Leaf)) { [IO.File]::WriteAllBytes($menuLock, [byte[]]@(0)) }

Get-ChildItem Env:VICTORY_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath "Env:$($_.Name)" -ErrorAction SilentlyContinue }
if ($ShviCore -and (Test-Path -LiteralPath $ShviCore)) {
    # Forks load ScriptHookVI through one of these; a fork without either runs without the trainer.
    $env:VICTORY_LOAD_DLLS = $ShviCore
    $env:VICTORY_SHVI_CORE = $ShviCore
}
$env:VICTORY_GAME_DIR = $GameDir
$env:VICTORY_DATA_DIR = $DataDir
$env:VICTORY_WAIT_RESIDENT = 'textures'
# Upstream floods warnings at startup (~300k lines); keep errors and the host's FPS lines.
$env:VICTORY_LOG = 'error,victory_gpu::host=info'
# Write down the pipelines this start makes (known-pipelines.bin), so the next pre-compile (`warm` / Darner's
# `preload`) builds them ahead and later starts don't stall making them. `run` leaves it off; `play` turns it on.
# Darner reads every VICTORY_ name as its DARNER_ one.
$env:VICTORY_PIPELINE_BOOK = '1'
# No frame cap: `run` leaves the title at its own 30 fps unless a frame interval is given (`play` gives one). 1000 us
# is the hosts' "no cap" value; the host then patches the title's rate to match. The build's settings may override it.
$env:VICTORY_FRAME_INTERVAL_US = '1000'

# The build's own settings, chosen behind the card's gear in FurrVI.
if ($EnvFile -and (Test-Path -LiteralPath $EnvFile)) {
    foreach ($line in Get-Content -LiteralPath $EnvFile) {
        if ($line -match '^(VICTORY_[A-Za-z0-9_]+)=(.*)$') {
            if ($Matches[2] -eq '') { Remove-Item -LiteralPath "Env:$($Matches[1])" -ErrorAction SilentlyContinue }
            else { Set-Item -LiteralPath "Env:$($Matches[1])" -Value $Matches[2] }
        }
    }
}
# The Window choice wins over the gear settings: VICTORY_DISPLAY=fullscreen is VIctory's frameless window over the
# screen; VICTORY_WINDOW_MODE=fullscreen also switches the screen's resolution (FurrVI's window fix).
$env:VICTORY_WINDOW_SIZE = $DisplayMode
if ($WindowMode -eq 'windowed') { Remove-Item Env:VICTORY_DISPLAY, Env:VICTORY_WINDOW_MODE -ErrorAction SilentlyContinue }
else { $env:VICTORY_DISPLAY = 'fullscreen'; $env:VICTORY_WINDOW_MODE = $WindowMode }
# Forks such as VIctory-NVIDIA show the title a keyboard only with MOUSE AND KEYBOARD on; the
# FurrVI menu reads F4 from the title's keyboard, so turn it on unless the player chose controls.
if ($Trainer -eq 'On' -and -not $env:VICTORY_MNK -and -not $env:VICTORY_CONTROLS) { $env:VICTORY_MNK = '1' }
# Darner-based builds read the DARNER_ names.
if ($Trainer -eq 'On' -and -not $env:DARNER_MNK -and -not $env:DARNER_CONTROLS) { $env:DARNER_MNK = '1' }

if ($DryRun) { Write-Host "Custom build $Exe; dry run: nothing copied, patched or started."; exit 0 }

$logDir = Join-Path (Split-Path -Parent $DataDir) 'logs'
$null = New-Item -ItemType Directory -Path $logDir -Force
$log = Join-Path $logDir ('runtime-' + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.log')
Write-Host "Custom launch -> $logDir"
Write-Host "Display $DisplayMode ($WindowMode)  FSR $FsrQuality/$FsrSharpen  console $Console  FPS counter $FpsCounter"

if ($FpsCounter -eq 'On' -and $FpsOverlay -and (Test-Path -LiteralPath $FpsOverlay)) {
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$FpsOverlay`"",'-WatchProcessName','furrvi-custom','-FpsLog',"`"$log`"")
}
Set-Location -LiteralPath $GameDir
cmd.exe /c ('"{0}" run "{1}" --console {2} --execute > "{3}" 2>&1' -f $runtime, $game, $Console, $log)
exit $LASTEXITCODE
