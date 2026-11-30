$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public class SplashCap {
  public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }

  public static List<string> ListForProcess(uint target) {
    var list = new List<string>();
    EnumWindows((hWnd, lParam) => {
      if (!IsWindowVisible(hWnd)) return true;
      uint processId = 0;
      GetWindowThreadProcessId(hWnd, out processId);
      if (processId != target) return true;
      RECT r;
      GetWindowRect(hWnd, out r);
      int w = r.Right - r.Left;
      int h = r.Bottom - r.Top;
      var sb = new StringBuilder(256);
      GetWindowText(hWnd, sb, sb.Capacity);
      list.Add(hWnd.ToInt64() + "|" + w + "x" + h + "|" + sb.ToString());
      return true;
    }, IntPtr.Zero);
    return list;
  }

  public static IntPtr BestWindow(uint target) {
    IntPtr best = IntPtr.Zero;
    int bestArea = 0;
    EnumWindows((hWnd, lParam) => {
      if (!IsWindowVisible(hWnd)) return true;
      uint processId = 0;
      GetWindowThreadProcessId(hWnd, out processId);
      if (processId != target) return true;
      RECT r;
      GetWindowRect(hWnd, out r);
      int w = r.Right - r.Left;
      int h = r.Bottom - r.Top;
      int area = w * h;
      if (area > bestArea) { bestArea = area; best = hWnd; }
      return true;
    }, IntPtr.Zero);
    return best;
  }
}
"@

Get-Process -Name "furrvi-launcher" -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1
Start-Process "C:\Users\dev\AppData\Local\FurrVI\furrvi-launcher.exe"

$proc = $null
for ($i = 0; $i -lt 40; $i++) {
  Start-Sleep -Milliseconds 250
  $proc = Get-Process -Name "furrvi-launcher" -ErrorAction SilentlyContinue
  if ($proc) { break }
}
if (-not $proc) { throw "process never started" }

$hwnd = [IntPtr]::Zero
for ($i = 0; $i -lt 40; $i++) {
  Start-Sleep -Milliseconds 250
  $proc.Refresh()
  $wins = [SplashCap]::ListForProcess([uint32]$proc.Id)
  $wins | ForEach-Object { Write-Host "win $_" }
  $hwnd = [SplashCap]::BestWindow([uint32]$proc.Id)
  if ($hwnd -ne [IntPtr]::Zero) {
    $rProbe = New-Object SplashCap+RECT
    [void][SplashCap]::GetWindowRect($hwnd, [ref]$rProbe)
    $pw = $rProbe.Right - $rProbe.Left
    $ph = $rProbe.Bottom - $rProbe.Top
    if ($pw -ge 800 -and $ph -ge 600) { break }
  }
}

if ($hwnd -eq [IntPtr]::Zero) { throw "no suitable window" }

# Wait for entry animations to finish
Start-Sleep -Seconds 1.6
[void][SplashCap]::SetForegroundWindow($hwnd)
Start-Sleep -Milliseconds 300

$r = New-Object SplashCap+RECT
[void][SplashCap]::GetWindowRect($hwnd, [ref]$r)
$w = $r.Right - $r.Left
$h = $r.Bottom - $r.Top
Write-Host "Capturing ${w}x${h} at $($r.Left),$($r.Top)"

$bmp = New-Object System.Drawing.Bitmap $w, $h
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.Left, $r.Top, 0, 0, (New-Object System.Drawing.Size $w, $h))
$out = Join-Path $PSScriptRoot "..\_splash-capture.png"
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Host "Saved $out"
Get-Item $out | Select-Object FullName, Length, LastWriteTime
