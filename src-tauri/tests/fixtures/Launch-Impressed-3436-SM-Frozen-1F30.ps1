# Frozen handoff build 1F30F1D5DB95 — Impressed + #3436 + SM ON + no-phone Arrow Up + face wait.
# Does NOT overwrite ab-current-1F30F1D5DB95 or ab-reference-828B388611F0.
# Copies the freeze to victory-fox-strong3-rt.exe so NVIDIA Smooth Motion DRS still matches.
[CmdletBinding()]
param(
    [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9._-]*$')][string]$SeedRun = 'fox-strong3-impressed-3436-sm-20261127-010748-873',
    [ValidateSet('Constant','Estimate','Off')][string]$AmbientMode = 'Constant',
    [switch]$MandyFriendlyCandidate,
    [switch]$SkinVisualCandidate,
    [switch]$HideFurrVI,
    [ValidateSet('Off','Count','Upload')][string]$BakeSources = 'Upload',
    [ValidateRange(0.0, 1.0)][double]$AmbientFloor = 0.28,
    # FurrVI launcher tuning (2026-11-28). Defaults are the values this script always used,
    # so a launch without these parameters is unchanged.
    [ValidateRange(40, 95)][int]$TextureRoomPercent = 88,
    [ValidateSet('far','off')][string]$Ccd = 'far',
    [ValidateRange(0, 1)][int]$LaneCore = 1,
    [ValidateRange(0, 4096)][int]$WindowsBarMB = 1024,
    [ValidateRange(0, 100)][int]$WindowsBarPct = 95,
    [ValidateSet(8, 16, 32)][int]$CardStepsMB = 16,
    [ValidateSet(1, 2)][int]$SubmitFrames = 2,
    [ValidateSet('0','1')][string]$Osd = '0',
    [ValidateSet('On','Off')][string]$FpsCounter = 'On',
    # Game settings written into the run settings.xml and the game command. Defaults match the seed.
    [ValidateSet('1280x720','1920x1080','2560x1440')][string]$DisplayMode = '1920x1080',
    [ValidateRange(0, 4)][int]$FsrQuality = 2,
    [ValidateRange(0.0, 1.0)][double]$FsrSharpen = 0.45,
    [ValidateSet('series-s','series-x')][string]$Console = 'series-s'
)
$ErrorActionPreference = 'Stop'
if ($MandyFriendlyCandidate -and $SkinVisualCandidate) { throw 'Select one candidate.' }
$useCandidate = $MandyFriendlyCandidate -or $SkinVisualCandidate
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$freezeDir = Join-Path $here 'ab-notitle2-005F5C3B64DD'  # 1F30, exe never writes the title (Set-GameWindow.ps1 does) (was ab-current-1F30F1D5DB95)
$frozen = Join-Path $freezeDir 'victory-fox-strong3-rt.exe'
$expect = '005F5C3B64DD662CEF0E2788A94E0E39E998A67B389FDBFC091A53AA8FB3B0D7'
if (-not (Test-Path -LiteralPath $frozen)) { throw "Missing frozen exe: $frozen" }
if ((Get-FileHash -LiteralPath $frozen).Hash -ne $expect) {
    throw "Frozen exe hash mismatch (expected 005F5C3B64DD…)."
}
if (Get-Process -Name 'furrvi-mid' -ErrorAction SilentlyContinue) {
    throw 'Close the active Strong3 session before launching.'
}

$runtime = Join-Path $here 'furrvi-mid.exe'
$buildLabel = 'Frozen 1F30'
$candidate = Join-Path $here 'mandy-friendly-skin-candidate'
if ($useCandidate) {
    $buildLabel = 'Mandy friendliness and face candidate'
    if ($SkinVisualCandidate) {
        $candidate = Join-Path $here 'mandy-skin-spawn-retry'
        $buildLabel = 'Mandy skin textures and Lucia lighting candidate'
        if (-not $PSBoundParameters.ContainsKey('AmbientFloor')) { $AmbientFloor = 0.42 }
    }
    $runtime = Join-Path $candidate 'victory-fox-strong3-rt.exe'
    if (-not $PSBoundParameters.ContainsKey('AmbientMode')) { $AmbientMode = 'Estimate' }
} else {
    Copy-Item -LiteralPath $frozen -Destination $runtime -Force
    $pdbFrozen = Join-Path $freezeDir 'victory.pdb'
    if (Test-Path -LiteralPath $pdbFrozen) {
        Copy-Item -LiteralPath $pdbFrozen -Destination (Join-Path $here 'victory.pdb') -Force
    }
}

