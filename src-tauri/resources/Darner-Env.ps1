# FurrVI: the environment of a Darner start, for the shader pre-compile (Precompile-Shaders.ps1 runs it with -DryRun).
# Darner's own settings come from %LOCALAPPDATA%\darner\darner-settings.txt, which `darner preload` reads itself.
# Written by FurrVI; do not edit.
param(
    [Parameter(Mandatory)][string]$GameDir,
    [string]$CacheDir = '',
    [switch]$DryRun
)
Get-ChildItem Env:VICTORY_*, Env:DARNER_* -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath "Env:$($_.Name)" -ErrorAction SilentlyContinue }
$env:VICTORY_GAME_DIR = $GameDir
if ($CacheDir) { $env:DARNER_CACHE_DIR = $CacheDir }
Write-Host "Darner: game $GameDir, cache $CacheDir"
