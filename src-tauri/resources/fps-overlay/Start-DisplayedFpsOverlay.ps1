param(
  [int]$FontSize = 76,
  [string]$WatchProcessName,
  [string]$FpsLog,
  [string]$FpsLogDir,
  [int]$WaitForProcessSeconds = 180
)
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase
Add-Type @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public static class FoxTop {
  public static readonly IntPtr HWND_TOPMOST = new IntPtr(-1);
  public const uint SWP_NOSIZE = 0x0001, SWP_SHOWWINDOW = 0x0040;
  public const int GWL_STYLE = -16, WS_CAPTION = 0x00C00000;
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int max);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);
  [DllImport("user32.dll", EntryPoint="GetWindowLongW")] public static extern int GetWindowLong(IntPtr hWnd, int index);
  public static IntPtr FindGameWindow(string processName) {
    IntPtr found = IntPtr.Zero; long largest = 0;
    EnumWindows((hWnd, lParam) => {
      if (!IsWindowVisible(hWnd)) return true;
      uint pid; GetWindowThreadProcessId(hWnd, out pid);
      try {
        Process p = Process.GetProcessById((int)pid);
        if (!String.Equals(p.ProcessName, processName, StringComparison.OrdinalIgnoreCase)) return true;
        RECT r; if (!GetWindowRect(hWnd, out r)) return true;
        long area = (long)(r.Right-r.Left)*(r.Bottom-r.Top);
        if (area > largest) { largest=area; found=hWnd; }
      } catch { }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@
$overlayDir = $PSScriptRoot
$exe = Join-Path $overlayDir 'WgcFps.exe'
$fpsFile = Join-Path $overlayDir 'dup-fps.txt'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Missing FPS sampler: $exe" }
Get-Process WgcFps,DesktopDupFps -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $fpsFile -Force -ErrorAction SilentlyContinue
function Start-FpsSampler {
  Remove-Item -LiteralPath $fpsFile -Force -ErrorAction SilentlyContinue
  $argsList = @("`"$fpsFile`"")
  if ($WatchProcessName) { $argsList += $WatchProcessName }
  Start-Process -FilePath $exe -ArgumentList $argsList -WorkingDirectory $overlayDir -WindowStyle Hidden -PassThru
}
$sampler = Start-FpsSampler
$script:lastSamplerStart = Get-Date
$script:wasForeground = $false
$script:lastLogRead = [datetime]::MinValue
$script:logFps = [double]::NaN
$script:overlayStarted = Get-Date
$xaml = @"
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
 Title="FPS" WindowStyle="None" AllowsTransparency="True" Background="Transparent" Topmost="True"
 ShowInTaskbar="False" Width="240" SizeToContent="Height" ResizeMode="NoResize" Focusable="False">
 <TextBlock Name="LblFps" Text="--" Foreground="#FFFFFF00" FontFamily="Segoe UI Black" FontSize="$FontSize"
  HorizontalAlignment="Right" VerticalAlignment="Top" IsHitTestVisible="False"/>
</Window>
"@
$window = [Windows.Markup.XamlReader]::Parse($xaml)
$lblFps = $window.FindName('LblFps')
$window.Opacity = 0
$helper = New-Object Windows.Interop.WindowInteropHelper($window)
function Read-DupFps {
  if (-not (Test-Path -LiteralPath $fpsFile)) { return [double]::NaN }
  try {
    $fs = [IO.File]::Open($fpsFile, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    try { $sr = New-Object IO.StreamReader($fs); $line = $sr.ReadLine(); $sr.Dispose() } finally { $fs.Dispose() }
    if (-not $line) { return [double]::NaN }
    $parts = $line.Split('|'); $value = 0.0
    if ($parts.Length -ge 1 -and [double]::TryParse($parts[0], [Globalization.NumberStyles]::Float, [Globalization.CultureInfo]::InvariantCulture, [ref]$value)) { return $value }
  } catch { }
  return [double]::NaN
}
function Read-LogFps {
  if (((Get-Date) - $script:lastLogRead).TotalSeconds -lt 1) { return $script:logFps }
  $script:lastLogRead = Get-Date
  $path = $FpsLog
  if ($FpsLogDir -and (Test-Path -LiteralPath $FpsLogDir)) {
    $latest = Get-ChildItem -LiteralPath $FpsLogDir -Filter 'play-*.log' -File -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -ge $script:overlayStarted.AddSeconds(-5) } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($latest) { $path = $latest.FullName }
  }
  if (-not $path -or -not (Test-Path -LiteralPath $path)) { return [double]::NaN }
  try {
    $fs = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    try {
      [void]$fs.Seek([math]::Max(0, $fs.Length - 262144), [IO.SeekOrigin]::Begin)
      $reader = New-Object IO.StreamReader($fs)
      try { $tail = $reader.ReadToEnd() } finally { $reader.Dispose() }
    } finally { $fs.Dispose() }
    $matches = [regex]::Matches($tail, '(?m)\b(\d+(?:\.\d+)?) fps,\s*\d+(?:\.\d+)? ms/frame')
    if ($matches.Count -gt 0) { $script:logFps = [double]::Parse($matches[$matches.Count - 1].Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture) }
  } catch { }
  return $script:logFps
}
$script:watchStartedAt = Get-Date
$script:watchProcessSeen = $false
$timer = New-Object Windows.Threading.DispatcherTimer
$timer.Interval = [TimeSpan]::FromMilliseconds(200)
$timer.Add_Tick({
  try {
    if ($WatchProcessName) {
      $gameProcesses = @(Get-Process -Name $WatchProcessName -ErrorAction SilentlyContinue)
      if ($gameProcesses.Count -gt 0) { $script:watchProcessSeen = $true }
      elseif ($script:watchProcessSeen) { $window.Close(); return }
      elseif (((Get-Date) - $script:watchStartedAt).TotalSeconds -ge $WaitForProcessSeconds) { $window.Close(); return }
      $gameHwnd = [FoxTop]::FindGameWindow($WatchProcessName)
      if ($gameHwnd -ne [IntPtr]::Zero) {
        $isForeground = [FoxTop]::GetForegroundWindow() -eq $gameHwnd
        $window.Opacity = if ($isForeground) { 1 } else { 0 }
        if ($isForeground -and -not $script:wasForeground -and $script:watchProcessSeen) {
          if ($sampler -and -not $sampler.HasExited) { Stop-Process -Id $sampler.Id -Force -ErrorAction SilentlyContinue }
          $sampler = Start-FpsSampler
          $script:lastSamplerStart = Get-Date
        }
        $script:wasForeground = $isForeground
        $gameRect = New-Object FoxTop+RECT
        $overlayRect = New-Object FoxTop+RECT
        if ([FoxTop]::GetWindowRect($gameHwnd, [ref]$gameRect) -and [FoxTop]::GetWindowRect($helper.Handle, [ref]$overlayRect)) {
          $captionOffset = if (([FoxTop]::GetWindowLong($gameHwnd, [FoxTop]::GWL_STYLE) -band [FoxTop]::WS_CAPTION) -ne 0) { 52 } else { 14 }
          $left = $gameRect.Right - ($overlayRect.Right - $overlayRect.Left) - 52
          $top = $gameRect.Top + $captionOffset
          [void][FoxTop]::SetWindowPos($helper.Handle, [FoxTop]::HWND_TOPMOST, $left, $top, 0, 0, [FoxTop]::SWP_NOSIZE -bor [FoxTop]::SWP_SHOWWINDOW)
        }
      } else { $window.Opacity = 0; $script:wasForeground = $false }
    }
    if ($sampler -and $sampler.HasExited -and ((Get-Date) - $script:lastSamplerStart).TotalSeconds -ge 10) {
      $sampler = Start-FpsSampler
      $script:lastSamplerStart = Get-Date
    }
    $fps = Read-DupFps
    if ([double]::IsNaN($fps) -or $fps -le 0) { $fps = Read-LogFps }
    if ([double]::IsNaN($fps) -or $fps -le 0) { $lblFps.Text = '--' }
    else { $lblFps.Text = '{0:0}' -f [math]::Round($fps) }
    $window.Topmost = $true
  } catch { }
})
$window.Add_Closed({ try { $timer.Stop() } catch { }; try { if ($sampler -and -not $sampler.HasExited) { Stop-Process -Id $sampler.Id -Force -ErrorAction SilentlyContinue } } catch { }; Get-Process WgcFps -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue })
$window.WindowStartupLocation = 'Manual'
$window.Left = 0; $window.Top = 0
$timer.Start()
[void]$window.ShowDialog()