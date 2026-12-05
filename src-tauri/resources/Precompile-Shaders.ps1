# FurrVI: pre-compiles a build's shaders into the shader cache its next start reads. Written by FurrVI; do not edit.
#
# The cache is keyed by the translator AND by the switches a run has (VICTORY_EARLY_DEPTH, the wave switches,
# what the host GPU can do...), so this runs the build's own launch script with -DryRun first: that sets the
# exact environment of a start (cache folder, game folder, the launcher's settings) without patching or starting
# anything. Then the build's own host translates every shader of the game into that cache: `<host> shaders`.
param(
    # the build's launch script (Launch-FurrVI.ps1, or FurrVI's Launch-Custom.ps1)
    [Parameter(Mandatory)][string]$Script,
    # JSON {"params": {"Name": "value"}, "switches": ["Name"]}: the arguments a start passes the script
    [Parameter(Mandatory)][string]$ArgsFile,
    # the build's host executable (it must have the `shaders` command)
    [Parameter(Mandatory)][string]$Runtime,
    # HIGH: its `play` command starts from its own defaults, the F1 menu's saved settings and the launcher's,
    # which the newest play log lists ("switches: ..."). The folder holding play-*.log and victory-settings.txt.
    [string]$PlayHome = '',
    [ValidateRange(0, 256)][int]$Jobs = 0,
    [switch]$AllPipelines
)
$ErrorActionPreference = 'Stop'

$a = Get-Content -LiteralPath $ArgsFile -Raw | ConvertFrom-Json
$p = @{}
foreach ($prop in $a.params.PSObject.Properties) { $p[$prop.Name] = [string]$prop.Value }
foreach ($s in @($a.switches)) { if ($s) { $p[[string]$s] = $true } }
$p['DryRun'] = $true
Write-Host "== FurrVI: the build's start settings ($(Split-Path -Leaf $Script) -DryRun)"
& $Script @p | Out-Host
# 'auto': the play folder of the profile the script pointed LOCALAPPDATA at (a developer's HIGH script)
if ($PlayHome -eq 'auto') { $PlayHome = Join-Path $env:LOCALAPPDATA 'victory' }

if ($PlayHome) {
    # what `play` keeps of the environment; everything else it sets itself
    $kept = 'VICTORY_CONFIG', 'VICTORY_GAME_DIR', 'VICTORY_CACHE_DIR', 'VICTORY_DATA_DIR', 'VICTORY_STREAMLINE_DIR', 'VICTORY_LOG'
    Get-ChildItem Env:VICTORY_* | Where-Object { $kept -notcontains $_.Name } | ForEach-Object { Remove-Item -LiteralPath "Env:$($_.Name)" }
    $log = Get-ChildItem -LiteralPath (Join-Path $PlayHome 'logs') -Filter 'play-*.log' -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $line = if ($log) { Get-Content -LiteralPath $log.FullName -TotalCount 1 } else { '' }
    if ($line -match 'switches: (.*)$') {
        Write-Host "== FurrVI: switches of the last start ($($log.Name))"
        foreach ($m in [regex]::Matches($Matches[1], '(VICTORY_[A-Z0-9_]+)=(.*?)(?= VICTORY_[A-Z0-9_]+=|$)')) {
            $k = $m.Groups[1].Value
            if ($kept -contains $k -or $k -like 'VICTORY_MENU_*' -or $k -eq 'VICTORY_LOG_FILE') { continue }
            Set-Item -LiteralPath "Env:$k" -Value $m.Groups[2].Value.Trim()
        }
    } else {
        # never started yet: play's defaults that shape translations, then what the F1 menu saved
        Write-Host '== FurrVI: no start yet; play defaults and saved settings'
        $env:VICTORY_EARLY_DEPTH = '1'
        $menu = Join-Path $PlayHome 'victory-settings.txt'
        if (Test-Path -LiteralPath $menu) {
            foreach ($l in Get-Content -LiteralPath $menu) {
                if ($l -match '^\s*(VICTORY_[A-Z0-9_]+)\s*=(.*)$' -and $Matches[1] -notlike 'VICTORY_MENU_*') {
                    if ($Matches[2].Trim() -eq '') { Remove-Item -LiteralPath "Env:$($Matches[1])" -ErrorAction SilentlyContinue }
                    else { Set-Item -LiteralPath "Env:$($Matches[1])" -Value $Matches[2].Trim() }
                }
            }
        }
    }
}
if (-not $env:VICTORY_GAME_DIR) { throw 'The build script did not set VICTORY_GAME_DIR.' }
Write-Host "== FurrVI: cache $(if ($env:VICTORY_CACHE_DIR) { $env:VICTORY_CACHE_DIR } else { '(the build''s default)' })"
$jobsArg = @()
if ($Jobs -gt 0) { $jobsArg = @('--jobs', "$Jobs") }
$help = (& $Runtime help 2>$null) -join "`n"

# Hosts with `preload` (Darner): shaders, the pipelines earlier starts wrote down, and the pipelines a start needs
# while it loads stored in the pipeline library it starts with, in one command. It prints "Pipeline warm-up" when
# the shaders are done; the launcher's progress reads the pipeline phase from the marker line written there.
if ($help -match '(?m)^\s+preload\s') {
    $scopeArg = @()
    if ($AllPipelines) { $scopeArg = @('--all') }
    Write-Host "== FurrVI: $Runtime preload $($env:VICTORY_GAME_DIR) $scopeArg"
    & $Runtime preload $env:VICTORY_GAME_DIR @scopeArg @jobsArg | ForEach-Object {
        if ($_ -like 'Pipeline warm-up*') { Write-Host '== FurrVI: warming pipelines' }
        Write-Host $_
    }
    exit $LASTEXITCODE
}

if ($AllPipelines) { throw 'This MAX build does not support full preload.' }

Write-Host "== FurrVI: $Runtime shaders $($env:VICTORY_GAME_DIR)"
# no 2>&1: Windows PowerShell turns a program's stderr into errors; the launcher reads both streams itself
& $Runtime shaders $env:VICTORY_GAME_DIR @jobsArg
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Then the host pipelines of every pipeline earlier starts of this build wrote down (`<host> warm`), into the GPU
# driver's cache on disk, so a start doesn't stutter while the driver builds them. It goes on where it stopped and
# does nothing more once all are made (a fresh install has none until its first start). Not fatal: the shaders stand.
if ($help -match '(?m)^\s+warm\s') {
    Write-Host '== FurrVI: warming pipelines'
    & $Runtime warm @jobsArg
    if ($LASTEXITCODE -ne 0) { Write-Host "== FurrVI: pipelines not warmed (exit $LASTEXITCODE)" }
} else {
    Write-Host '== FurrVI: this host has no warm command; pipelines are left to the start'
}
exit 0