$gameDir = 'C:\Users\dev\Downloads\GTA\xcl-dev\retail-runs\package-1.0.2.1'
$game = Join-Path $gameDir 'game_scarlett_master.viper'
$candidateFiles = @('game_scarlett_master.viper', 'shvi\plugins\trainer.asi')
if ($useCandidate) {
    foreach ($path in $candidateFiles) {
        foreach ($folder in @($candidate, $gameDir)) {
            $file = Join-Path $folder $path
            if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing $file" }
        }
    }
}
$sha = (Get-FileHash -LiteralPath $runtime -Algorithm SHA256).Hash
$runsDir = 'C:\Users\dev\Downloads\GTA\victory-dev-v2\runs'
$seedFolder = Get-Item -LiteralPath (Join-Path $runsDir $SeedRun)
if (-not (Test-Path -LiteralPath (Join-Path $seedFolder.FullName 'data\7952987A\saves') -PathType Container)) {
    throw "Seed has no saves: $($seedFolder.FullName)"
}

$runRoot = Join-Path $runsDir ('fox-strong3-impressed-3436-sm-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null = New-Item -ItemType Directory -Path $runRoot
Copy-Item -LiteralPath (Join-Path $seedFolder.FullName 'data') -Destination $runRoot -Recurse
$log = Join-Path $runRoot 'runtime.log'

$settings = Join-Path $runRoot 'data\7952987A\storage\settings\settings.xml'
if (Test-Path -LiteralPath $settings) {
    $x = Get-Content -LiteralPath $settings -Raw
    $x = $x -replace '<desiredFPS value="\d+" />', '<desiredFPS value="120" />'
    $x = $x -replace '<frameRateLimit value="\d+" />', '<frameRateLimit value="0" />'
    $x = $x -replace '<vSync value="\d+" />', '<vSync value="0" />'
    $w, $h = $DisplayMode -split 'x'
    $x = $x -replace '(?s)(<resolutionFullscreen>\s*<width value=")\d+(" />\s*<height value=")\d+', "`${1}$w`${2}$h"
    $x = $x -replace '<fsrQuality value="\d+" />', "<fsrQuality value=`"$FsrQuality`" />"
    $x = $x -replace '<fsrSharpen value="[0-9.]+" />', ('<fsrSharpen value="{0}" />' -f $FsrSharpen.ToString('F6', [Globalization.CultureInfo]::InvariantCulture))
    [IO.File]::WriteAllText($settings, $x)
}

Get-ChildItem Env:VICTORY_* -ErrorAction SilentlyContinue | ForEach-Object {
    Remove-Item -LiteralPath "Env:$($_.Name)" -ErrorAction SilentlyContinue
}
Remove-Item Env:VICTORY_LOAD_DLLS,Env:VICTORY_BVH_BUILDER,Env:VICTORY_RT_RESOLVE,Env:VICTORY_WAVE_WIDE -ErrorAction SilentlyContinue
Remove-Item Env:VICTORY_CARD_HASH_WIDE,Env:VICTORY_CARD_HASH_LEN,Env:VICTORY_CARD_MERGE_GAP,Env:VICTORY_CARD_MERGE_RUNS -ErrorAction SilentlyContinue
Remove-Item Env:VICTORY_SKIP_PIPELINES,Env:VICTORY_AMBIENT_REFLECT -ErrorAction SilentlyContinue

# FurrVI trainer from GTA\FurrVI\dist (canonical ASI/DLL + viper patch).
. 'C:\Users\dev\Downloads\GTA\FurrVI\Sync-Trainer.ps1' -GameDir $gameDir
Sync-FurrVITrainer -GameDir $gameDir -AllowFallback | Out-Null
$menuLock = Join-Path $gameDir 'shvi\menulock.bin'
if (Test-Path -LiteralPath $menuLock -PathType Leaf) { [IO.File]::WriteAllBytes($menuLock, [byte[]]@(0)) }

# ScriptHookVI: ped create (Mandy) via PERSCHAR / native.func_018247; Viper writes shvi\trainer_cmd.txt.
$shviCore = Join-Path $gameDir 'shvi\shvi_core.dll'
if ($SkinVisualCandidate) { $shviCore = Join-Path $candidate 'shvi\shvi_core.dll' }
if (-not (Test-Path -LiteralPath $shviCore)) { throw "Missing SHVI core: $shviCore" }
$env:VICTORY_LOAD_DLLS = $shviCore

$env:FURRVI_OSD = $Osd
if ($useCandidate -and -not $HideFurrVI) {
    $env:FURRVI_OSD = '1'
    $env:FURRVI_OSD_DISPLAY = '0'
    $env:FURRVI_OSD_SCALE = '2'
}
$env:VICTORY_TEXTURE_NO_WAIT = '0'
# Face outdoor smudge: ambient.rs defaults shade to 1.0,0.6 when unset — must force 0.
$env:VICTORY_AMBIENT_SHADE = '0'
# Compare the existing constant fill with the title's own indirect output.
if ($AmbientMode -eq 'Constant') { $env:VICTORY_AMBIENT = 'constant:0.18' }
if ($AmbientMode -eq 'Estimate') { $env:VICTORY_AMBIENT = '1' }
$env:VICTORY_AMBIENT_FLOOR = $AmbientFloor.ToString([Globalization.CultureInfo]::InvariantCulture)
if ($SkinVisualCandidate) {
    switch ($BakeSources) {
        'Count' { $env:VICTORY_BAKE_SOURCES = 'count' }
        'Upload' { $env:VICTORY_BAKE_SOURCES = '1' }
    }
}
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
# -Ccd off leaves VICTORY_CCD unset (cleared above), i.e. no CCD placement.
if ($Ccd -eq 'far') { $env:VICTORY_CCD = 'far' }
$env:VICTORY_LANE_CORE = "$LaneCore"
$env:VICTORY_WINDOWS_BAR_MB = "$WindowsBarMB"
$env:VICTORY_WINDOWS_BAR_PCT = "$WindowsBarPct"
$env:VICTORY_CACHE_DIR = 'C:\Users\dev\Downloads\GTA\victory-dev-v2\cache\cool_fox-pareto'
$env:VICTORY_DATA_DIR = Join-Path $runRoot 'data'
$env:VICTORY_RELAY = '2'
$env:VICTORY_WIDE_BACK = '1'
$env:VICTORY_CARD_REHASH_RUNS = '1'
$env:VICTORY_JOIN_COPIES = '1'
$env:VICTORY_INDIRECT_WINDOW = '1'
$env:VICTORY_RELAY_COPY = '1'
$env:VICTORY_CARD_STEPS = '2'
# Card steps' buffer per submission (4 MB refused heavy scenes, e.g. Jason, and waited 80-140 ms for the card).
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
if ($SkinVisualCandidate) { $env:VICTORY_LOG += ',victory_gpu::draw=info' }
$env:VICTORY_GAME_DIR = $gameDir

Set-Content -LiteralPath (Join-Path $runRoot 'launch-note.txt') -Encoding UTF8 -Value @"
$buildLabel. Impressed+#3436+SM. No phone Arrow-Up. Face NO_WAIT=0. Shade=0.
Ambient mode: $AmbientMode. VICTORY_AMBIENT=$env:VICTORY_AMBIENT
Ambient floor: $env:VICTORY_AMBIENT_FLOOR
Skin-bake sources: $env:VICTORY_BAKE_SOURCES
FurrVI OSD: $env:FURRVI_OSD
Display: $DisplayMode  FSR quality: $FsrQuality  sharpen: $FsrSharpen  console: $Console
Tuning: texture=$env:VICTORY_TEXTURE_ROOM_PERCENT ccd=$Ccd lane=$env:VICTORY_LANE_CORE bar=$env:VICTORY_WINDOWS_BAR_MB/$env:VICTORY_WINDOWS_BAR_PCT steps=$env:VICTORY_CARD_STEPS_MB submit=$env:VICTORY_SUBMIT_FRAMES
SHVI core: $shviCore
Exe: $runtime
SHA256: $sha
Freeze: $freezeDir
Seed: $($seedFolder.FullName)
Run: $runRoot
"@

Write-Host "$buildLabel launch -> $runRoot"
Write-Host "Exe hash $($sha.Substring(0,12))  SM=victory-fox-strong3-rt.exe"
Set-Location $gameDir
$cmd = '"{0}" run "{1}" --console {3} --execute > "{2}" 2>&1' -f $runtime, $game, $log, $Console
# Blank window title + FurrVI icon (the frozen exe can't take code changes; a helper does it from outside).
$dressScript = 'C:\Users\dev\Downloads\GTA\FurrVI\Set-GameWindow.ps1'
if (Test-Path -LiteralPath $dressScript) {
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$dressScript`"",'-ExePath',"`"$runtime`"")
}
if (-not $useCandidate) {
$fpsOverlay = 'C:\Users\dev\Downloads\GTA\cool_fox-release\strong3\displayed-fps-overlay\Start-DisplayedFpsOverlay.ps1'
if ($FpsCounter -eq 'On' -and (Test-Path -LiteralPath $fpsOverlay)) {
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$fpsOverlay`"",'-WatchProcessName',([IO.Path]::GetFileNameWithoutExtension($runtime)),'-FpsLog',"`"$log`"")
}
    cmd.exe /c $cmd
    exit $LASTEXITCODE
}

$rollback = Join-Path $runRoot 'package-rollback'
$installed = @()
try {
    foreach ($path in $candidateFiles) {
        $saved = Join-Path $rollback $path
        $null = [IO.Directory]::CreateDirectory((Split-Path -Parent $saved))
        $destination = Join-Path $gameDir $path
        $incoming = "$saved.incoming"
        Copy-Item -LiteralPath (Join-Path $candidate $path) -Destination $incoming
        [IO.File]::Replace($incoming, $destination, $saved)
        $installed += $path
    }
    # Candidate swaps .viper + trainer.asi — re-stage FurrVI\dist and re-link into .viper.
    Sync-FurrVITrainer -GameDir $gameDir -AllowFallback | Out-Null
$menuLock = Join-Path $gameDir 'shvi\menulock.bin'
if (Test-Path -LiteralPath $menuLock -PathType Leaf) { [IO.File]::WriteAllBytes($menuLock, [byte[]]@(0)) }
$fpsOverlay = 'C:\Users\dev\Downloads\GTA\cool_fox-release\strong3\displayed-fps-overlay\Start-DisplayedFpsOverlay.ps1'
if ($FpsCounter -eq 'On' -and (Test-Path -LiteralPath $fpsOverlay)) {
    Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$fpsOverlay`"",'-WatchProcessName',([IO.Path]::GetFileNameWithoutExtension($runtime)),'-FpsLog',"`"$log`"")
}
    cmd.exe /c $cmd
    $gameExit = $LASTEXITCODE
} finally {
    if (Get-Process -Name 'furrvi-mid' -ErrorAction SilentlyContinue) {
        Write-Warning "The game is still running. Original package files are in $rollback"
    } else {
        foreach ($path in $installed) {
            Copy-Item -LiteralPath (Join-Path $rollback $path) -Destination (Join-Path $gameDir $path) -Force
        }
    }
}
exit $gameExit
